use gtk::prelude::*;
use gtk4 as gtk;

pub(crate) fn restore_preference() -> bool {
    setting_bool("restore-session", true)
}

pub(crate) fn gsettings_with_key(key: &str) -> Option<gtk::gio::Settings> {
    let source = gtk::gio::SettingsSchemaSource::default()?;
    let schema = source.lookup(termust_core::APP_ID, true)?;
    schema
        .has_key(key)
        .then(|| gtk::gio::Settings::new(termust_core::APP_ID))
}

pub(crate) fn setting_bool(key: &str, default: bool) -> bool {
    gsettings_with_key(key)
        .map(|settings| settings.boolean(key))
        .unwrap_or(default)
}
