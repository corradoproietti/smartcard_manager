use gtk4 as gtk;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::card_engine::{export_certificate, CertDetail, FullCardData};
use crate::i18n::tr;
use crate::ui::dialogs::show_message;
use crate::ui::{add_grid_row as add_detail_row, clear_grid, create_card_with_title, get_card_body};

#[derive(Clone)]
pub struct CertificatesTab {
    pub container: gtk::Box,
    lbl_title_list: gtk::Label,
    lbl_title_details: gtk::Label,
    cert_listbox: gtk::ListBox,
    detail_grid: gtk::Grid,
    certs_data: Rc<RefCell<Vec<CertDetail>>>,
    selected_idx: Rc<RefCell<Option<usize>>>,
    export_pem_btn: gtk::Button,
    export_der_btn: gtk::Button,
    copy_fp_btn: gtk::Button,
}

impl CertificatesTab {
    pub fn new(parent_window: gtk::Window, log_fn: Rc<dyn Fn(&str, &str)>) -> Self {
        let container = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        container.set_hexpand(true);
        container.set_vexpand(true);
        container.set_margin_start(12);
        container.set_margin_end(12);
        container.set_margin_top(12);
        container.set_margin_bottom(12);

        let certs_data = Rc::new(RefCell::new(Vec::new()));
        let selected_idx = Rc::new(RefCell::new(None));

        // 1. Colonna Sinistra: Elenco Certificati sul Chip
        let (card_list, lbl_title_list) = create_card_with_title(tr("📜 Certificati sul Chip", "📜 Certificates on Chip"));
        card_list.set_width_request(300);
        let cert_listbox = gtk::ListBox::new();
        cert_listbox.set_selection_mode(gtk::SelectionMode::Single);
        cert_listbox.add_css_class("cert-list-container");

        let scroll_list = gtk::ScrolledWindow::builder()
            .child(&cert_listbox)
            .vexpand(true)
            .build();
        get_card_body(&card_list).append(&scroll_list);
        container.append(&card_list);

        // 2. Colonna Destra: Dettagli del Certificato Selezionato
        let (card_details, lbl_title_details) = create_card_with_title(tr("🔍 Dettagli Certificato X.509", "🔍 X.509 Certificate Details"));
        card_details.set_hexpand(true);

        let detail_vbox = gtk::Box::new(gtk::Orientation::Vertical, 10);
        detail_vbox.set_vexpand(true);

        let detail_grid = gtk::Grid::builder()
            .row_spacing(8)
            .column_spacing(18)
            .build();
        detail_grid.add_css_class("info-grid");

        let scroll_details = gtk::ScrolledWindow::builder()
            .child(&detail_grid)
            .vexpand(true)
            .build();
        detail_vbox.append(&scroll_details);

        // Toolbar pulsanti per esportazione e copia
        let action_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        action_bar.set_margin_top(6);

        let export_pem_btn = gtk::Button::builder()
            .label(tr("💾 Esporta (PEM / .crt)", "💾 Export (PEM / .crt)"))
            .sensitive(false)
            .css_classes(vec!["btn-outline".to_string()])
            .build();
        action_bar.append(&export_pem_btn);

        let export_der_btn = gtk::Button::builder()
            .label(tr("💾 Esporta (DER / .cer)", "💾 Export (DER / .cer)"))
            .sensitive(false)
            .css_classes(vec!["btn-outline".to_string()])
            .build();
        action_bar.append(&export_der_btn);

        let copy_fp_btn = gtk::Button::builder()
            .label(tr("📋 Copia Impronta", "📋 Copy Fingerprint"))
            .sensitive(false)
            .css_classes(vec!["btn-outline".to_string()])
            .build();
        action_bar.append(&copy_fp_btn);

        detail_vbox.append(&action_bar);
        get_card_body(&card_details).append(&detail_vbox);
        container.append(&card_details);

        // Interazioni di selezione
        let certs_c = certs_data.clone();
        let sel_c = selected_idx.clone();
        let grid_c = detail_grid.clone();
        let b1 = export_pem_btn.clone();
        let b2 = export_der_btn.clone();
        let b3 = copy_fp_btn.clone();

        cert_listbox.connect_row_activated(move |_, row| {
            let idx = row.index() as usize;
            *sel_c.borrow_mut() = Some(idx);
            let borrowed = certs_c.borrow();
            if let Some(cert) = borrowed.get(idx) {
                b1.set_sensitive(true);
                b2.set_sensitive(true);
                b3.set_sensitive(true);
                update_detail_view(&grid_c, cert);
            }
        });

        // Pulsante Esporta PEM
        let win_pem = parent_window.clone();
        let certs_pem = certs_data.clone();
        let sel_pem = selected_idx.clone();
        let log_pem = log_fn.clone();

        export_pem_btn.connect_clicked(move |_| {
            let idx_opt = *sel_pem.borrow();
            if let Some(idx) = idx_opt {
                let borrowed = certs_pem.borrow();
                if let Some(cert) = borrowed.get(idx) {
                    let default_name = format!("{}.crt", sanitize_filename(&cert.label));
                    let fc = gtk::FileChooserDialog::new(
                        Some(tr("Esporta Certificato X.509 (PEM)", "Export X.509 Certificate (PEM)")),
                        Some(&win_pem),
                        gtk::FileChooserAction::Save,
                        &[
                            (tr("Salva", "Save"), gtk::ResponseType::Accept),
                            (tr("Annulla", "Cancel"), gtk::ResponseType::Cancel),
                        ],
                    );
                    fc.set_current_name(&default_name);

                    let der_copy = cert.der.clone();
                    let win_c = win_pem.clone();
                    let log_c = log_pem.clone();
                    let label = cert.label.clone();

                    fc.connect_response(move |chooser, res| {
                        if res == gtk::ResponseType::Accept {
                            if let Some(path) = chooser.file().and_then(|f| f.path()) {
                                let path_str = path.to_string_lossy().to_string();
                                match export_certificate(&der_copy, &path_str, true) {
                                    Ok(_) => {
                                        log_c("success", &format!("Certificato '{}' esportato con successo in '{}'", label, path_str));
                                        show_message(&win_c, tr("Esportazione Riuscita", "Export Successful"), &format!("{}:\n{}", tr("Certificato salvato con successo in", "Certificate successfully saved to"), path_str), false);
                                    }
                                    Err(e) => {
                                        log_c("error", &format!("Esportazione fallita: {}", e));
                                        show_message(&win_c, tr("Errore", "Error"), &format!("{}:\n{}", tr("Impossibile esportare il certificato", "Failed to export certificate"), e), true);
                                    }
                                }
                            }
                        }
                        chooser.destroy();
                    });
                    fc.present();
                }
            }
        });

        // Pulsante Esporta DER
        let win_der = parent_window.clone();
        let certs_der = certs_data.clone();
        let sel_der = selected_idx.clone();
        let log_der = log_fn.clone();

        export_der_btn.connect_clicked(move |_| {
            let idx_opt = *sel_der.borrow();
            if let Some(idx) = idx_opt {
                let borrowed = certs_der.borrow();
                if let Some(cert) = borrowed.get(idx) {
                    let default_name = format!("{}.cer", sanitize_filename(&cert.label));
                    let fc = gtk::FileChooserDialog::new(
                        Some(tr("Esporta Certificato X.509 (DER)", "Export X.509 Certificate (DER)")),
                        Some(&win_der),
                        gtk::FileChooserAction::Save,
                        &[
                            (tr("Salva", "Save"), gtk::ResponseType::Accept),
                            (tr("Annulla", "Cancel"), gtk::ResponseType::Cancel),
                        ],
                    );
                    fc.set_current_name(&default_name);

                    let der_copy = cert.der.clone();
                    let win_c = win_der.clone();
                    let log_c = log_der.clone();
                    let label = cert.label.clone();

                    fc.connect_response(move |chooser, res| {
                        if res == gtk::ResponseType::Accept {
                            if let Some(path) = chooser.file().and_then(|f| f.path()) {
                                let path_str = path.to_string_lossy().to_string();
                                match export_certificate(&der_copy, &path_str, false) {
                                    Ok(_) => {
                                        log_c("success", &format!("Certificato '{}' esportato con successo in '{}'", label, path_str));
                                        show_message(&win_c, tr("Esportazione Riuscita", "Export Successful"), &format!("{}:\n{}", tr("Certificato salvato con successo in", "Certificate successfully saved to"), path_str), false);
                                    }
                                    Err(e) => {
                                        log_c("error", &format!("Esportazione fallita: {}", e));
                                        show_message(&win_c, tr("Errore", "Error"), &format!("{}:\n{}", tr("Impossibile esportare il certificato", "Failed to export certificate"), e), true);
                                    }
                                }
                            }
                        }
                        chooser.destroy();
                    });
                    fc.present();
                }
            }
        });

        // Pulsante Copia Impronta
        let certs_cp = certs_data.clone();
        let sel_cp = selected_idx.clone();
        let log_cp = log_fn.clone();

        copy_fp_btn.connect_clicked(move |_| {
            let idx_opt = *sel_cp.borrow();
            if let Some(idx) = idx_opt {
                let borrowed = certs_cp.borrow();
                if let Some(cert) = borrowed.get(idx) {
                    if let Some(display) = gtk::gdk::Display::default() {
                        let clipboard = display.clipboard();
                        let text = format!("SHA-1: {}\nSHA-256: {}", cert.sha1_fingerprint, cert.sha256_fingerprint);
                        clipboard.set_text(&text);
                        log_cp("info", tr("Impronte SHA-1 e SHA-256 copiate negli appunti.", "SHA-1 and SHA-256 fingerprints copied to clipboard."));
                    }
                }
            }
        });

        Self {
            container,
            lbl_title_list,
            lbl_title_details,
            cert_listbox,
            detail_grid,
            certs_data,
            selected_idx,
            export_pem_btn,
            export_der_btn,
            copy_fp_btn,
        }
    }

