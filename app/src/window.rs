use gtk::gdk;
use gtk4 as gtk;
use libadwaita::prelude::*;
use libadwaita::{ApplicationWindow, ToolbarView};

use crate::i18n;

const APP_CSS: &str = include_str!("../../data/termust.css");

pub(crate) fn install_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(APP_CSS);
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

pub(crate) fn show_error(toolbar: &ToolbarView, message: &str) {
    let page = libadwaita::StatusPage::builder()
        .icon_name("dialog-error-symbolic")
        .title(i18n::tr("Could not start the terminal"))
        .description(message)
        .build();
    toolbar.set_content(Some(&page));
}

pub(crate) fn show_about(window: &ApplicationWindow) {
    let dialog = libadwaita::AboutDialog::new();
    dialog.set_application_name("Termust");
    dialog.set_application_icon(termust_core::APP_ID);
    dialog.set_version(env!("CARGO_PKG_VERSION"));
    dialog.set_developer_name("Termust");
    dialog.set_developers(&["Termust"]);
    dialog.set_license_type(gtk::License::Gpl30);
    dialog.set_website("https://github.com/gac982/Termust");
    dialog.add_link(&i18n::tr("Website"), "https://github.com/gac982/Termust");
    dialog.add_link(
        &i18n::tr("Report an issue"),
        "https://github.com/gac982/Termust/issues",
    );
    dialog.present(Some(window));
}
