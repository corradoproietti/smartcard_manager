use gtk4 as gtk;
use gtk::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::card_engine::{
    execute_change_pin, execute_unblock_pin, execute_verify_pin, PinResult, PinTarget,
};
use crate::i18n::tr;
use crate::ui::dialogs::{prompt_change_pin, prompt_pin};
use crate::ui::{create_card_with_title, get_card_body};

#[derive(Clone)]
pub struct PinTab {
    pub container: gtk::Box,
    status_box: gtk::Label,
    lbl_title_cns: gtk::Label,
    desc_cns: gtk::Label,
    btn_verify_cns: gtk::Button,
    btn_change_cns: gtk::Button,
    btn_unblock_cns: gtk::Button,
    lbl_title_sig: gtk::Label,
    desc_sig: gtk::Label,
    btn_verify_sig: gtk::Button,
    btn_change_sig: gtk::Button,
    btn_unblock_sig: gtk::Button,
    lbl_title_warn: gtk::Label,
    warn_lbl: gtk::Label,
}

impl PinTab {
    pub fn new(parent_window: gtk::Window, log_fn: Rc<dyn Fn(&str, &str)>) -> Self {
        let container = gtk::Box::new(gtk::Orientation::Vertical, 14);
        container.set_hexpand(true);
        container.set_vexpand(true);
        container.set_margin_start(16);
        container.set_margin_end(16);
        container.set_margin_top(16);
        container.set_margin_bottom(16);

        // Status banner per esito operazioni PIN
        let status_bar_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let spinner = gtk::Spinner::builder().spinning(false).visible(false).build();
        status_bar_box.append(&spinner);

        let status_box = gtk::Label::builder()
            .label(tr("Selezionare un'operazione PIN o PUK.", "Select a PIN or PUK operation."))
            .halign(gtk::Align::Start)
            .hexpand(true)
            .css_classes(vec!["pin-status-box".to_string()])
            .build();
        status_bar_box.append(&status_box);
        container.append(&status_bar_box);

        // Layout a due colonne per PIN Carta e PIN Firma
        let cols = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        cols.set_hexpand(true);

        // --- SCHEDA 1: PIN CARTA (CNS / AUTENTICAZIONE) ---
        let (card_cns, lbl_title_cns) = create_card_with_title(tr("🔑 PIN Carta (CNS / Autenticazione)", "🔑 Card PIN (CNS / Authentication)"));
        card_cns.set_hexpand(true);
        let body_cns = get_card_body(&card_cns);

        let desc_cns = gtk::Label::builder()
            .label(tr(
                "Il PIN Carta (5-8 cifre) consente l'autenticazione alle postazioni di lavoro, browser web e portali istituzionali CNS.",
                "The Card PIN (5-8 digits) enables authentication to workstations, web browsers, and CNS portals.",
            ))
            .wrap(true)
            .xalign(0.0)
            .margin_bottom(12)
            .build();
        body_cns.append(&desc_cns);

        let btn_box_cns = gtk::Box::new(gtk::Orientation::Vertical, 8);

        let btn_verify_cns = gtk::Button::builder()
            .label(tr("🔍 Verifica PIN Carta...", "🔍 Verify Card PIN..."))
            .css_classes(vec!["btn-outline".to_string()])
            .sensitive(false)
            .build();
        btn_box_cns.append(&btn_verify_cns);

        let btn_change_cns = gtk::Button::builder()
            .label(tr("🔄 Modifica PIN Carta...", "🔄 Change Card PIN..."))
            .css_classes(vec!["btn-outline".to_string()])
            .sensitive(false)
            .build();
        btn_box_cns.append(&btn_change_cns);

        let btn_unblock_cns = gtk::Button::builder()
            .label(tr("🔓 Sblocca PIN con PUK Carta...", "🔓 Unblock PIN with Card PUK..."))
            .css_classes(vec!["btn-outline".to_string()])
            .sensitive(false)
            .build();
        btn_box_cns.append(&btn_unblock_cns);

        body_cns.append(&btn_box_cns);
        cols.append(&card_cns);

        // --- SCHEDA 2: PIN FIRMA QUALIFICATA ---
        let (card_sig, lbl_title_sig) = create_card_with_title(tr("✍️ PIN Firma Digitale (Firma Qualificata)", "✍️ Digital Signature PIN (Qualified Signature)"));
        card_sig.set_hexpand(true);
        let body_sig = get_card_body(&card_sig);

        let desc_sig = gtk::Label::builder()
            .label(tr(
                "Il PIN di Firma (8 cifre) autorizza la firma crittografica con valore legale (Secure Messaging 3DES-CBC + Retail MAC).",
                "The Signature PIN (8 digits) authorizes legally binding cryptographic signatures (Secure Messaging 3DES-CBC + Retail MAC).",
            ))
            .wrap(true)
            .xalign(0.0)
            .margin_bottom(12)
            .build();
        body_sig.append(&desc_sig);

        let btn_box_sig = gtk::Box::new(gtk::Orientation::Vertical, 8);

        let btn_verify_sig = gtk::Button::builder()
            .label(tr("🔍 Verifica PIN Firma...", "🔍 Verify Signature PIN..."))
            .css_classes(vec!["btn-outline".to_string()])
            .sensitive(false)
            .build();
        btn_box_sig.append(&btn_verify_sig);

        let btn_change_sig = gtk::Button::builder()
            .label(tr("🔄 Modifica PIN Firma...", "🔄 Change Signature PIN..."))
            .css_classes(vec!["btn-outline".to_string()])
            .sensitive(false)
            .build();
        btn_box_sig.append(&btn_change_sig);

        let btn_unblock_sig = gtk::Button::builder()
            .label(tr("🔓 Sblocca PIN Firma con PUK...", "🔓 Unblock Signature PIN with PUK..."))
            .css_classes(vec!["btn-outline".to_string()])
            .sensitive(false)
            .build();
        btn_box_sig.append(&btn_unblock_sig);

        body_sig.append(&btn_box_sig);
        cols.append(&card_sig);

        container.append(&cols);

        // Avvertenza sui tentativi
        let (warning_card, lbl_title_warn) = create_card_with_title(tr("⚠️ Informazioni di Sicurezza Chip", "⚠️ Chip Security Information"));
        let body_w = get_card_body(&warning_card);
        let warn_lbl = gtk::Label::builder()
            .label(tr(
                "• L'inserimento consecutivo di 3 PIN errati provoca il blocco hardware irreversibile del PIN.\n• In caso di blocco, utilizzare il codice PUK corrispondente fornito in busta cieca al momento del rilascio.\n• Per la Firma Qualificata su Modello ATe, l'ambiente richiede la corretta autorizzazione gerarchica.",
                "• 3 consecutive incorrect PIN entries will cause an irreversible hardware PIN lock.\n• If locked, use the corresponding PUK code provided upon card issuance.\n• For Qualified Signatures on Modello ATe cards, the card requires hierarchical authorization.",
            ))
            .wrap(true)
            .xalign(0.0)
            .build();
        body_w.append(&warn_lbl);
        container.append(&warning_card);

        // Setup azioni dei pulsanti
        setup_pin_actions(
            &parent_window,
            &status_box,
            &spinner,
            &btn_verify_cns,
            &btn_change_cns,
            &btn_unblock_cns,
            &btn_verify_sig,
            &btn_change_sig,
            &btn_unblock_sig,
            log_fn,
        );

        Self {
            container,
            status_box,
            lbl_title_cns,
            desc_cns,
            btn_verify_cns,
            btn_change_cns,
            btn_unblock_cns,
            lbl_title_sig,
            desc_sig,
            btn_verify_sig,
            btn_change_sig,
            btn_unblock_sig,
            lbl_title_warn,
            warn_lbl,
        }
    }

