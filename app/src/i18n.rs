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
    stored_language_from(&gtk::glib::user_config_dir().join("glib-2.0/settings/keyfile"))
        .or_else(dconf_language)
}

/// En Linux nativo GSettings usa dconf, no el keyfile de Flatpak. Se lee con
/// el cliente `dconf` antes de que GLib arranque hilos; si no está, se ignora.
fn dconf_language() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let output = std::process::Command::new("dconf")
            .args(["read", "/io/github/termust/Termust/language"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let value = String::from_utf8(output.stdout).ok()?;
        let value = value.trim().trim_matches(['\'', '"']);
        (!value.is_empty()).then(|| value.to_string())
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

fn stored_language_from(path: &std::path::Path) -> Option<String> {
    let keyfile = gtk::glib::KeyFile::new();
    keyfile
        .load_from_file(path, gtk::glib::KeyFileFlags::NONE)
        .ok()?;
    // GSettings usa el path del esquema como grupo, sin la barra inicial.
    keyfile
        .string("io/github/termust/Termust", "language")
        .ok()
        .map(|value| value.trim_matches(['\'', '"']).to_string())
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
    use super::{locale_for_setting, stored_language_from};

    #[test]
    fn reads_language_from_the_gsettings_keyfile_group() {
        let path = std::env::temp_dir().join(format!(
            "termust-i18n-{}-{}.keyfile",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, "[io/github/termust/Termust]\nlanguage='en'\n").unwrap();
        assert_eq!(stored_language_from(&path).as_deref(), Some("en"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn maps_language_setting() {
        assert_eq!(locale_for_setting("en"), Some("en"));
        assert_eq!(locale_for_setting("es"), Some("es"));
        assert_eq!(locale_for_setting("system"), None);
        assert_eq!(locale_for_setting("fr"), None);
    }
}
