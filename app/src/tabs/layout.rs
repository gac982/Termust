use gtk::glib;
use gtk::prelude::*;
use gtk4 as gtk;
use std::time::Duration;

pub(super) fn schedule_positions(positions: Vec<(gtk::Paned, f64)>) {
    if positions.is_empty() {
        return;
    }
    glib::idle_add_local_once(move || apply_positions(positions, 8));
}

fn apply_positions(positions: Vec<(gtk::Paned, f64)>, attempts: u8) {
    let mut pending = Vec::new();
    for (paned, ratio) in positions {
        let extent = match paned.orientation() {
            gtk::Orientation::Horizontal => paned.width(),
            _ => paned.height(),
        };
        if extent > 10 {
            paned.set_position((extent as f64 * ratio).round() as i32);
        } else if attempts > 0 {
            pending.push((paned, ratio));
        }
    }
    if !pending.is_empty() {
        glib::timeout_add_local_once(Duration::from_millis(30), move || {
            apply_positions(pending, attempts - 1)
        });
    }
}

pub(super) fn scrollback_lines(panes: usize) -> usize {
    const BUDGET: usize = 64 * 1024 * 1024;
    const BYTES_PER_LINE: usize = 4 * 1024;
    (BUDGET / (BYTES_PER_LINE * panes.max(1))).clamp(500, 2_000)
}
