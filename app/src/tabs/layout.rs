use super::*;

use gtk::glib;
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

impl TabManager {
    pub(super) fn build_node(
        &self,
        tab_id: TabId,
        node: &PaneTree,
        panes: &HashMap<PaneId, TerminalView>,
        path: &mut Vec<bool>,
        positions: &mut Vec<(gtk::Paned, f64)>,
    ) -> gtk::Widget {
        match node {
            PaneTree::Leaf(pane) => panes
                .get(pane)
                .map(|view| view.widget().clone().upcast())
                .unwrap_or_else(|| gtk::Label::new(Some(&i18n::tr("pane not available"))).upcast()),
            PaneTree::Split {
                orientation,
                ratio,
                first,
                second,
            } => {
                let gtk_orientation = match orientation {
                    SplitOrientation::Horizontal => gtk::Orientation::Horizontal,
                    SplitOrientation::Vertical => gtk::Orientation::Vertical,
                };
                let paned = gtk::Paned::new(gtk_orientation);
                paned.set_hexpand(true);
                paned.set_vexpand(true);
                paned.set_resize_start_child(true);
                paned.set_resize_end_child(true);
                paned.set_shrink_start_child(false);
                paned.set_shrink_end_child(false);

                let split_path = path.clone();
                {
                    let model = self.model.clone();
                    let suspend = self.suspend_ratios.clone();
                    paned.connect_position_notify(move |paned| {
                        // Paneles viejos (aún referenciados por posiciones
                        // pendientes) no deben tocar el modelo.
                        if suspend.get() != 0 || paned.parent().is_none() {
                            return;
                        }
                        let extent = match paned.orientation() {
                            gtk::Orientation::Horizontal => paned.width(),
                            _ => paned.height(),
                        };
                        let position = paned.position();
                        if extent < 20 || position <= 0 {
                            return;
                        }
                        let ratio = (position as f64 / extent as f64).clamp(0.1, 0.9);
                        if let Ok(mut model) = model.try_borrow_mut() {
                            let _ = model.set_ratio(tab_id, &split_path, ratio);
                        }
                    });
                }

                path.push(false);
                let start = self.build_node(tab_id, first, panes, path, positions);
                path.pop();
                path.push(true);
                let end = self.build_node(tab_id, second, panes, path, positions);
                path.pop();

                paned.set_start_child(Some(&start));
                paned.set_end_child(Some(&end));
                positions.push((paned.clone(), *ratio));
                paned.upcast()
            }
        }
    }

    pub(super) fn rebuild(&mut self, tab_id: TabId) {
        let Some(index) = self.entries.iter().position(|e| e.id == tab_id) else {
            return;
        };
        let layout = {
            let model = self.model.borrow();
            model.get(tab_id).map(|tab| tab.layout.clone())
        };
        let Some(layout) = layout else {
            return;
        };

        suspend_for(&self.suspend_ratios);
        suspend_for(&self.suspend_focus);
        let entry = &self.entries[index];
        if layout.len() > 1 {
            entry.container.add_css_class("termust-multi-pane");
        } else {
            entry.container.remove_css_class("termust-multi-pane");
        }
        // Sacar las vistas sobrevivientes del árbol viejo antes de soltar el
        // contenedor y retener el árbol viejo hasta después de insertar el
        // nuevo: su finalización no debe tocar las vistas ya reubicadas.
        for view in entry.panes.values() {
            view.widget().unparent();
        }
        let mut old_children = Vec::new();
        while let Some(child) = entry.container.first_child() {
            entry.container.remove(&child);
            old_children.push(child);
        }
        for child in &old_children {
            if let Some(paned) = child.downcast_ref::<gtk::Paned>() {
                paned.set_start_child(None::<&gtk::Widget>);
                paned.set_end_child(None::<&gtk::Widget>);
            }
        }
        let mut positions = Vec::new();
        let mut path = Vec::new();
        let root = self.build_node(tab_id, &layout, &entry.panes, &mut path, &mut positions);
        entry.container.append(&root);
        drop(old_children);
        schedule_positions(positions);
        self.mark_dirty();
    }
}
