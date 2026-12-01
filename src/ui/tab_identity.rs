use gtk4 as gtk;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::card_engine::FullCardData;
use crate::i18n::tr;
use crate::ui::{add_grid_row as add_row, clear_grid, create_card_with_title, get_card_body};

#[derive(Clone)]
pub struct IdentityTab {
    pub container: gtk::Box,
    lbl_title_personal: gtk::Label,
    lbl_title_military: gtk::Label,
    grid_personal: gtk::Grid,
    grid_military: gtk::Grid,
    cached_data: Rc<RefCell<Option<FullCardData>>>,
}

impl IdentityTab {
    pub fn new() -> Self {
        let container = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        container.set_hexpand(true);
        container.set_vexpand(true);
        container.set_margin_start(12);
        container.set_margin_end(12);
        container.set_margin_top(12);
        container.set_margin_bottom(12);

        // 1. Colonna Sinistra: Anagrafica Personale
        let (card_p, lbl_title_personal) = create_card_with_title(tr("👤 Dati Anagrafici Titolare", "👤 Card Holder Personal Data"));
        card_p.set_hexpand(true);
        let grid_personal = gtk::Grid::builder()
            .row_spacing(8)
            .column_spacing(18)
            .build();
        grid_personal.add_css_class("info-grid");
        let scroll_p = gtk::ScrolledWindow::builder()
            .child(&grid_personal)
            .vexpand(true)
            .build();
        get_card_body(&card_p).append(&scroll_p);
        container.append(&card_p);

        // 2. Colonna Destra: Dati Militari e di Servizio
        let (card_m, lbl_title_military) = create_card_with_title(tr("🎖️ Dati Militari & Servizio", "🎖️ Military & Service Data"));
        card_m.set_hexpand(true);
        let grid_military = gtk::Grid::builder()
            .row_spacing(8)
            .column_spacing(18)
            .build();
        grid_military.add_css_class("info-grid");
        let scroll_m = gtk::ScrolledWindow::builder()
            .child(&grid_military)
            .vexpand(true)
            .build();
        get_card_body(&card_m).append(&scroll_m);
        container.append(&card_m);

        let cached_data = Rc::new(RefCell::new(None));

        let tab = Self {
            container,
            lbl_title_personal,
            lbl_title_military,
            grid_personal,
            grid_military,
            cached_data,
        };
        tab.clear();
        tab
    }

    pub fn refresh_language(&self) {
        self.lbl_title_personal.set_label(tr("👤 Dati Anagrafici Titolare", "👤 Card Holder Personal Data"));
        self.lbl_title_military.set_label(tr("🎖️ Dati Militari & Servizio", "🎖️ Military & Service Data"));

        let borrowed = self.cached_data.borrow();
        self.render(borrowed.as_ref());
    }

    pub fn update(&self, data: Option<&FullCardData>) {
        *self.cached_data.borrow_mut() = data.cloned();
        self.render(data);
    }

    fn render(&self, data: Option<&FullCardData>) {
        clear_grid(&self.grid_personal);
        clear_grid(&self.grid_military);

        if let Some(card_data) = data {
            // Aggiorna Dati Personali
            if let Some(p) = &card_data.personal_data {
                let full_name = format!("{} {}", p.cognome, p.nome).trim().to_string();
                add_row(&self.grid_personal, 0, tr("Cognome e Nome", "Full Name"), &full_name, false);
                add_row(&self.grid_personal, 1, tr("Codice Fiscale", "Tax Code"), &p.codice_fiscale, true);
                add_row(&self.grid_personal, 2, tr("Data di Nascita", "Date of Birth"), &p.data_nascita, false);
                add_row(&self.grid_personal, 3, tr("Sesso / Statura", "Gender / Height"), &format!("{} / {} cm", p.sesso, p.statura), false);
                add_row(&self.grid_personal, 4, tr("Luogo di Nascita", "Place of Birth"), &p.comune_nascita, false);
                add_row(&self.grid_personal, 5, tr("Cittadinanza", "Citizenship"), &p.cittadinanza, false);
                add_row(&self.grid_personal, 6, tr("Comune Residenza", "City of Residence"), &p.comune_residenza, false);
                add_row(&self.grid_personal, 7, tr("Indirizzo", "Address"), &p.indirizzo_residenza, false);
                add_row(&self.grid_personal, 8, tr("Data Rilascio", "Issue Date"), &p.data_emissione, false);
                add_row(&self.grid_personal, 9, tr("Data Scadenza", "Expiry Date"), &p.data_scadenza, false);
                add_row(&self.grid_personal, 10, tr("Codice Emettitore", "Issuer Code"), &p.emettitore, true);
            } else {
                add_row(&self.grid_personal, 0, tr("Dati Personali", "Personal Data"), tr("Nessun dato anagrafico trovato", "No personal data found"), false);
            }

            // Aggiorna Dati Militari & Servizio
            let mut row = 0;
            if let Some(v) = &card_data.var_data {
                if !v.grado.is_empty() {
                    add_row(&self.grid_military, row, tr("Grado Militare", "Military Rank"), &v.grado, false);
                    row += 1;
                }
                if !v.incarico_attuale.is_empty() {
                    add_row(&self.grid_military, row, tr("Incarico Attuale", "Current Duty"), &v.incarico_attuale, false);
                    row += 1;
                }
                if !v.ente_reparto.is_empty() {
                    add_row(&self.grid_military, row, tr("Ente / Reparto", "Unit / Department"), &v.ente_reparto, false);
                    row += 1;
                }
                if !v.ruolo_ufficiali.is_empty() {
                    add_row(&self.grid_military, row, tr("Ruolo", "Role"), &v.ruolo_ufficiali, false);
                    row += 1;
                }
                if !v.anzianita_grado.is_empty() {
                    add_row(&self.grid_military, row, tr("Anzianità di Grado", "Rank Seniority"), &v.anzianita_grado, false);
                    row += 1;
                }
                if !v.anzianita_assoluta.is_empty() {
                    add_row(&self.grid_military, row, tr("Anzianità Assoluta", "Absolute Seniority"), &v.anzianita_assoluta, false);
                    row += 1;
                }
            }

            if let Some(e) = &card_data.extra_data {
                if !e.matricola.is_empty() {
                    add_row(&self.grid_military, row, tr("Matricola", "Service ID / Serial"), &e.matricola, true);
                    row += 1;
                }
                if !e.categoria_ginevra.is_empty() {
                    add_row(&self.grid_military, row, tr("Cat. Ginevra", "Geneva Cat."), &e.categoria_ginevra, false);
                    row += 1;
                }
                if !e.ente_rilascio.is_empty() {
                    add_row(&self.grid_military, row, tr("Ente Rilascio", "Issuing Authority"), &e.ente_rilascio, false);
                    row += 1;
                }
                if !e.titolarita_pensione.is_empty() {
                    add_row(&self.grid_military, row, tr("Titolarità Pensione", "Pension Status"), &e.titolarita_pensione, false);
                    row += 1;
                }
            }

            if row == 0 {
                add_row(&self.grid_military, 0, tr("Dati Servizio", "Service Data"), tr("File EF non presenti su questo profilo", "EF files not present on this profile"), false);
            }
        } else {
            add_row(&self.grid_personal, 0, tr("Stato", "Status"), tr("Nessuna smart card inserita", "No smart card inserted"), false);
            add_row(&self.grid_military, 0, tr("Stato", "Status"), tr("Nessuna smart card inserita", "No smart card inserted"), false);
        }
    }

    pub fn clear(&self) {
        *self.cached_data.borrow_mut() = None;
        self.render(None);
    }
}