    pub fn refresh_language(&self) {
        self.lbl_title_list.set_label(tr("📜 Certificati sul Chip", "📜 Certificates on Chip"));
        self.lbl_title_details.set_label(tr("🔍 Dettagli Certificato X.509", "🔍 X.509 Certificate Details"));

        self.export_pem_btn.set_label(tr("💾 Esporta (PEM / .crt)", "💾 Export (PEM / .crt)"));
        self.export_der_btn.set_label(tr("💾 Esporta (DER / .cer)", "💾 Export (DER / .cer)"));
        self.copy_fp_btn.set_label(tr("📋 Copia Impronta", "📋 Copy Fingerprint"));

        let borrowed = self.certs_data.borrow();
        if let Some(idx) = *self.selected_idx.borrow() {
            if let Some(cert) = borrowed.get(idx) {
                update_detail_view(&self.detail_grid, cert);
            }
        } else {
            clear_detail_view(&self.detail_grid);
        }
    }

    pub fn update(&self, data: Option<&FullCardData>) {
        self.clear();

        if let Some(card_data) = data {
            *self.certs_data.borrow_mut() = card_data.certificates.clone();

            for (i, cert) in card_data.certificates.iter().enumerate() {
                let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                row_box.add_css_class("cert-item-row");

                let icon_name = if cert.label.contains("Firma") || cert.label.contains("Signature") {
                    "document-edit-symbolic"
                } else {
                    "dialog-password-symbolic"
                };
                let img = gtk::Image::builder()
                    .icon_name(icon_name)
                    .pixel_size(24)
                    .build();
                row_box.append(&img);

                let text_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
                let title = gtk::Label::builder()
                    .label(&cert.label)
                    .halign(gtk::Align::Start)
                    .css_classes(vec!["cert-item-title".to_string()])
                    .build();
                text_box.append(&title);

                let sub_text = if cert.is_valid {
                    tr("Stato: Valido", "Status: Valid")
                } else {
                    tr("Stato: Non valido / Scaduto", "Status: Invalid / Expired")
                };

                let sub = gtk::Label::builder()
                    .label(sub_text)
                    .halign(gtk::Align::Start)
                    .css_classes(vec!["cert-item-desc".to_string()])
                    .build();
                text_box.append(&sub);
                row_box.append(&text_box);

                self.cert_listbox.append(&row_box);

                // Seleziona il primo di default
                if i == 0 {
                    *self.selected_idx.borrow_mut() = Some(0);
                    self.export_pem_btn.set_sensitive(true);
                    self.export_der_btn.set_sensitive(true);
                    self.copy_fp_btn.set_sensitive(true);
                    update_detail_view(&self.detail_grid, cert);
                }
            }
        }
    }

