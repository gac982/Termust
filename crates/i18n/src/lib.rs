//! Traducciones compartidas de la UI.
//!
//! El inglés es el idioma fuente: los `msgid` son inglés y `data/i18n/es.po`
//! contiene la traducción al español. Cualquier locale sin catálogo cae al
//! `msgid`, es decir, a inglés.

use gettextrs::{bindtextdomain, gettext, setlocale, textdomain, LocaleCategory};
use std::path::PathBuf;

/// Inicializa gettext. `locale` fuerza el idioma (`en`, `es`); `None` usa el
/// locale del sistema.
pub fn init(locale: Option<&str>) {
    if let Some(locale) = locale {
        std::env::set_var("LANGUAGE", locale);
    }

    // SAFETY: se llama una sola vez al arrancar, antes de crear la UI.
    let _ = unsafe { setlocale(LocaleCategory::LcAll, "") };

    let dir = std::env::var_os("TERMUST_LOCALE_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            #[cfg(debug_assertions)]
            {
                let local = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/locale");
                if local.is_dir() {
                    return Some(local);
                }
            }
            None
        })
        .unwrap_or_else(|| PathBuf::from("/app/share/locale"));

    let _ = bindtextdomain("termust", dir);
    let _ = textdomain("termust");
}

pub fn tr(message: &str) -> String {
    gettext(message)
}

/// Traduce un mensaje con placeholders `{clave}` y los reemplaza.
pub fn tr_args(message: &str, args: &[(&str, &str)]) -> String {
    replace_args(&gettext(message), args)
}

/// Reemplazo de `{clave}` en una sola pasada: un valor que contenga
/// "{otra}" no se re-sustituye. Separado de gettext para poder testearlo.
pub fn replace_args(translated: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(translated.len());
    let mut rest = translated;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('}') {
            let key = &after[..end];
            if let Some((_, value)) = args.iter().find(|(name, _)| *name == key) {
                out.push_str(value);
                rest = &after[end + 1..];
                continue;
            }
        }
        out.push('{');
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_args_does_one_pass() {
        // Sin literales "traducibles": el validador de i18n los vería como msgid.
        let message = ["hola ", "{", "name", "}"].concat();
        let nested = ["{", "otra", "}"].concat();
        assert_eq!(
            replace_args(&message, &[("name", &nested)]),
            ["hola ", &nested].concat()
        );
        let two = ["x ", "{", "a", "} y ", "{", "b", "}"].concat();
        assert_eq!(replace_args(&two, &[("a", "1"), ("b", "2")]), "x 1 y 2");
        assert_eq!(replace_args("plain", &[]), "plain");
        let missing = ["falta ", "{", "x", "}"].concat();
        assert_eq!(replace_args(&missing, &[]), missing);
    }
}
