use gtk::gdk;
use gtk4 as gtk;
use termust_core::keymap::Key as CoreKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViewerKey {
    Close,
    Search,
    Pass,
}

/// La columna del visor no es modal: solo consume Escape y Ctrl+F en Archivo.
/// El resto de las teclas sigue hasta los atajos de la aplicación (F9 incluido).
pub(crate) fn viewer_key(
    is_open: bool,
    showing_file_page: bool,
    key: gdk::Key,
    ctrl: bool,
) -> ViewerKey {
    if !is_open {
        return ViewerKey::Pass;
    }
    if key == gdk::Key::Escape {
        return ViewerKey::Close;
    }
    let search = ctrl
        && key
            .to_unicode()
            .map(|ch| ch.eq_ignore_ascii_case(&'f'))
            .unwrap_or(false);
    if search && showing_file_page {
        return ViewerKey::Search;
    }
    ViewerKey::Pass
}

pub(crate) fn map_key(key: gdk::Key) -> Option<CoreKey> {
    let mapped = match key {
        gdk::Key::Return | gdk::Key::KP_Enter => CoreKey::Enter,
        gdk::Key::Tab | gdk::Key::KP_Tab | gdk::Key::ISO_Left_Tab => CoreKey::Tab,
        gdk::Key::Escape => CoreKey::Escape,
        gdk::Key::Up => CoreKey::Up,
        gdk::Key::Down => CoreKey::Down,
        gdk::Key::Left => CoreKey::Left,
        gdk::Key::Right => CoreKey::Right,
        gdk::Key::Page_Up => CoreKey::PageUp,
        gdk::Key::Page_Down => CoreKey::PageDown,
        gdk::Key::Home => CoreKey::Home,
        gdk::Key::End => CoreKey::End,
        gdk::Key::F1 => CoreKey::F(1),
        gdk::Key::F2 => CoreKey::F(2),
        gdk::Key::F3 => CoreKey::F(3),
        gdk::Key::F4 => CoreKey::F(4),
        gdk::Key::F5 => CoreKey::F(5),
        gdk::Key::F6 => CoreKey::F(6),
        gdk::Key::F7 => CoreKey::F(7),
        gdk::Key::F8 => CoreKey::F(8),
        gdk::Key::F9 => CoreKey::F(9),
        gdk::Key::F10 => CoreKey::F(10),
        gdk::Key::F11 => CoreKey::F(11),
        gdk::Key::F12 => CoreKey::F(12),
        _ => CoreKey::Char(key.to_unicode()?),
    };
    Some(mapped)
}

#[cfg(test)]
mod key_gating {
    use super::*;

    #[test]
    fn open_viewer_does_not_swallow_app_shortcuts() {
        assert_eq!(viewer_key(true, true, gdk::Key::F9, false), ViewerKey::Pass);
        assert_eq!(
            viewer_key(true, true, gdk::Key::Escape, false),
            ViewerKey::Close
        );
        assert_eq!(viewer_key(true, true, gdk::Key::f, true), ViewerKey::Search);
        assert_eq!(viewer_key(true, false, gdk::Key::f, true), ViewerKey::Pass);
        assert_eq!(
            viewer_key(false, true, gdk::Key::Escape, false),
            ViewerKey::Pass
        );
    }
}
