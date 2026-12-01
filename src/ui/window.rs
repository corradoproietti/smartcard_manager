use gtk4 as gtk;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::card_engine::{
    check_card_presence, read_full_card, shutdown_pkcs11_events, wait_for_slot_event_blocking,
    CardState, FullCardData, SlotWaitOutcome,
};
use crate::i18n::{current_language, set_language, tr, Language};
use crate::ui::tab_certificates::CertificatesTab;
use crate::ui::tab_hardware::HardwareTab;
use crate::ui::tab_identity::IdentityTab;
use crate::ui::tab_pin::PinTab;
use crate::ui::tab_system::SystemTab;

enum UiUpdate {
    ReloadFinished {
        presence: CardState,
        data: Result<FullCardData, String>,
    },
    PresenceChanged(CardState),
}

type UiUpdateHandler = Rc<dyn Fn(UiUpdate)>;

thread_local! {
    static UI_UPDATE_HANDLER: RefCell<Option<UiUpdateHandler>> = const { RefCell::new(None) };
}

fn dispatch_ui_update(update: UiUpdate) {
    glib::MainContext::default().invoke(move || {
        let handler = UI_UPDATE_HANDLER.with(|cell| cell.borrow().clone());
        if let Some(h) = handler {
            h(update);
        }
    });
}

pub struct MainWindow;

