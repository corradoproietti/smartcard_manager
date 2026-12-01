use gtk4 as gtk;
use gtk::prelude::*;
use crate::i18n::tr;

pub fn prompt_pin(
    parent: &gtk::Window,
    title: &str,
    prompt: &str,
    on_submit: impl Fn(String) + 'static,
) {
    prompt_pin_step(parent, title, prompt, tr("Verifica", "Verify"), on_submit);
}

pub fn prompt_pin_step(
    parent: &gtk::Window,
    title: &str,
    prompt: &str,
    ok_label: &str,
    on_submit: impl Fn(String) + 'static,
) {
    let dialog = gtk::Dialog::builder()
        .title(title)
        .transient_for(parent)
        .modal(true)
        .default_width(400)
        .build();

    let content = dialog.content_area();
    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 12);
    vbox.set_margin_start(24);
    vbox.set_margin_end(24);
    vbox.set_margin_top(18);
    vbox.set_margin_bottom(18);

    let lbl = gtk::Label::builder()
        .label(prompt)
        .halign(gtk::Align::Start)
        .wrap(true)
        .xalign(0.0)
        .build();
    vbox.append(&lbl);

    let pin_entry = gtk::PasswordEntry::builder()
        .hexpand(true)
        .activates_default(true)
        .show_peek_icon(true)
        .build();
    vbox.append(&pin_entry);

    let err_lbl = gtk::Label::builder()
        .label("")
        .halign(gtk::Align::Start)
        .visible(false)
        .css_classes(vec!["pin-status-err".to_string()])
        .build();
    vbox.append(&err_lbl);

    content.append(&vbox);

    dialog.add_button(tr("Annulla", "Cancel"), gtk::ResponseType::Cancel);
    let ok_btn = dialog.add_button(ok_label, gtk::ResponseType::Ok);
    if let Some(b) = ok_btn.downcast_ref::<gtk::Button>() {
        b.add_css_class("btn-primary");
    }
    dialog.set_default_response(gtk::ResponseType::Ok);

    let dlg_activate = dialog.clone();
    pin_entry.connect_activate(move |_| {
        dlg_activate.response(gtk::ResponseType::Ok);
    });

    let pe_clone = pin_entry.clone();
    let err_clone = err_lbl.clone();
    dialog.connect_response(move |d, res| {
        if res == gtk::ResponseType::Ok {
            let val = pe_clone.text().trim().to_string();
            if val.is_empty() {
                err_clone.set_label(tr("Inserire il PIN per procedere.", "Please enter the PIN to proceed."));
                err_clone.set_visible(true);
                return;
            }
            d.destroy();
            on_submit(val);
        } else {
            d.destroy();
        }
    });

    dialog.present();
    pin_entry.grab_focus();
}

pub fn prompt_change_pin(
    parent: &gtk::Window,
    title: &str,
    is_puk_unblock: bool,
    on_submit: impl Fn(String, String) + 'static,
) {
    let dialog = gtk::Dialog::builder()
        .title(title)
        .transient_for(parent)
        .modal(true)
        .default_width(400)
        .build();

    let content = dialog.content_area();
    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 10);
    vbox.set_margin_start(24);
    vbox.set_margin_end(24);
    vbox.set_margin_top(18);
    vbox.set_margin_bottom(18);

    let first_label = if is_puk_unblock {
        tr("Codice PUK (8 cifre):", "PUK Code (8 digits):")
    } else {
        tr("Vecchio PIN attuale:", "Current PIN:")
    };
    vbox.append(&gtk::Label::builder().label(first_label).halign(gtk::Align::Start).build());
    let entry1 = gtk::PasswordEntry::builder().hexpand(true).show_peek_icon(true).build();
    vbox.append(&entry1);

    vbox.append(&gtk::Label::builder().label(tr("Nuovo PIN desiderato:", "New desired PIN:")).halign(gtk::Align::Start).build());
    let entry2 = gtk::PasswordEntry::builder().hexpand(true).show_peek_icon(true).build();
    vbox.append(&entry2);

    vbox.append(&gtk::Label::builder().label(tr("Conferma Nuovo PIN:", "Confirm New PIN:")).halign(gtk::Align::Start).build());
    let entry3 = gtk::PasswordEntry::builder().hexpand(true).show_peek_icon(true).build();
    vbox.append(&entry3);

    let err_lbl = gtk::Label::builder()
        .label("")
        .halign(gtk::Align::Center)
        .visible(false)
        .css_classes(vec!["pin-status-err".to_string()])
        .build();
    vbox.append(&err_lbl);

    content.append(&vbox);

    dialog.add_button(tr("Annulla", "Cancel"), gtk::ResponseType::Cancel);
    let submit_label = if is_puk_unblock {
        tr("Sblocca PIN", "Unblock PIN")
    } else {
        tr("Salva Nuovo PIN", "Save New PIN")
    };
    let ok_btn = dialog.add_button(submit_label, gtk::ResponseType::Ok);
    if let Some(b) = ok_btn.downcast_ref::<gtk::Button>() {
        b.add_css_class("btn-success");
    }

    let e1 = entry1.clone();
    let e2 = entry2.clone();
    let e3 = entry3.clone();
    let err_c = err_lbl.clone();

    dialog.connect_response(move |d, res| {
        if res == gtk::ResponseType::Ok {
            let p1 = e1.text().to_string();
            let p2 = e2.text().to_string();
            let p3 = e3.text().to_string();

            if p1.is_empty() || p2.is_empty() {
                err_c.set_label(tr("Compilare tutti i campi.", "Please fill in all fields."));
                err_c.set_visible(true);
                return;
            }

            if p2 != p3 {
                err_c.set_label(tr("I due nuovi PIN non coincidono!", "The two new PINs do not match!"));
                err_c.set_visible(true);
                return;
            }

            on_submit(p1, p2);
            d.destroy();
        } else {
            d.destroy();
        }
    });

    dialog.present();
    entry1.grab_focus();
}

pub fn show_message(parent: &gtk::Window, title: &str, message: &str, is_error: bool) {
    let dialog = gtk::Dialog::builder()
        .title(title)
        .transient_for(parent)
        .modal(true)
        .default_width(380)
        .build();

    let content = dialog.content_area();
    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 12);
    vbox.set_margin_start(24);
    vbox.set_margin_end(24);
    vbox.set_margin_top(20);
    vbox.set_margin_bottom(20);

    let icon_name = if is_error { "dialog-error-symbolic" } else { "dialog-information-symbolic" };
    let img = gtk::Image::builder().icon_name(icon_name).pixel_size(48).halign(gtk::Align::Center).build();
    vbox.append(&img);

    let lbl = gtk::Label::builder()
        .label(message)
        .wrap(true)
        .justify(gtk::Justification::Center)
        .build();
    vbox.append(&lbl);

    content.append(&vbox);
    dialog.add_button(tr("Chiudi", "Close"), gtk::ResponseType::Close);
    dialog.connect_response(|d, _| d.destroy());
    dialog.present();
}
