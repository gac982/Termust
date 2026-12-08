//! Teclado, ratón y métricas de la grilla del terminal.

use cairo::Context;
use gtk::gdk;
use gtk4 as gtk;
use std::cell::RefCell;
use std::rc::Rc;
use termust_core::mouse::{encode_mouse, MouseButton, MouseEventKind, MouseMods};
use termust_core::pty::PtySession;
use termust_core::terminal::Modes;
use termust_text_render::{CellMetrics, FontSpec, TextRenderer};

pub(super) fn mouse_mods(state: gdk::ModifierType) -> MouseMods {
    MouseMods {
        shift: state.contains(gdk::ModifierType::SHIFT_MASK),
        alt: state.contains(gdk::ModifierType::ALT_MASK),
        ctrl: state.contains(gdk::ModifierType::CONTROL_MASK),
    }
}

pub(super) fn gdk_mouse_button(button: u32) -> Option<MouseButton> {
    match button {
        1 => Some(MouseButton::Left),
        2 => Some(MouseButton::Middle),
        3 => Some(MouseButton::Right),
        _ => None,
    }
}

pub(super) fn write_mouse(
    session: &Rc<RefCell<Box<dyn PtySession>>>,
    kind: MouseEventKind,
    button: MouseButton,
    row: usize,
    col: usize,
    state: gdk::ModifierType,
    modes: Modes,
) {
    let bytes = encode_mouse(
        kind,
        button,
        col + 1,
        row + 1,
        mouse_mods(state),
        modes.sgr_mouse,
        modes.utf8_mouse,
    );
    let _ = session.borrow_mut().write(&bytes);
}

pub(super) fn clamp_cell(cell: (usize, usize), rows: usize, cols: usize) -> (usize, usize) {
    (
        cell.0.min(rows.saturating_sub(1)),
        cell.1.min(cols.saturating_sub(1)),
    )
}

pub(super) fn compute_metrics(renderer: &dyn TextRenderer, font: &FontSpec) -> CellMetrics {
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 8, 16).expect("cairo surface");
    let ctx = Context::new(&surface).expect("cairo context");
    renderer.metrics(&ctx, font)
}

pub(super) fn cell_at(x: f64, y: f64, m: CellMetrics) -> (usize, usize) {
    let col = (x.max(0.0) / m.width).floor() as usize;
    let row = (y.max(0.0) / m.height).floor() as usize;
    (row, col)
}

/// ¿La TUI en ejecución es OpenCode o Pi Agent?
pub(super) fn is_ai_cli(command: &str) -> bool {
    let first = command.split_whitespace().next().unwrap_or("");
    let name = first.rsplit('/').next().unwrap_or(first);
    name.eq_ignore_ascii_case("opencode") || name.eq_ignore_ascii_case("pi")
}

/// Traduce una tecla de GDK a bytes del terminal.
pub fn encode_key(key: gdk::Key, mods: gdk::ModifierType, modes: Modes) -> Option<Vec<u8>> {
    let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
    let alt = mods.contains(gdk::ModifierType::ALT_MASK);
    let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
    // Parámetro xterm: 1 + shift(1) + alt(2) + ctrl(4).
    let param = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);

    if let Some(seq) = special_with_modifiers(key, param, modes) {
        return Some(seq);
    }

    if ctrl {
        if let Some(ch) = key.to_unicode() {
            let l = ch.to_ascii_lowercase();
            let mut out = Vec::new();
            if alt {
                out.push(0x1b);
            }
            if l.is_ascii_lowercase() {
                out.push(l as u8 - b'a' + 1);
                return Some(out);
            }
            match l {
                '[' => out.push(0x1b),
                '\\' => out.push(0x1c),
                ']' => out.push(0x1d),
                '^' => out.push(0x1e),
                '_' => out.push(0x1f),
                ' ' | '@' => out.push(0),
                _ => return None,
            }
            return Some(out);
        }
    }

    let mut out = Vec::new();
    if alt {
        out.push(0x1b);
    }
    let seq = match key {
        gdk::Key::Return => Some(b"\r".to_vec()),
        gdk::Key::BackSpace => Some(vec![0x7f]),
        gdk::Key::Tab | gdk::Key::KP_Tab => Some(b"\t".to_vec()),
        // Shift+Tab llega como ISO_Left_Tab; xterm manda backtab (CSI Z).
        gdk::Key::ISO_Left_Tab => Some(b"\x1b[Z".to_vec()),
        gdk::Key::KP_Enter => Some(b"\r".to_vec()),
        gdk::Key::Escape => Some(vec![0x1b]),
        _ => None,
    };
    if let Some(seq) = seq {
        out.extend_from_slice(&seq);
        return Some(out);
    }

    if !ctrl {
        if let Some(ch) = key.to_unicode() {
            let mut buf = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            return Some(out);
        }
    }
    None
}

/// Flechas, Home/End, Delete/Page y F1–F12 con modificadores xterm.
fn special_with_modifiers(key: gdk::Key, param: u8, modes: Modes) -> Option<Vec<u8>> {
    let arrow_key = match key {
        gdk::Key::Up => Some((b'A', modes.app_cursor)),
        gdk::Key::Down => Some((b'B', modes.app_cursor)),
        gdk::Key::Right => Some((b'C', modes.app_cursor)),
        gdk::Key::Left => Some((b'D', modes.app_cursor)),
        gdk::Key::Home => Some((b'H', modes.app_cursor)),
        gdk::Key::End => Some((b'F', modes.app_cursor)),
        _ => None,
    };
    if let Some((final_byte, app)) = arrow_key {
        if param == 1 {
            return Some(arrow(final_byte, app));
        }
        return Some(format!("\x1b[1;{param}{}", final_byte as char).into_bytes());
    }
    let tilde = match key {
        gdk::Key::Delete => Some(3u16),
        gdk::Key::Page_Up => Some(5),
        gdk::Key::Page_Down => Some(6),
        gdk::Key::F5 => Some(15),
        gdk::Key::F6 => Some(17),
        gdk::Key::F7 => Some(18),
        gdk::Key::F8 => Some(19),
        gdk::Key::F9 => Some(20),
        gdk::Key::F10 => Some(21),
        gdk::Key::F11 => Some(23),
        gdk::Key::F12 => Some(24),
        _ => None,
    };
    if let Some(code) = tilde {
        return Some(
            if param == 1 {
                format!("\x1b[{code}~")
            } else {
                format!("\x1b[{code};{param}~")
            }
            .into_bytes(),
        );
    }
    let f = match key {
        gdk::Key::F1 => Some(b'P'),
        gdk::Key::F2 => Some(b'Q'),
        gdk::Key::F3 => Some(b'R'),
        gdk::Key::F4 => Some(b'S'),
        _ => None,
    };
    if let Some(final_byte) = f {
        return Some(if param == 1 {
            vec![0x1b, b'O', final_byte]
        } else {
            format!("\x1b[1;{param}{}", final_byte as char).into_bytes()
        });
    }
    None
}

/// Salto de línea sin ejecutar: solo es seguro con bracketed paste, donde el
/// shell lo inserta en el buffer en vez de aceptar la línea.
pub fn newline_bytes(bracketed: bool) -> Option<&'static [u8]> {
    if bracketed {
        Some(b"\x1b[200~\n\x1b[201~")
    } else {
        None
    }
}

fn arrow(final_byte: u8, app_cursor: bool) -> Vec<u8> {
    if app_cursor {
        vec![0x1b, b'O', final_byte]
    } else {
        vec![0x1b, b'[', final_byte]
    }
}