impl MainWindow {
    pub fn build(app: &gtk::Application) {
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title(tr("Gestore Smart Card", "Smart Card Manager"))
            .default_width(960)
            .default_height(860)
            .build();

        // 1. HeaderBar
        let header = gtk::HeaderBar::new();
        window.set_titlebar(Some(&header));

        let refresh_btn = gtk::Button::builder()
            .label(tr("🔄 Ricarica Dati", "🔄 Reload Data"))
            .tooltip_text(tr("Rileva la smart card e rilegge tutti i certificati e dati anagrafici", "Detects the smart card and reloads all certificates and personal data"))
            .css_classes(vec!["btn-outline".to_string()])
            .build();
        header.pack_start(&refresh_btn);

        let top_spinner = gtk::Spinner::builder()
            .spinning(false)
            .visible(false)
            .build();
        header.pack_start(&top_spinner);

        let about_btn = gtk::Button::builder()
            .icon_name("help-about-symbolic")
            .tooltip_text(tr("Informazioni sull'applicazione", "About this application"))
            .build();
        header.pack_end(&about_btn);

        // Selettore Lingua in HeaderBar
        let lang_model = gtk::StringList::new(&["🇮🇹 Italiano", "🇬🇧 English"]);
        let lang_dropdown = gtk::DropDown::builder()
            .model(&lang_model)
            .tooltip_text(tr("Seleziona lingua", "Select language"))
            .selected(if current_language() == Language::Italian { 0 } else { 1 })
            .build();
        header.pack_end(&lang_dropdown);

        // 2. Main Box
        let main_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        main_box.add_css_class("main-container");
        window.set_child(Some(&main_box));

        // 3. Status Banner
        let status_banner = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        status_banner.add_css_class("status-banner");
        status_banner.add_css_class("status-banner-absent");

        let status_icon = gtk::Image::builder()
            .icon_name("dialog-warning-symbolic")
            .pixel_size(32)
            .build();
        status_banner.append(&status_icon);

        let status_text_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        status_text_box.set_hexpand(true);

        let status_title = gtk::Label::builder()
            .label(tr("Nessuna Smart Card Rilevata", "No Smart Card Detected"))
            .halign(gtk::Align::Start)
            .css_classes(vec!["status-banner-title".to_string()])
            .build();
        status_text_box.append(&status_title);

        let status_subtitle = gtk::Label::builder()
            .label(tr(
                "Inserire la tessera Modello ATe nel lettore per visualizzare i dati.",
                "Insert smart card into reader to view data.",
            ))
            .halign(gtk::Align::Start)
            .css_classes(vec!["status-banner-subtitle".to_string()])
            .build();
        status_text_box.append(&status_subtitle);

        status_banner.append(&status_text_box);
        main_box.append(&status_banner);

        // 4. Notebook (Tabs)
        let notebook = gtk::Notebook::new();
        notebook.set_vexpand(true);
        notebook.set_hexpand(true);

        // 5. Operation Console
        let console_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        console_box.add_css_class("console-card");
        console_box.set_height_request(120);

        let console_header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        console_header.set_margin_start(8);
        console_header.set_margin_end(8);
        console_header.set_margin_top(4);

        let console_title = gtk::Label::builder()
            .label(tr("💻 Registro Eventi & Console Operativa", "💻 Event Log & Operation Console"))
            .halign(gtk::Align::Start)
            .hexpand(true)
            .css_classes(vec!["info-label".to_string()])
            .build();
        console_header.append(&console_title);

        let btn_clear_log = gtk::Button::builder()
            .label(tr("Pulisci", "Clear"))
            .css_classes(vec!["btn-outline".to_string()])
            .build();
        console_header.append(&btn_clear_log);

        let btn_copy_log = gtk::Button::builder()
            .label(tr("Copia Log", "Copy Log"))
            .css_classes(vec!["btn-outline".to_string()])
            .build();
        console_header.append(&btn_copy_log);

        console_box.append(&console_header);

        let log_view = gtk::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .can_focus(false)
            .wrap_mode(gtk::WrapMode::WordChar)
            .css_classes(vec!["console-text".to_string()])
            .build();

        let log_scroll = gtk::ScrolledWindow::builder()
            .child(&log_view)
            .vexpand(true)
            .build();
        console_box.append(&log_scroll);

        // Log Function setup
        let log_buffer = log_view.buffer();
        log_buffer.create_tag(Some("log-info"), &[("foreground", &"#36b37e")]);
        log_buffer.create_tag(Some("log-warn"), &[("foreground", &"#ffab00")]);
        log_buffer.create_tag(Some("log-error"), &[("foreground", &"#ff5630")]);
        log_buffer.create_tag(Some("log-success"), &[("foreground", &"#00875a")]);
        log_buffer.create_tag(Some("log-debug"), &[("foreground", &"#6554c0")]);

        let log_scroll_c = log_scroll.clone();
        let log_buf_c = log_buffer.clone();
        let log_fn: Rc<dyn Fn(&str, &str)> = Rc::new(move |level: &str, msg: &str| {
            let mut iter = log_buf_c.end_iter();
            let timestamp = chrono::Local::now().format("%H:%M:%S");
            let line = format!("[{}] {}: {}\n", timestamp, level.to_uppercase(), msg);
            let tag_name = format!("log-{}", level);
            log_buf_c.insert_with_tags_by_name(&mut iter, &line, &[&tag_name]);

            let adj = log_scroll_c.vadjustment();
            adj.set_value(adj.upper() - adj.page_size());
        });

        // Handler Pulisci / Copia Log
        let log_buf_clear = log_buffer.clone();
        btn_clear_log.connect_clicked(move |_| {
            log_buf_clear.set_text("");
        });

        let log_buf_copy = log_buffer.clone();
        let log_c_copy = log_fn.clone();
        btn_copy_log.connect_clicked(move |_| {
            if let Some(display) = gtk::gdk::Display::default() {
                let start = log_buf_copy.start_iter();
                let end = log_buf_copy.end_iter();
                let text = log_buf_copy.text(&start, &end, false);
                display.clipboard().set_text(&text);
                log_c_copy("info", tr("Registro eventi copiato negli appunti.", "Event log copied to clipboard."));
            }
        });

        // Inizializza i singoli Tab
        let tab_identity = IdentityTab::new();
        notebook.append_page(&tab_identity.container, Some(&gtk::Label::new(Some(tr("👤 Titolare", "👤 Card Holder")))));

        let tab_certs = CertificatesTab::new(window.clone().upcast(), log_fn.clone());
        notebook.append_page(&tab_certs.container, Some(&gtk::Label::new(Some(tr("📜 Certificati", "📜 Certificates")))));

        let tab_pin = PinTab::new(window.clone().upcast(), log_fn.clone());
        notebook.append_page(&tab_pin.container, Some(&gtk::Label::new(Some(tr("🔑 Gestione PIN", "🔑 PIN Management")))));

        let tab_hw = HardwareTab::new();
        notebook.append_page(&tab_hw.container, Some(&gtk::Label::new(Some(tr("💳 Hardware", "💳 Hardware")))));

        let tab_sys = SystemTab::new(window.clone().upcast(), log_fn.clone());
        notebook.append_page(&tab_sys.container, Some(&gtk::Label::new(Some(tr("⚙️ Driver & Servizi", "⚙️ Driver & Services")))));

        main_box.append(&notebook);
        main_box.append(&console_box);

        // Handler About Dialog
        let win_about = window.clone();
        about_btn.connect_clicked(move |_| {
            let about = gtk::AboutDialog::builder()
                .transient_for(&win_about)
                .modal(true)
                .program_name(tr("Gestore Smart Card", "Smart Card Manager"))
                .version("0.2.2 (GTK4 Rust Edition)")
                .comments(tr(
                    "Applicazione nativa GTK4 per la gestione completa delle Smart Card Modello ATe e CNS: lettura anagrafica, certificati X.509, gestione PIN/PUK e diagnostica hardware/driver.",
                    "Native GTK4 application for complete management of Modello ATe and CNS smart cards: holder data, X.509 certificates, PIN/PUK management, and hardware/driver diagnostics.",
                ))
                .authors(vec!["Smart Card Suite Maintainers".to_string()])
                .copyright("© 2026 ATe / CNS Rust Smart Card Project")
                .license_type(gtk::License::MitX11)
                .build();
            about.present();
        });

        // Stato applicativo condiviso
        let current_state: Rc<RefCell<Option<FullCardData>>> = Rc::new(RefCell::new(None));
        let last_serial: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let last_presence: Rc<RefCell<Option<CardState>>> = Rc::new(RefCell::new(None));

        let apply_absent_ui = {
            let sb_box = status_banner.clone();
            let sb_icon = status_icon.clone();
            let sb_title = status_title.clone();
            let sb_sub = status_subtitle.clone();
            let t_id = tab_identity.clone();
            let t_cert = tab_certs.clone();
            let t_pin = tab_pin.clone();
            let t_hw = tab_hw.clone();
            let cur_st = current_state.clone();
            let l_ser = last_serial.clone();

            Rc::new(move |title_text: &str, subtitle_text: &str| {
                *l_ser.borrow_mut() = None;
                *cur_st.borrow_mut() = None;

                sb_box.remove_css_class("status-banner-inserted");
                sb_box.remove_css_class("status-banner-noreader");
                sb_box.add_css_class("status-banner-absent");

                sb_icon.set_icon_name(Some("dialog-warning-symbolic"));
                sb_title.set_label(title_text);
                sb_sub.set_label(subtitle_text);

                t_id.clear();
                t_cert.clear();
                t_pin.set_enabled(false);
                t_hw.clear();
            })
        };

        let apply_noreader_ui = {
            let sb_box = status_banner.clone();
            let sb_icon = status_icon.clone();
            let sb_title = status_title.clone();
            let sb_sub = status_subtitle.clone();
            let t_id = tab_identity.clone();
            let t_cert = tab_certs.clone();
            let t_pin = tab_pin.clone();
            let t_hw = tab_hw.clone();
            let cur_st = current_state.clone();
            let l_ser = last_serial.clone();

            Rc::new(move || {
                *l_ser.borrow_mut() = None;
                *cur_st.borrow_mut() = None;

                sb_box.remove_css_class("status-banner-inserted");
                sb_box.remove_css_class("status-banner-absent");
                sb_box.add_css_class("status-banner-noreader");

                sb_icon.set_icon_name(Some("dialog-error-symbolic"));
                sb_title.set_label(tr("Nessun Lettore Rilevato", "No Reader Detected"));
                sb_sub.set_label(tr(
                    "Verificare che il lettore smart card sia collegato via USB.",
                    "Verify that the smart card reader is connected via USB.",
                ));

                t_id.clear();
                t_cert.clear();
                t_pin.set_enabled(false);
                t_hw.clear();
            })
        };

        // Procedura di ricarica/scansione asincrona (non bloccante sul main loop GTK)
        let do_reload = {
            let log_r = log_fn.clone();
            let spin_r = top_spinner.clone();
            let btn_r = refresh_btn.clone();

            Rc::new(move || {
                spin_r.set_visible(true);
                spin_r.set_spinning(true);
                btn_r.set_sensitive(false);
                log_r("info", tr("Avvio lettura completa dati smart card e certificati...", "Starting full reading of smart card data and certificates..."));

                std::thread::spawn(move || {
                    let presence = check_card_presence();
                    let data = read_full_card();
                    dispatch_ui_update(UiUpdate::ReloadFinished { presence, data });
                });
            })
        };

        {
            let spin_c = top_spinner.clone();
            let btn_c = refresh_btn.clone();
            let log_c = log_fn.clone();
            let sb_box_c = status_banner.clone();
            let sb_icon_c = status_icon.clone();
            let sb_title_c = status_title.clone();
            let sb_sub_c = status_subtitle.clone();
            let t_id_c = tab_identity.clone();
            let t_cert_c = tab_certs.clone();
            let t_pin_c = tab_pin.clone();
            let t_hw_c = tab_hw.clone();
            let cur_st_c = current_state.clone();
            let l_ser_c = last_serial.clone();
            let l_pres_c = last_presence.clone();
            let absent_ui = apply_absent_ui.clone();
            let noreader_ui = apply_noreader_ui.clone();
            let reload_on_event = do_reload.clone();

            let handler: UiUpdateHandler = Rc::new(move |update| match update {
                UiUpdate::ReloadFinished { presence, data } => {
                    spin_c.set_spinning(false);
                    spin_c.set_visible(false);
                    btn_c.set_sensitive(true);

                    match data {
                        Ok(data) => {
                            let ser = data.serial.clone();
                            let model_desc = data.model.description().to_string();
                            let reader_name = data.reader.clone();

                            log_c("success", &format!("{}: '{}', {}: {}", tr("Smart Card letta con successo: Seriale", "Smart Card successfully read: Serial"), ser, tr("Modello", "Model"), model_desc));

                            sb_box_c.remove_css_class("status-banner-absent");
                            sb_box_c.remove_css_class("status-banner-noreader");
                            sb_box_c.add_css_class("status-banner-inserted");

                            sb_icon_c.set_icon_name(Some("emblem-ok-symbolic"));
                            sb_title_c.set_label(&format!("{}: {}", tr("Smart Card Inserita", "Smart Card Inserted"), ser));
                            sb_sub_c.set_label(&format!("{} | {}: {}", model_desc, tr("Lettore", "Reader"), reader_name));

                            t_id_c.update(Some(&data));
                            t_cert_c.update(Some(&data));
                            t_pin_c.set_enabled(true);
                            t_hw_c.update(Some(&data));

                            *l_pres_c.borrow_mut() = Some(CardState::CardPresent { serial: ser.clone() });
                            *l_ser_c.borrow_mut() = Some(ser);
                            *cur_st_c.borrow_mut() = Some(data);
                        }
                        Err(e) => {
                            log_c("warn", &format!("{}: {}", tr("Nessuna carta o errore di lettura", "No card or read error"), e));
                            *l_pres_c.borrow_mut() = Some(presence.clone());

                            match presence {
                                CardState::NoReader => noreader_ui(),
                                CardState::CardAbsent { reader } => {
                                    let sub = format!("{}: '{}'", tr("Nessuna carta presente nel lettore", "No card present in reader"), reader);
                                    absent_ui(tr("Nessuna Smart Card Inserita", "No Smart Card Inserted"), &sub);
                                }
                                CardState::CardPresent { .. } => {
                                    absent_ui(
                                        tr("Nessuna Smart Card Inserita", "No Smart Card Inserted"),
                                        tr("Inserire la carta nel lettore per eseguire le operazioni.", "Insert card into reader to perform operations."),
                                    );
                                }
                            }
                        }
                    }
                }
                UiUpdate::PresenceChanged(presence) => {
                    let prev_presence = l_pres_c.borrow().clone();
                    if prev_presence.as_ref() == Some(&presence) {
                        return;
                    }
                    let had_card = l_ser_c.borrow().is_some();
                    *l_pres_c.borrow_mut() = Some(presence.clone());

                    match presence {
                        CardState::CardPresent { serial } => {
                            let prev_ser = l_ser_c.borrow().clone();
                            if prev_ser.as_ref() != Some(&serial) {
                                log_c("info", &format!("{}: {}, {}...", tr("Nuova smart card inserita (Seriale", "New smart card inserted (Serial"), serial, tr("caricamento dati", "loading data")));
                                reload_on_event();
                            }
                        }
                        CardState::CardAbsent { reader } => {
                            let sub = format!("{}: '{}'", tr("Nessuna carta presente nel lettore", "No card present in reader"), reader);
                            if had_card {
                                log_c("warn", tr("Smart card rimossa dal lettore.", "Smart card removed from reader."));
                                absent_ui(tr("Smart Card Rimossa", "Smart Card Removed"), &sub);
                            } else {
                                log_c("info", &format!("{}: {}", tr("Lettore smart card collegato", "Smart card reader connected"), reader));
                                absent_ui(tr("Nessuna Smart Card Inserita", "No Smart Card Inserted"), &sub);
                            }
                        }
                        CardState::NoReader => {
                            log_c("warn", tr("Lettore smart card scollegato.", "Smart card reader disconnected."));
                            noreader_ui();
                        }
                    }
                }
            });

            UI_UPDATE_HANDLER.with(|cell| {
                *cell.borrow_mut() = Some(handler);
            });
        }

        // Pulsante Ricarica Dati
        let reload_action = do_reload.clone();
        refresh_btn.connect_clicked(move |_| {
            reload_action();
        });

        // Monitoraggio passivo ad eventi PC/SC & PKCS#11 C_WaitForSlotEvent (zero polling)
        let stop_monitor = Arc::new(AtomicBool::new(false));
        let pcsc_wait_handle = Arc::new(Mutex::new(0 as std::ffi::c_ulong));
        {
            let stop_flag = stop_monitor.clone();
            let wait_handle = pcsc_wait_handle.clone();
            std::thread::spawn(move || {
                while !stop_flag.load(Ordering::SeqCst) {
                    match wait_for_slot_event_blocking(&stop_flag, &wait_handle) {
                        SlotWaitOutcome::Changed => {
                            if stop_flag.load(Ordering::SeqCst) {
                                break;
                            }
                            let presence = check_card_presence();
                            dispatch_ui_update(UiUpdate::PresenceChanged(presence));
                        }
                        SlotWaitOutcome::Finalized => break,
                        SlotWaitOutcome::Error(_) => {
                            for _ in 0..15 {
                                if stop_flag.load(Ordering::SeqCst) {
                                    return;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(100));
                            }
                        }
                    }
                }
            });
        }

        let stop_on_close = stop_monitor.clone();
        let wait_on_close = pcsc_wait_handle.clone();
        window.connect_close_request(move |_| {
            stop_on_close.store(true, Ordering::SeqCst);
            UI_UPDATE_HANDLER.with(|cell| {
                *cell.borrow_mut() = None;
            });
            shutdown_pkcs11_events(&wait_on_close);
            glib::Propagation::Proceed
        });

        // Handler cambio lingua a runtime
        {
            let win_l = window.clone();
            let ref_b = refresh_btn.clone();
            let ab_b = about_btn.clone();
            let noteb = notebook.clone();
            let con_t = console_title.clone();
            let cl_b = btn_clear_log.clone();
            let cp_b = btn_copy_log.clone();
            let sb_t = status_title.clone();
            let sb_s = status_subtitle.clone();
            let cur_s = current_state.clone();
            let last_p_l = last_presence.clone();
            let t_id_l = tab_identity.clone();
            let t_cert_l = tab_certs.clone();
            let t_pin_l = tab_pin.clone();
            let t_hw_l = tab_hw.clone();
            let t_sys_l = tab_sys.clone();
            let log_l = log_fn.clone();

            lang_dropdown.connect_selected_notify(move |dd| {
                let sel = dd.selected();
                let target_lang = if sel == 0 { Language::Italian } else { Language::English };
                if target_lang != current_language() {
                    set_language(target_lang);

                    // Aggiorna etichette finestra e header
                    win_l.set_title(Some(tr("Gestore Smart Card", "Smart Card Manager")));
                    ref_b.set_label(tr("🔄 Ricarica Dati", "🔄 Reload Data"));
                    ref_b.set_tooltip_text(Some(tr("Rileva la smart card e rilegge tutti i certificati e dati anagrafici", "Detects the smart card and reloads all certificates and personal data")));
                    ab_b.set_tooltip_text(Some(tr("Informazioni sull'applicazione", "About this application")));

                    // Aggiorna linguette Notebook
                    noteb.set_tab_label_text(&t_id_l.container, tr("👤 Titolare", "👤 Card Holder"));
                    noteb.set_tab_label_text(&t_cert_l.container, tr("📜 Certificati", "📜 Certificates"));
                    noteb.set_tab_label_text(&t_pin_l.container, tr("🔑 Gestione PIN", "🔑 PIN Management"));
                    noteb.set_tab_label_text(&t_hw_l.container, tr("💳 Hardware", "💳 Hardware"));
                    noteb.set_tab_label_text(&t_sys_l.container, tr("⚙️ Driver & Servizi", "⚙️ Driver & Services"));

                    // Aggiorna console
                    con_t.set_label(tr("💻 Registro Eventi & Console Operativa", "💻 Event Log & Operation Console"));
                    cl_b.set_label(tr("Pulisci", "Clear"));
                    cp_b.set_label(tr("Copia Log", "Copy Log"));

                    // Aggiorna banner di stato
                    if let Some(card_data) = cur_s.borrow().as_ref() {
                        sb_t.set_label(&format!("{}: {}", tr("Smart Card Inserita", "Smart Card Inserted"), card_data.serial));
                        sb_s.set_label(&format!("{} | {}: {}", card_data.model.description(), tr("Lettore", "Reader"), card_data.reader));
                    } else if matches!(*last_p_l.borrow(), Some(CardState::NoReader)) {
                        sb_t.set_label(tr("Nessun Lettore Rilevato", "No Reader Detected"));
                        sb_s.set_label(tr(
                            "Verificare che il lettore smart card sia collegato via USB.",
                            "Verify that the smart card reader is connected via USB.",
                        ));
                    } else {
                        sb_t.set_label(tr("Nessuna Smart Card Rilevata", "No Smart Card Detected"));
                        sb_s.set_label(tr(
                            "Inserire la tessera Modello ATe nel lettore per visualizzare i dati.",
                            "Insert smart card into reader to view data.",
                        ));
                    }

                    // Aggiorna i singoli Tab
                    t_id_l.refresh_language();
                    t_cert_l.refresh_language();
                    t_pin_l.refresh_language();
                    t_hw_l.refresh_language();
                    t_sys_l.refresh_language();

                    log_l("info", tr("Lingua interfaccia cambiata in Italiano.", "Interface language switched to English."));
                }
            });
        }

        // Trigger iniziale di scansione all'avvio
        do_reload();

        log_fn("info", tr("Gestore Smart Card v0.2.2 avviato con successo.", "Smart Card Manager v0.2.2 started successfully."));
        window.present();
    }
}
