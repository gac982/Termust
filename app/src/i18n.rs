//! Resolución del idioma de la app y re-export de las traducciones.

use gtk4 as gtk;

pub use termust_i18n::{tr, tr_args};

/// Inicializa gettext. Precedencia: `TERMUST_LANG` > GSettings `language` >
/// locale del sistema.
pub fn init() {
    let locale = std::env::var("TERMUST_LANG")
        .ok()
        .and_then(|value| locale_for_setting(&value).map(str::to_string))
        .or_else(|| {
            stored_language().and_then(|value| locale_for_setting(&value).map(str::to_string))
        });
    termust_i18n::init(locale.as_deref());
}

/// Lee la clave `language` del keyfile de GSettings directamente: `init()`
/// corre antes de que GLib arranque hilos, y `gio::Settings` podría hacerlo.
fn stored_language() -> Option<String> {
    let path = gtk::glib::user_config_dir().join("glib-2.0/settings/keyfile");
    let keyfile = gtk::glib::KeyFile::new();
    keyfile
        .load_from_file(&path, gtk::glib::KeyFileFlags::NONE)
        .ok()?;
    // GSettings usa el path del esquema como grupo (sin la barra inicial).
    keyfile
        .string("/io/github/termust/Termust", "language")
        .ok()
        .map(|value| value.to_string())
}

pub(crate) fn locale_for_setting(value: &str) -> Option<&'static str> {
    match value {
        "en" => Some("en"),
        "es" => Some("es"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::locale_for_setting;

    #[test]
    fn maps_language_setting() {
        assert_eq!(locale_for_setting("en"), Some("en"));
        assert_eq!(locale_for_setting("es"), Some("es"));
        assert_eq!(locale_for_setting("system"), None);
        assert_eq!(locale_for_setting("fr"), None);
    }
}
