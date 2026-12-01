pub mod dialogs;
pub mod tab_certificates;
pub mod tab_hardware;
pub mod tab_identity;
pub mod tab_pin;
pub mod tab_system;
pub mod window;

use gtk4 as gtk;
use gtk::prelude::*;

pub fn create_card_with_title(title: &str) -> (gtk::Box, gtk::Label) {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("card");

    let header = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    header.add_css_class("card-header");
    let lbl = gtk::Label::builder()
        .label(title)
        .halign(gtk::Align::Start)
        .css_classes(vec!["card-title".to_string()])
        .build();
    header.append(&lbl);
    card.append(&header);

    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.add_css_class("card-body");
    card.append(&body);

    (card, lbl)
}

pub fn get_card_body(card: &gtk::Box) -> gtk::Box {
    card.last_child().unwrap().downcast::<gtk::Box>().unwrap()
}

pub fn clear_grid(grid: &gtk::Grid) {
    while let Some(child) = grid.first_child() {
        grid.remove(&child);
    }
}

pub fn add_grid_row(grid: &gtk::Grid, row: i32, key: &str, val: &str, is_mono: bool) {
    let lbl_key = gtk::Label::builder()
        .label(key)
        .halign(gtk::Align::Start)
        .css_classes(vec!["info-label".to_string()])
        .build();

    let mut classes = vec!["info-value".to_string()];
    if is_mono {
        classes.push("mono-value".to_string());
    }

    let lbl_val = gtk::Label::builder()
        .label(if val.trim().is_empty() { "—" } else { val })
        .halign(gtk::Align::Start)
        .hexpand(true)
        .wrap(true)
        .selectable(true)
        .xalign(0.0)
        .css_classes(classes)
        .build();

    grid.attach(&lbl_key, 0, row, 1, 1);
    grid.attach(&lbl_val, 1, row, 1, 1);
}

pub fn add_badge_row(grid: &gtk::Grid, row: i32, key: &str, val: &str, badge_class: &str) {
    let lbl_key = gtk::Label::builder()
        .label(key)
        .halign(gtk::Align::Start)
        .css_classes(vec!["info-label".to_string()])
        .build();

    let badge = gtk::Label::builder()
        .label(val)
        .halign(gtk::Align::Start)
        .css_classes(vec!["badge".to_string(), badge_class.to_string()])
        .build();

    grid.attach(&lbl_key, 0, row, 1, 1);
    grid.attach(&badge, 1, row, 1, 1);
}
