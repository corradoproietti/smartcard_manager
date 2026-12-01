use gtk4 as gtk;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::card_engine::FullCardData;
use crate::i18n::tr;
use crate::ui::{add_grid_row as add_row, clear_grid, create_card_with_title, get_card_body};

#[derive(Clone)]
pub struct HardwareTab {
    pub container: gtk::Box,
    lbl_title_card: gtk::Label,
    grid: gtk::Grid,
    cached_data: Rc<RefCell<Option<FullCardData>>>,
}

impl HardwareTab {
    pub fn new() -> Self {
        let container = gtk::Box::new(gtk::Orientation::Vertical, 12);
        container.set_hexpand(true);
        container.set_vexpand(true);
        container.set_margin_start(16);
        container.set_margin_end(16);
        container.set_margin_top(16);
        container.set_margin_bottom(16);

        let (card, lbl_title_card) = create_card_with_title(tr("💳 Dettagli Hardware Lettore & Smart Card", "💳 Reader & Smart Card Hardware Details"));
        let grid = gtk::Grid::builder()
            .row_spacing(10)
            .column_spacing(20)
            .build();
        grid.add_css_class("info-grid");

        let scroll = gtk::ScrolledWindow::builder()
            .child(&grid)
            .vexpand(true)
            .build();
        get_card_body(&card).append(&scroll);
        container.append(&card);

        let cached_data = Rc::new(RefCell::new(None));

        let tab = Self {
            container,
            lbl_title_card,
            grid,
            cached_data,
        };
        tab.clear();
        tab
    }

    pub fn refresh_language(&self) {
        self.lbl_title_card.set_label(tr("💳 Dettagli Hardware Lettore & Smart Card", "💳 Reader & Smart Card Hardware Details"));
        let borrowed = self.cached_data.borrow();
        self.render(borrowed.as_ref());
    }

    pub fn update(&self, data: Option<&FullCardData>) {
        *self.cached_data.borrow_mut() = data.cloned();
        self.render(data);
    }

    fn render(&self, data: Option<&FullCardData>) {
        clear_grid(&self.grid);

        if let Some(card_data) = data {
            add_row(&self.grid, 0, tr("Lettore PC/SC Attivo", "Active PC/SC Reader"), &card_data.reader, false);
            add_row(&self.grid, 1, tr("Modello Smart Card", "Smart Card Model"), card_data.model.description(), false);
            add_row(&self.grid, 2, tr("Numero Seriale Hardware (ID)", "Hardware Serial Number (ID)"), &card_data.serial, true);
            add_row(&self.grid, 3, tr("ATR (Answer To Reset)", "ATR (Answer To Reset)"), &card_data.atr_hex, true);
            add_row(&self.grid, 4, tr("Modulo PKCS#11 Associato", "Associated PKCS#11 Module"), "/usr/local/lib/pkcs11/libate_pkcs11.so", true);
            add_row(&self.grid, 5, tr("Protocollo di Comunicazione", "Communication Protocol"), "ISO 7816-3 (T=0 / T=1)", false);
            add_row(&self.grid, 6, tr("Stato Alimentazione Chip", "Chip Power State"), tr("Alimentato e Attivo (SmartCard OK)", "Powered and Active (SmartCard OK)"), false);
        } else {
            add_row(&self.grid, 0, tr("Stato Lettore", "Reader Status"), tr("In attesa di connessione...", "Waiting for connection..."), false);
            add_row(&self.grid, 1, tr("Smart Card", "Smart Card"), tr("Nessuna carta inserita.", "No card inserted."), false);
            add_row(&self.grid, 2, tr("Modulo PKCS#11", "PKCS#11 Module"), "/usr/local/lib/pkcs11/libate_pkcs11.so", true);
        }
    }

    pub fn clear(&self) {
        *self.cached_data.borrow_mut() = None;
        self.render(None);
    }
}
