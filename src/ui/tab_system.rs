use gtk4 as gtk;
use gtk::prelude::*;
use std::rc::Rc;
use std::process::Command;

use crate::card_engine::check_driver_status;
use crate::i18n::tr;
use crate::ui::dialogs::show_message;
use crate::ui::{add_badge_row, add_grid_row as add_text_row, clear_grid, create_card_with_title, get_card_body};

#[derive(Clone)]
pub struct SystemTab {
    pub container: gtk::Box,
    lbl_title_driver: gtk::Label,
    lbl_title_daemons: gtk::Label,
    lbl_title_tools: gtk::Label,
    desc_tools: gtk::Label,
    btn_refresh: gtk::Button,
    btn_test_slots: gtk::Button,
    btn_info: gtk::Button,
    btn_ldd: gtk::Button,
    grid_driver: gtk::Grid,
    grid_daemons: gtk::Grid,
}

impl SystemTab {
    pub fn new(parent_window: gtk::Window, log_fn: Rc<dyn Fn(&str, &str)>) -> Self {
        let container = gtk::Box::new(gtk::Orientation::Vertical, 12);
        container.set_hexpand(true);
        container.set_vexpand(true);
        container.set_margin_start(16);
        container.set_margin_end(16);
        container.set_margin_top(16);
        container.set_margin_bottom(16);

        let scroll = gtk::ScrolledWindow::builder()
            .vexpand(true)
            .hexpand(true)
            .build();

        let content_box = gtk::Box::new(gtk::Orientation::Vertical, 14);

        // 1. Card Modulo Driver PKCS#11
        let (card_driver, lbl_title_driver) = create_card_with_title(tr("📦 Modulo Driver PKCS#11 Nativo", "📦 Native PKCS#11 Driver Module"));
        let body_d = get_card_body(&card_driver);

        let grid_driver = gtk::Grid::builder()
            .row_spacing(8)
            .column_spacing(20)
            .build();
        grid_driver.add_css_class("info-grid");
        body_d.append(&grid_driver);
        content_box.append(&card_driver);

        // 2. Card Demoni & Sottosistema PC/SC
        let (card_daemons, lbl_title_daemons) = create_card_with_title(tr("⚙️ Demoni & Sottosistema PC/SC", "⚙️ Daemons & PC/SC Subsystem"));
        let body_s = get_card_body(&card_daemons);

        let grid_daemons = gtk::Grid::builder()
            .row_spacing(8)
            .column_spacing(20)
            .build();
        grid_daemons.add_css_class("info-grid");
        body_s.append(&grid_daemons);
        content_box.append(&card_daemons);

        // 3. Card Strumenti di Diagnostica & Test
        let (card_tools, lbl_title_tools) = create_card_with_title(tr("🧪 Strumenti di Diagnostica & Verifica", "🧪 Diagnostic & Verification Tools"));
        let body_t = get_card_body(&card_tools);

        let desc_tools = gtk::Label::builder()
            .label(tr(
                "Strumenti integrati per verificare l'integrità del driver, le dipendenze dinamiche e la comunicazione con gli slot PC/SC.",
                "Integrated tools to verify driver integrity, dynamic dependencies, and communication with PC/SC slots.",
            ))
            .wrap(true)
            .xalign(0.0)
            .margin_bottom(10)
            .build();
        body_t.append(&desc_tools);

        let action_bar = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        action_bar.set_margin_top(4);

        let btn_refresh = gtk::Button::builder()
            .label(tr("🔄 Riesegui Diagnostica", "🔄 Re-run Diagnostics"))
            .css_classes(vec!["btn-outline".to_string()])
            .build();
        action_bar.append(&btn_refresh);

        let btn_test_slots = gtk::Button::builder()
            .label(tr("🧪 Test Slot & Token (pkcs11-tool -L)", "🧪 Test Slot & Token (pkcs11-tool -L)"))
            .css_classes(vec!["btn-primary".to_string()])
            .build();
        action_bar.append(&btn_test_slots);

        let btn_info = gtk::Button::builder()
            .label(tr("ℹ️ Info Modulo (pkcs11-tool -I)", "ℹ️ Module Info (pkcs11-tool -I)"))
            .css_classes(vec!["btn-outline".to_string()])
            .build();
        action_bar.append(&btn_info);

        let btn_ldd = gtk::Button::builder()
            .label(tr("📋 Dipendenze Librerie (ldd)", "📋 Library Dependencies (ldd)"))
            .css_classes(vec!["btn-outline".to_string()])
            .build();
        action_bar.append(&btn_ldd);

        body_t.append(&action_bar);
        content_box.append(&card_tools);

        scroll.set_child(Some(&content_box));
        container.append(&scroll);

        let tab = Self {
            container,
            lbl_title_driver,
            lbl_title_daemons,
            lbl_title_tools,
            desc_tools,
            btn_refresh: btn_refresh.clone(),
            btn_test_slots: btn_test_slots.clone(),
            btn_info: btn_info.clone(),
            btn_ldd: btn_ldd.clone(),
            grid_driver,
            grid_daemons,
        };

        // Event Handlers
        let tab_c = tab.clone();
        let log_c = log_fn.clone();
        btn_refresh.connect_clicked(move |_| {
            tab_c.refresh();
            log_c("info", tr("Diagnostica driver e servizi aggiornata.", "Driver and services diagnostics refreshed."));
        });

        // Test pkcs11-tool -L
        let win_slots = parent_window.clone();
        let log_slots = log_fn.clone();
        btn_test_slots.connect_clicked(move |_| {
            let out = Command::new("pkcs11-tool")
                .args(["--module", "/usr/local/lib/pkcs11/libate_pkcs11.so", "-L"])
                .output();

            match out {
                Ok(o) => {
                    let stdout = String::from_utf8_lossy(&o.stdout).to_string();
                    let stderr = String::from_utf8_lossy(&o.stderr).to_string();
                    if o.status.success() {
                        log_slots("success", tr("Test PKCS#11 C_GetSlotList completato con successo.", "PKCS#11 C_GetSlotList test completed successfully."));
                        show_message(
                            &win_slots,
                            tr("Verifica Slot & Token PKCS#11", "PKCS#11 Slot & Token Verification"),
                            &format!("{}\n\n{}", tr("Il modulo PKCS#11 risponde correttamente:", "The PKCS#11 module responds correctly:"), stdout),
                            false,
                        );
                    } else {
                        log_slots("error", &format!("{}: {}", tr("Test PKCS#11 fallito", "PKCS#11 test failed"), stderr));
                        show_message(
                            &win_slots,
                            tr("Test Fallito", "Test Failed"),
                            &format!("{}:\n{}", tr("pkcs11-tool ha restituito un errore", "pkcs11-tool returned an error"), stderr),
                            true,
                        );
                    }
                }
                Err(e) => {
                    log_slots("error", &format!("{}: {}", tr("Impossibile eseguire pkcs11-tool", "Unable to execute pkcs11-tool"), e));
                    show_message(
                        &win_slots,
                        tr("Errore Esecuzione", "Execution Error"),
                        &format!("{}:\n{}", tr("Comando pkcs11-tool non trovato", "pkcs11-tool command not found"), e),
                        true,
                    );
                }
            }
        });

        // Test pkcs11-tool -I
        let win_info = parent_window.clone();
        let log_info = log_fn.clone();
        btn_info.connect_clicked(move |_| {
            let out = Command::new("pkcs11-tool")
                .args(["--module", "/usr/local/lib/pkcs11/libate_pkcs11.so", "-I"])
                .output();

            match out {
                Ok(o) => {
                    let stdout = String::from_utf8_lossy(&o.stdout).to_string();
                    if o.status.success() {
                        log_info("info", tr("Informazioni C_GetInfo ottenute con successo.", "C_GetInfo information obtained successfully."));
                        show_message(
                            &win_info,
                            tr("Dettagli Modulo PKCS#11 (C_GetInfo)", "PKCS#11 Module Details (C_GetInfo)"),
                            &format!("{}\n\n{}", tr("Informazioni Cryptoki e vendor libreria:", "Cryptoki and library vendor information:"), stdout),
                            false,
                        );
                    } else {
                        let stderr = String::from_utf8_lossy(&o.stderr).to_string();
                        log_info("error", &format!("{}: {}", tr("Lettura C_GetInfo fallita", "C_GetInfo read failed"), stderr));
                        show_message(
                            &win_info,
                            tr("Errore", "Error"),
                            &format!("{}:\n{}", tr("Impossibile leggere le informazioni del modulo", "Failed to read module information"), stderr),
                            true,
                        );
                    }
                }
                Err(e) => {
                    log_info("error", &format!("{}: {}", tr("pkcs11-tool non trovato", "pkcs11-tool not found"), e));
                    show_message(
                        &win_info,
                        tr("Errore", "Error"),
                        &format!("{}:\n{}", tr("Comando pkcs11-tool non trovato", "pkcs11-tool command not found"), e),
                        true,
                    );
                }
            }
        });

        // Test ldd
        let win_ldd = parent_window.clone();
        let log_ldd = log_fn.clone();
        btn_ldd.connect_clicked(move |_| {
            let out = Command::new("ldd")
                .arg("/usr/local/lib/pkcs11/libate_pkcs11.so")
                .output();

            match out {
                Ok(o) => {
                    let stdout = String::from_utf8_lossy(&o.stdout).to_string();
                    log_ldd("info", tr("Verifica dipendenze shared object completata.", "Shared object dependencies verification completed."));
                    show_message(
                        &win_ldd,
                        tr("Dipendenze Shared Object (ldd)", "Shared Object Dependencies (ldd)"),
                        &format!("{}:\n\n{}", tr("Librerie dinamiche collegate a /usr/local/lib/pkcs11/libate_pkcs11.so", "Dynamic libraries linked to /usr/local/lib/pkcs11/libate_pkcs11.so"), stdout),
                        false,
                    );
                }
                Err(e) => {
                    log_ldd("error", &format!("{}: {}", tr("Comando ldd fallito", "ldd command failed"), e));
                    show_message(
                        &win_ldd,
                        tr("Errore", "Error"),
                        &format!("{}:\n{}", tr("Impossibile eseguire ldd", "Failed to execute ldd"), e),
                        true,
                    );
                }
            }
        });

        tab.refresh();
        tab
    }

