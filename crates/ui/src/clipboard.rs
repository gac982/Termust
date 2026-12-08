//! Copiar, pegar y portapapeles del terminal.

use gtk::gdk;
use gtk::gio;
use gtk4 as gtk;
use std::cell::RefCell;
use std::rc::Rc;
use termust_core::pty::PtySession;
use termust_core::terminal::Snapshot;
use termust_text_render::Selection;

pub(super) fn copy_selection(snapshot: &Snapshot, selection: Option<Selection>) -> Option<String> {
    let sel = selection?;
    let s = sel.normalized();
    if snapshot.size.rows == 0 || snapshot.size.cols == 0 {
        return None;
    }
    let mut out = String::new();
    let last_row = s.end.0.min(snapshot.size.rows - 1);
    for row in s.start.0.min(last_row)..=last_row {
        let start_col = if row == s.start.0 { s.start.1 } else { 0 };
        let end_col = if row == s.end.0 {
            s.end.1.min(snapshot.size.cols - 1)
        } else {
            snapshot.size.cols - 1
        };
        let mut line = String::new();
        for col in start_col..=end_col {
            if let Some(cell) = snapshot.cell(row, col) {
                if !cell.attrs.wide_spacer {
                    line.push(cell.ch);
                }
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    let trimmed = out.trim_end().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub(super) fn paste_from(
    clipboard: gdk::Clipboard,
    session: Rc<RefCell<Box<dyn PtySession>>>,
    bracketed: bool,
    allow_image: bool,
) {
    let clipboard_image = clipboard.clone();
    clipboard.read_text_async(None::<&gio::Cancellable>, move |res| {
        if let Ok(Some(text)) = res {
            if !text.is_empty() {
                send_paste(&session, &text, bracketed);
                return;
            }
        }
        if !allow_image {
            return;
        }
        // OpenCode y Pi Agent leen el portapapeles nativo con su propio atajo
        // (Ctrl+V) y adjuntan la imagen. Se les reenvía la tecla en vez de
        // pegar una ruta.
        let has_image = clipboard_image
            .formats()
            .mime_types()
            .iter()
            .any(|mime| mime.starts_with("image/"));
        if has_image {
            let _ = session.borrow_mut().write(&[0x16]);
        }
    });
}

fn send_paste(session: &Rc<RefCell<Box<dyn PtySession>>>, text: &str, bracketed: bool) {
    let bytes = termust_core::history::clipboard_paste_payload(text, bracketed);
    let _ = session.borrow_mut().write(&bytes);
}