    pub fn clear(&self) {
        while let Some(child) = self.cert_listbox.first_child() {
            self.cert_listbox.remove(&child);
        }
        clear_detail_view(&self.detail_grid);
        *self.certs_data.borrow_mut() = Vec::new();
        *self.selected_idx.borrow_mut() = None;
        self.export_pem_btn.set_sensitive(false);
        self.export_der_btn.set_sensitive(false);
        self.copy_fp_btn.set_sensitive(false);
    }
}

fn clear_detail_view(grid: &gtk::Grid) {
    clear_grid(grid);
    add_detail_row(grid, 0, tr("Stato", "Status"), tr("Nessun certificato selezionato.", "No certificate selected."), false);
}

fn update_detail_view(grid: &gtk::Grid, cert: &CertDetail) {
    clear_grid(grid);

    add_detail_row(grid, 0, tr("Profilo Certificato", "Certificate Profile"), &cert.label, false);
    add_detail_row(grid, 1, tr("Titolare (Subject)", "Subject"), &cert.subject, false);
    add_detail_row(grid, 2, tr("Autorità Emittente (Issuer)", "Issuer"), &cert.issuer, false);

    let status_str = if cert.is_valid {
        format!("{}: {} {}", tr("Attivo", "Active"), tr("scade tra", "expires in"), format!("{} {}", cert.days_remaining, tr("giorni", "days")))
    } else {
        tr("Scaduto o non ancora valido", "Expired or not yet valid").to_string()
    };
    add_detail_row(grid, 3, tr("Stato Validità", "Validity Status"), &status_str, false);
    add_detail_row(grid, 4, tr("Valido Dal", "Valid From"), &cert.valid_from, false);
    add_detail_row(grid, 5, tr("Valido Fino Al", "Valid To"), &cert.valid_to, false);
    add_detail_row(grid, 6, tr("Algoritmo & Chiave", "Algorithm & Key"), &format!("RSA ({} bit)", cert.key_size_bits), false);
    add_detail_row(grid, 7, tr("Finalità d'Uso", "Key Usage"), &cert.key_usage, false);
    add_detail_row(grid, 8, tr("Numero di Serie", "Serial Number"), &cert.serial_hex, true);
    add_detail_row(grid, 9, tr("Impronta SHA-1", "SHA-1 Fingerprint"), &cert.sha1_fingerprint, true);
    add_detail_row(grid, 10, tr("Impronta SHA-256", "SHA-256 Fingerprint"), &cert.sha256_fingerprint, true);
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}