    pub fn refresh_language(&self) {
        self.lbl_title_driver.set_label(tr("📦 Modulo Driver PKCS#11 Nativo", "📦 Native PKCS#11 Driver Module"));
        self.lbl_title_daemons.set_label(tr("⚙️ Demoni & Sottosistema PC/SC", "⚙️ Daemons & PC/SC Subsystem"));
        self.lbl_title_tools.set_label(tr("🧪 Strumenti di Diagnostica & Verifica", "🧪 Diagnostic & Verification Tools"));

        self.desc_tools.set_label(tr(
            "Strumenti integrati per verificare l'integrità del driver, le dipendenze dinamiche e la comunicazione con gli slot PC/SC.",
            "Integrated tools to verify driver integrity, dynamic dependencies, and communication with PC/SC slots.",
        ));

        self.btn_refresh.set_label(tr("🔄 Riesegui Diagnostica", "🔄 Re-run Diagnostics"));
        self.btn_test_slots.set_label(tr("🧪 Test Slot & Token (pkcs11-tool -L)", "🧪 Test Slot & Token (pkcs11-tool -L)"));
        self.btn_info.set_label(tr("ℹ️ Info Modulo (pkcs11-tool -I)", "ℹ️ Module Info (pkcs11-tool -I)"));
        self.btn_ldd.set_label(tr("📋 Dipendenze Librerie (ldd)", "📋 Library Dependencies (ldd)"));

        self.refresh();
    }

