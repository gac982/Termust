//! Números de línea y marcadores de fold del visor.

use std::collections::HashSet;

use gtk::prelude::*;
use gtk4 as gtk;
use termust_syntax::FoldRegion;

pub(super) fn draw(
    cr: &gtk::cairo::Context,
    width: i32,
    text_view: &gtk::TextView,
    buffer: &gtk::TextBuffer,
    folds: &[FoldRegion],
    folded: &HashSet<usize>,
) {
    let visible = text_view.visible_rect();
    let (first_iter, _) = text_view.line_at_y(visible.y());
    let first = first_iter.line().max(0) as usize;
    let line_count = buffer.line_count().max(1) as usize;
    let (last_iter, _) = text_view.line_at_y(visible.y() + visible.height().max(1));
    let last = (last_iter.line().max(first as i32) as usize).min(line_count.saturating_sub(1));
    for line in first..=last {
        let Some(iter) = buffer.iter_at_line(line as i32) else {
            continue;
        };
        let rect = text_view.iter_location(&iter);
        let layout = text_view.create_pango_layout(Some(&(line + 1).to_string()));
        let text_width = layout.pixel_size().0;
        let x = (width - text_width - 8) as f64;
        let y = (rect.y() - visible.y()) as f64;
        cr.set_source_rgba(0.55, 0.55, 0.55, 0.85);
        cr.move_to(x, y);
        pangocairo::functions::show_layout(cr, &layout);
        if folds.iter().any(|fold| fold.start_line == line) {
            let expanded = !folded.contains(&line);
            cr.set_source_rgba(0.65, 0.65, 0.65, 0.9);
            cr.move_to(8.0, y + 1.0);
            let _ = cr.show_text(if expanded { "▾" } else { "▸" });
        }
    }
}
