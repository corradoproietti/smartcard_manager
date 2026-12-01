mod card_engine;
mod i18n;
mod ui;

use gtk4 as gtk;
use gtk::prelude::*;
use ui::window::MainWindow;

const CSS_DATA: &str = include_str!("style.css");

fn main() {
    i18n::init_i18n();

    // Variabile per evitare loop o interferenze con PAM
    unsafe {
        std::env::set_var("SMARTCARD_MANAGER_GUI", "1");
    }

    let application = gtk::Application::builder()
        .application_id("org.smartcard.smartcard_manager")
        .build();

    application.connect_startup(|_| {
        if let Some(display) = gtk::gdk::Display::default() {
            let provider = gtk::CssProvider::new();
            provider.load_from_data(CSS_DATA);
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        gtk::Window::set_default_icon_name("smartcard-icon");
    });

    application.connect_activate(|app| {
        MainWindow::build(app);
    });

    application.run();
}