    pub fn refresh_language(&self) {
        self.status_box.set_label(tr("Selezionare un'operazione PIN o PUK.", "Select a PIN or PUK operation."));

        self.lbl_title_cns.set_label(tr("🔑 PIN Carta (CNS / Autenticazione)", "🔑 Card PIN (CNS / Authentication)"));
        self.desc_cns.set_label(tr(
            "Il PIN Carta (5-8 cifre) consente l'autenticazione alle postazioni di lavoro, browser web e portali istituzionali CNS.",
            "The Card PIN (5-8 digits) enables authentication to workstations, web browsers, and CNS portals.",
        ));
        self.btn_verify_cns.set_label(tr("🔍 Verifica PIN Carta...", "🔍 Verify Card PIN..."));
        self.btn_change_cns.set_label(tr("🔄 Modifica PIN Carta...", "🔄 Change Card PIN..."));
        self.btn_unblock_cns.set_label(tr("🔓 Sblocca PIN con PUK Carta...", "🔓 Unblock PIN with Card PUK..."));

        self.lbl_title_sig.set_label(tr("✍️ PIN Firma Digitale (Firma Qualificata)", "✍️ Digital Signature PIN (Qualified Signature)"));
        self.desc_sig.set_label(tr(
            "Il PIN di Firma (8 cifre) autorizza la firma crittografica con valore legale (Secure Messaging 3DES-CBC + Retail MAC).",
            "The Signature PIN (8 digits) authorizes legally binding cryptographic signatures (Secure Messaging 3DES-CBC + Retail MAC).",
        ));
        self.btn_verify_sig.set_label(tr("🔍 Verifica PIN Firma...", "🔍 Verify Signature PIN..."));
        self.btn_change_sig.set_label(tr("🔄 Modifica PIN Firma...", "🔄 Change Signature PIN..."));
        self.btn_unblock_sig.set_label(tr("🔓 Sblocca PIN Firma con PUK...", "🔓 Unblock Signature PIN with PUK..."));

        self.lbl_title_warn.set_label(tr("⚠️ Informazioni di Sicurezza Chip", "⚠️ Chip Security Information"));
        self.warn_lbl.set_label(tr(
            "• L'inserimento consecutivo di 3 PIN errati provoca il blocco hardware irreversibile del PIN.\n• In caso di blocco, utilizzare il codice PUK corrispondente fornito in busta cieca al momento del rilascio.\n• Per la Firma Qualificata su Modello ATe, l'ambiente richiede la corretta autorizzazione gerarchica.",
            "• 3 consecutive incorrect PIN entries will cause an irreversible hardware PIN lock.\n• If locked, use the corresponding PUK code provided upon card issuance.\n• For Qualified Signatures on Modello ATe cards, the card requires hierarchical authorization.",
        ));
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.btn_verify_cns.set_sensitive(enabled);
        self.btn_change_cns.set_sensitive(enabled);
        self.btn_unblock_cns.set_sensitive(enabled);
        self.btn_verify_sig.set_sensitive(enabled);
        self.btn_change_sig.set_sensitive(enabled);
        self.btn_unblock_sig.set_sensitive(enabled);

        if !enabled {
            self.status_box.set_label(tr("Smart card non presente. Inserire la carta per gestire i PIN.", "Smart card absent. Insert card to manage PINs."));
            self.status_box.remove_css_class("pin-status-ok");
            self.status_box.remove_css_class("pin-status-err");
        }
    }
}

