use std::collections::HashMap;
use std::path::{Path, PathBuf};

use termust_core::tabs::{PaneId, TabModel};

use crate::i18n;

pub struct RestoredSession {
    pub model: TabModel,
    pub pane_cwds: Vec<HashMap<PaneId, PathBuf>>,
}

/// Construye el modelo y los cwd por panel desde una sesión guardada.
pub fn restored_session(
    snapshot: &termust_store::SessionSnapshot,
    home: &Path,
) -> Result<RestoredSession, String> {
    let mut tabs = Vec::with_capacity(snapshot.tabs.len());
    let mut pane_cwds = Vec::with_capacity(snapshot.tabs.len());
    for tab in &snapshot.tabs {
        let mut cwds = HashMap::new();
        for pane in &tab.panes {
            let cwd = if pane.cwd.is_dir() {
                pane.cwd.clone()
            } else {
                home.to_path_buf()
            };
            cwds.insert(pane.id, cwd);
        }
        let active_cwd = cwds
            .get(&tab.active_pane)
            .cloned()
            .unwrap_or_else(|| home.to_path_buf());
        tabs.push(termust_core::tabs::RestoreTab {
            layout: tab.layout.clone(),
            active_pane: tab.active_pane,
            cwd: active_cwd,
            title_override: tab.title_override.clone(),
            last_osc_title: tab.last_osc_title.clone(),
            theme_id: tab.theme_id.clone(),
        });
        pane_cwds.push(cwds);
    }
    let model = TabModel::restore(tabs, snapshot.active_tab).map_err(|error| {
        i18n::tr_args(
            "invalid session: {error:?}",
            &[("error", &format!("{error:?}"))],
        )
    })?;
    Ok(RestoredSession { model, pane_cwds })
}
