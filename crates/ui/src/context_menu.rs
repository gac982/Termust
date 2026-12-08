//! Menú contextual del terminal (solo Copiar/Pegar).

use gtk::gdk;
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use termust_core::pty::PtySession;
use termust_core::terminal::{Modes, TerminalEngine};
use termust_text_render::Selection;

use super::clipboard::{copy_selection, paste_from};
use super::input::is_ai_cli;

/// Abre el menú contextual en coordenadas del widget (tests y click derecho).
#[allow(clippy::too_many_arguments)]
pub(super) fn terminal_context_menu(
    area: &gtk::DrawingArea,
    engine: &Rc<RefCell<Box<dyn TerminalEngine>>>,
    selection: &Rc<Cell<Option<Selection>>>,
    session: &Rc<RefCell<Box<dyn PtySession>>>,
    modes: &Rc<Cell<Modes>>,
    labels: &Rc<RefCell<Option<(String, String)>>>,
    x: f64,
    y: f64,
) -> gtk::Popover {
    let can_copy = {
        let snapshot = engine.borrow_mut().snapshot();
        copy_selection(&snapshot, selection.get()).is_some()
    };
    let (copy_label, paste_label) = labels
        .borrow()
        .clone()
        .unwrap_or_else(|| ("Copy".to_string(), "Paste".to_string()));
    let engine_copy = engine.clone();
    let engine_paste = engine.clone();
    let selection_copy = selection.clone();
    let area_copy = area.clone();
    let session_paste = session.clone();
    let modes_paste = modes.clone();
    let area_paste = area.clone();
    show_terminal_menu(
        area,
        x,
        y,
        can_copy,
        &copy_label,
        &paste_label,
        move || {
            let snapshot = engine_copy.borrow_mut().snapshot();
            if let Some(text) = copy_selection(&snapshot, selection_copy.get()) {
                area_copy.clipboard().set_text(&text);
            }
        },
        move || {
            let allow_image = engine_paste
                .borrow()
                .running_command()
                .map(is_ai_cli)
                .unwrap_or(false);
            paste_from(
                area_paste.clipboard(),
                session_paste.clone(),
                modes_paste.get().bracketed_paste,
                allow_image,
            );
        },
    )
}

/// Menú contextual del terminal: solo Copiar y Pegar. El click derecho está
/// reservado para Termust, así que no se reenvía a la TUI.
#[allow(clippy::too_many_arguments)]
fn show_terminal_menu(
    area: &gtk::DrawingArea,
    x: f64,
    y: f64,
    can_copy: bool,
    copy_label: &str,
    paste_label: &str,
    on_copy: impl Fn() + 'static,
    on_paste: impl Fn() + 'static,
) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.set_has_arrow(false);
    popover.set_autohide(true);

    let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
    menu.add_css_class("menu");
    menu.set_margin_top(6);
    menu.set_margin_bottom(6);
    menu.set_margin_start(6);
    menu.set_margin_end(6);

    let copy = menu_item("edit-copy-symbolic", copy_label, can_copy);
    let paste = menu_item("edit-paste-symbolic", paste_label, true);
    menu.append(&copy);
    menu.append(&paste);
    popover.set_child(Some(&menu));
    popover.set_parent(area);
    popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));

    {
        let popover = popover.clone();
        copy.connect_clicked(move |_| {
            on_copy();
            popover.popdown();
        });
    }
    {
        let popover = popover.clone();
        paste.connect_clicked(move |_| {
            on_paste();
            popover.popdown();
        });
    }
    popover.connect_closed(|popover| popover.unparent());
    popover.popup();
    popover
}

fn menu_item(icon: &str, label: &str, sensitive: bool) -> gtk::Button {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let image = gtk::Image::from_icon_name(icon);
    let text = gtk::Label::new(Some(label));
    text.set_xalign(0.0);
    text.set_hexpand(true);
    row.append(&image);
    row.append(&text);

    let button = gtk::Button::new();
    button.set_child(Some(&row));
    button.add_css_class("flat");
    button.set_sensitive(sensitive);
    button
}