fn setup_pin_actions(
    parent: &gtk::Window,
    status_lbl: &gtk::Label,
    spinner: &gtk::Spinner,
    b_vc: &gtk::Button,
    b_cc: &gtk::Button,
    b_uc: &gtk::Button,
    b_vs: &gtk::Button,
    b_cs: &gtk::Button,
    b_us: &gtk::Button,
    log_fn: Rc<dyn Fn(&str, &str)>,
) {
    // 1. Verifica PIN Carta
    let win1 = parent.clone();
    let stat1 = status_lbl.clone();
    let spin1 = spinner.clone();
    let log1 = log_fn.clone();
    b_vc.connect_clicked(move |_| {
        let s_c = stat1.clone();
        let sp_c = spin1.clone();
        let l_c = log1.clone();
        prompt_pin(
            &win1,
            tr("Verifica PIN Carta (CNS)", "Verify Card PIN (CNS)"),
            tr("Inserire il PIN Carta (5-8 cifre):", "Enter Card PIN (5-8 digits):"),
            move |pin| {
                let op = tr("Verifica PIN Carta", "Card PIN Verification");
                run_async_op(s_c.clone(), sp_c.clone(), l_c.clone(), op, move || {
                    execute_verify_pin(PinTarget::CardPin, &pin, None)
                });
            },
        );
    });

    // 2. Modifica PIN Carta
    let win2 = parent.clone();
    let stat2 = status_lbl.clone();
    let spin2 = spinner.clone();
    let log2 = log_fn.clone();
    b_cc.connect_clicked(move |_| {
        let s_c = stat2.clone();
        let sp_c = spin2.clone();
        let l_c = log2.clone();
        prompt_change_pin(
            &win2,
            tr("Modifica PIN Carta", "Change Card PIN"),
            false,
            move |old_p, new_p| {
                let op = tr("Modifica PIN Carta", "Change Card PIN");
                run_async_op(s_c.clone(), sp_c.clone(), l_c.clone(), op, move || {
                    execute_change_pin(PinTarget::CardPin, &old_p, &new_p)
                });
            },
        );
    });

    // 3. Sblocco PIN Carta con PUK
    let win3 = parent.clone();
    let stat3 = status_lbl.clone();
    let spin3 = spinner.clone();
    let log3 = log_fn.clone();
    b_uc.connect_clicked(move |_| {
        let s_c = stat3.clone();
        let sp_c = spin3.clone();
        let l_c = log3.clone();
        prompt_change_pin(
            &win3,
            tr("Sblocco PIN Carta tramite PUK", "Unblock Card PIN with PUK"),
            true,
            move |puk, new_p| {
                let op = tr("Sblocco PIN Carta", "Card PIN Unblock");
                run_async_op(s_c.clone(), sp_c.clone(), l_c.clone(), op, move || {
                    execute_unblock_pin(PinTarget::CardPin, &puk, &new_p)
                });
            },
        );
    });

    // 4. Verifica PIN Firma Qualificata
    let win4 = parent.clone();
    let stat4 = status_lbl.clone();
    let spin4 = spinner.clone();
    let log4 = log_fn.clone();
    b_vs.connect_clicked(move |_| {
        let s_c = stat4.clone();
        let sp_c = spin4.clone();
        let l_c = log4.clone();
        let w_c = win4.clone();
        prompt_pin(
            &win4,
            tr("Verifica PIN Firma [Passo 1/2]", "Verify Signature PIN [Step 1/2]"),
            tr(
                "Inserisci il PIN Carta per sblocco gerarchico (lasciare vuoto se non richiesto):",
                "Enter Card PIN for hierarchical unlock (leave empty if not required):",
            ),
            move |pin_carta| {
                let pc_opt = if pin_carta.trim().is_empty() { None } else { Some(pin_carta) };
                let s_c2 = s_c.clone();
                let sp_c2 = sp_c.clone();
                let l_c2 = l_c.clone();
                prompt_pin(
                    &w_c,
                    tr("Verifica PIN Firma [Passo 2/2]", "Verify Signature PIN [Step 2/2]"),
                    tr("Inserire il PIN di Firma Digitale (8 cifre):", "Enter Digital Signature PIN (8 digits):"),
                    move |pin_firma| {
                        let pc = pc_opt.clone();
                        let op = tr("Verifica PIN Firma", "Signature PIN Verification");
                        run_async_op(s_c2.clone(), sp_c2.clone(), l_c2.clone(), op, move || {
                            execute_verify_pin(PinTarget::SignaturePin, &pin_firma, pc.as_deref())
                        });
                    },
                );
            },
        );
    });

    // 5. Modifica PIN Firma Qualificata
    let win5 = parent.clone();
    let stat5 = status_lbl.clone();
    let spin5 = spinner.clone();
    let log5 = log_fn.clone();
    b_cs.connect_clicked(move |_| {
        let s_c = stat5.clone();
        let sp_c = spin5.clone();
        let l_c = log5.clone();
        prompt_change_pin(
            &win5,
            tr("Modifica PIN Firma Digitale", "Change Digital Signature PIN"),
            false,
            move |old_p, new_p| {
                let op = tr("Modifica PIN Firma", "Change Signature PIN");
                run_async_op(s_c.clone(), sp_c.clone(), l_c.clone(), op, move || {
                    execute_change_pin(PinTarget::SignaturePin, &old_p, &new_p)
                });
            },
        );
    });

    // 6. Sblocco PIN Firma con PUK
    let win6 = parent.clone();
    let stat6 = status_lbl.clone();
    let spin6 = spinner.clone();
    let log6 = log_fn.clone();
    b_us.connect_clicked(move |_| {
        let s_c = stat6.clone();
        let sp_c = spin6.clone();
        let l_c = log6.clone();
        prompt_change_pin(
            &win6,
            tr("Sblocco PIN Firma tramite PUK Firma", "Unblock Signature PIN with PUK"),
            true,
            move |puk, new_p| {
                let op = tr("Sblocco PIN Firma", "Signature PIN Unblock");
                run_async_op(s_c.clone(), sp_c.clone(), l_c.clone(), op, move || {
                    execute_unblock_pin(PinTarget::SignaturePin, &puk, &new_p)
                });
            },
        );
    });
}

