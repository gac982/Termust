use super::*;
use crate::i18n;

impl TabManager {
    /// Pestañas en orden, con título visible, cwd y cuál está activa.
    /// Detecta agentes en todos los paneles y actualiza su estado.
    pub fn update_agents(&mut self, catalog: &AgentCatalog) {
        let mut detected: HashMap<(TabId, PaneId), AgentStatus> = HashMap::new();
        for entry in &self.entries {
            for (pane, view) in &entry.panes {
                if view.exited() {
                    // Se conserva la detección para mostrar Exited.
                }
                let argv = view.foreground_command();
                let title = view.title();
                let Some(rule) = catalog.detect(argv.as_deref(), title.as_deref()) else {
                    continue;
                };
                let lines = view.recent_lines(50);
                let cwd = view
                    .cwd()
                    .or_else(|| entry.pane_cwds.get(pane).cloned())
                    .unwrap_or_default();
                let alive = !view.exited() && view.has_foreground_job();
                let status = catalog.evaluate(
                    rule,
                    &AgentInput {
                        title: title.as_deref(),
                        recent_lines: &lines,
                        alive,
                        exit_code: view.exit_code(),
                        activity_age: view.output_age(),
                        cwd: &cwd,
                    },
                );
                detected.insert((entry.id, *pane), status);
            }
        }
        self.agents = detected;
    }

    pub fn active_agent(&self) -> Option<AgentStatus> {
        let index = self.active_entry_index()?;
        let entry = &self.entries[index];
        let pane = self
            .model
            .borrow()
            .get(entry.id)
            .map(|tab| tab.active_pane)?;
        self.agents.get(&(entry.id, pane)).cloned()
    }

    pub fn tab_summaries(&self) -> Vec<TabSummary> {
        let active = self.active_entry_index();
        let model = self.model.borrow();
        self.entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let cwd = model
                    .get(entry.id)
                    .map(|tab| tab.cwd.clone())
                    .unwrap_or_default();
                TabSummary {
                    id: entry.id,
                    title: entry.page.title().to_string(),
                    cwd,
                    active: Some(index) == active,
                    attention: entry.page.needs_attention(),
                }
            })
            .collect()
    }

    pub fn update_titles(&mut self) {
        let selected = self.tab_view.selected_page().map(|p| p.as_ptr());
        struct Update {
            page: TabPage,
            tab_id: TabId,
            title: Option<String>,
            cwd: Option<PathBuf>,
            foreground: Option<String>,
            exited: bool,
            panes: Vec<String>,
        }
        let mut updates = Vec::new();

        for entry in &self.entries {
            let (active, leaves) = {
                let model = self.model.borrow();
                match model.get(entry.id) {
                    Some(tab) => (tab.active_pane, tab.layout.leaves()),
                    None => continue,
                }
            };
            let view = entry.panes.get(&active);
            let title = view.and_then(|view| view.title());
            let cwd = view.and_then(|view| view.cwd());
            let foreground = view
                .and_then(|view| view.running_command())
                .or_else(|| view.and_then(|view| view.foreground_command()));
            let exited = entry.panes.values().any(|view| view.exited());
            if let Some(view) = view {
                // Solo la pestaña visible y solo cuando hubo salida nueva:
                // recent_lines copia toda la grilla.
                if Some(entry.page.as_ptr()) == selected
                    && view.output_age().map(|age| age < Duration::from_secs(2)) == Some(true)
                {
                    let last = view.recent_lines(1).join(" ");
                    if !last.is_empty() {
                        view.set_accessible_description(&last);
                    }
                }
            }
            let mut pane_lines = Vec::new();
            for pane in leaves {
                if let Some(view) = entry.panes.get(&pane) {
                    let cwd = view
                        .cwd()
                        .map(|c| c.display().to_string())
                        .unwrap_or_else(|| "?".into());
                    pane_lines.push(format!("{} {pane}: {cwd}", i18n::tr("panel")));
                }
            }
            updates.push(Update {
                page: entry.page.clone(),
                tab_id: entry.id,
                title,
                cwd,
                foreground,
                exited,
                panes: pane_lines,
            });
        }

        let mut session_changed = false;
        for update in updates {
            {
                let mut model = self.model.borrow_mut();
                if let Some(tab) = model.get_mut(update.tab_id) {
                    if tab.last_osc_title != update.title {
                        tab.last_osc_title = update.title;
                    }
                    if let Some(cwd) = update.cwd {
                        if tab.cwd != cwd {
                            tab.cwd = cwd;
                            session_changed = true;
                        }
                    }
                }
            }
            let (spec, label) = {
                let model = self.model.borrow();
                let Some(tab) = model.get(update.tab_id) else {
                    continue;
                };
                (
                    display_title(tab, update.foreground.as_deref()),
                    tab_label(tab, update.foreground.as_deref()),
                )
            };
            update.page.set_title(&label);
            let mut tooltip = spec.tooltip;
            for line in update.panes {
                tooltip.push('\n');
                tooltip.push_str(&line);
            }
            update.page.set_tooltip(&tooltip);
            update.page.set_needs_attention(update.exited);
            if Some(update.page.as_ptr()) == selected {
                self.window.set_title(Some(&spec.text));
            }
        }
        if session_changed {
            self.mark_dirty();
        }
    }
}