    pub fn refresh(&self) {
        let status = check_driver_status();

        clear_grid(&self.grid_driver);
        clear_grid(&self.grid_daemons);

        // --- Griglia Driver ---
        let (inst_txt, inst_cls) = if status.driver_installed {
            (tr("INSTALLATO E PRONTO", "INSTALLED AND READY"), "badge-success")
        } else {
            (tr("NON TROVATO", "NOT FOUND"), "badge-danger")
        };
        add_badge_row(&self.grid_driver, 0, tr("Stato Installazione", "Installation Status"), inst_txt, inst_cls);
        add_text_row(&self.grid_driver, 1, tr("Percorso Modulo", "Module Path"), &status.driver_path, true);
        add_text_row(&self.grid_driver, 2, tr("Descrizione Libreria", "Library Description"), &status.library_desc, false);
        add_text_row(&self.grid_driver, 3, tr("Produttore / Vendor", "Manufacturer / Vendor"), &status.manufacturer, false);
        add_text_row(&self.grid_driver, 4, tr("Standard Cryptoki", "Cryptoki Standard"), &status.cryptoki_version, false);
        add_text_row(&self.grid_driver, 5, tr("Versione Libreria", "Library Version"), &status.library_version, false);
        add_text_row(&self.grid_driver, 6, tr("Dimensione File", "File Size"), &status.file_size_str, false);
        add_text_row(&self.grid_driver, 7, tr("Permessi & Owner", "Permissions & Owner"), &format!("{} | {}", status.permissions_str, status.owner_str), true);
        add_text_row(&self.grid_driver, 8, tr("Formato Binario", "Binary Format"), &status.architecture, false);
        add_text_row(&self.grid_driver, 9, tr("Data Ultima Modifica", "Last Modified Date"), &status.last_modified_str, false);
        add_text_row(&self.grid_driver, 10, tr("Target Compatibilità", "Target Compatibility"), &status.card_compatibility, false);

        // --- Griglia Demoni & Servizi ---
        let (pcscd_txt, pcscd_cls) = if status.pcscd_active {
            (tr("ATTIVO (in esecuzione)", "ACTIVE (running)"), "badge-success")
        } else if status.pcscd_socket_active {
            (tr("ATTIVO ON-DEMAND (socket in ascolto)", "ACTIVE ON-DEMAND (socket listening)"), "badge-success")
        } else {
            (tr("INATTIVO (avviare con sudo systemctl start pcscd)", "INACTIVE (start with sudo systemctl start pcscd)"), "badge-danger")
        };
        add_badge_row(&self.grid_daemons, 0, tr("Demone Smart Card (pcscd.service)", "Smart Card Daemon (pcscd.service)"), pcscd_txt, pcscd_cls);

        let (sock_txt, sock_cls) = if status.pcscd_socket_active {
            (tr("ATTIVO (in ascolto)", "ACTIVE (listening)"), "badge-success")
        } else {
            (tr("INATTIVO", "INACTIVE"), "badge-danger")
        };
        add_badge_row(&self.grid_daemons, 1, tr("Attivazione Socket (pcscd.socket)", "Socket Activation (pcscd.socket)"), sock_txt, sock_cls);

        let pcsclite_msg = if status.pcsclite_installed {
            format!("{}: {}", tr("PRESENTE", "PRESENT"), status.pcsclite_path)
        } else {
            tr("NON TROVATA (pacchetto libpcsclite1 mancante)", "NOT FOUND (package libpcsclite1 missing)").to_string()
        };
        let pcsclite_cls = if status.pcsclite_installed { "badge-success" } else { "badge-danger" };
        add_badge_row(&self.grid_daemons, 2, tr("Libreria Middleware (libpcsclite)", "Middleware Library (libpcsclite)"), &pcsclite_msg, pcsclite_cls);

        let readers_desc = if status.readers_found.is_empty() {
            tr("Nessun lettore smart card collegato al sistema", "No smart card readers connected to system").to_string()
        } else {
            format!("{}: {}", tr("Rilevato/i", "Detected"), status.readers_found.join(", "))
        };
        add_text_row(&self.grid_daemons, 3, tr("Lettori PC/SC Rilevati", "Detected PC/SC Readers"), &readers_desc, false);
    }
}