static NEXT_PIN_JOB_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static PENDING_PIN_JOBS: RefCell<HashMap<u64, Box<dyn FnOnce(Result<PinResult, String>)>>> = RefCell::new(HashMap::new());
}

fn run_async_op<F>(
    status_lbl: gtk::Label,
    spinner: gtk::Spinner,
    log_fn: Rc<dyn Fn(&str, &str)>,
    op_name: &'static str,
    f: F,
) where
    F: FnOnce() -> Result<PinResult, String> + Send + 'static,
{
    spinner.set_visible(true);
    spinner.set_spinning(true);
    status_lbl.set_label(&format!("{} '{}' {}...", tr("Operazione", "Operation"), op_name, tr("in corso sul chip", "in progress on chip")));
    status_lbl.remove_css_class("pin-status-ok");
    status_lbl.remove_css_class("pin-status-err");

    let job_id = NEXT_PIN_JOB_ID.fetch_add(1, Ordering::Relaxed);
    PENDING_PIN_JOBS.with(|cell| {
        cell.borrow_mut().insert(
            job_id,
            Box::new(move |result| {
                spinner.set_spinning(false);
                spinner.set_visible(false);

                match result {
                    Ok(PinResult::Success(msg)) => {
                        status_lbl.set_label(&format!("✅ {}: {}", op_name, msg));
                        status_lbl.add_css_class("pin-status-ok");
                        log_fn("success", &format!("{}: {}", op_name, msg));
                    }
                    Ok(PinResult::Incorrect { retries_left, sw_hex }) => {
                        let ret_str = retries_left
                            .map(|r| format!("{} {}", r, tr("tentativi rimasti", "attempts remaining")))
                            .unwrap_or_else(|| tr("tentativi limitati", "limited attempts").to_string());
                        let msg = format!("❌ {} ({})! {}: {}", tr("PIN Errato", "Incorrect PIN"), ret_str, tr("Stato", "Status"), sw_hex);
                        status_lbl.set_label(&msg);
                        status_lbl.add_css_class("pin-status-err");
                        log_fn("error", &format!("{}: {}", op_name, msg));
                    }
                    Ok(PinResult::Blocked(msg)) => {
                        let text = format!("🚫 {}! {}", tr("PIN BLOCCATO", "PIN BLOCKED"), msg);
                        status_lbl.set_label(&text);
                        status_lbl.add_css_class("pin-status-err");
                        log_fn("error", &format!("{}: {}", op_name, text));
                    }
                    Ok(PinResult::SecurityNotSatisfied(msg)) => {
                        let text = format!("⚠️ {}: {}", tr("Stato di sicurezza non soddisfatto", "Security condition not satisfied"), msg);
                        status_lbl.set_label(&text);
                        status_lbl.add_css_class("pin-status-err");
                        log_fn("warn", &format!("{}: {}", op_name, text));
                    }
                    Ok(PinResult::Error(msg)) => {
                        let text = format!("❌ {}: {}", tr("Errore operazione", "Operation error"), msg);
                        status_lbl.set_label(&text);
                        status_lbl.add_css_class("pin-status-err");
                        log_fn("error", &format!("{}: {}", op_name, text));
                    }
                    Err(err) => {
                        let text = format!("❌ {}: {}", tr("Errore di comunicazione", "Communication error"), err);
                        status_lbl.set_label(&text);
                        status_lbl.add_css_class("pin-status-err");
                        log_fn("error", &format!("{}: {}", op_name, text));
                    }
                }
            }),
        );
    });

    std::thread::spawn(move || {
        let res = f();
        glib::MainContext::default().invoke(move || {
            let cb = PENDING_PIN_JOBS.with(|cell| cell.borrow_mut().remove(&job_id));
            if let Some(callback) = cb {
                callback(res);
            }
        });
    });
}
