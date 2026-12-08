#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_SESSION_VERIFY").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(1800), move || {
        let manager = manager.borrow();
        let tabs = manager.tab_count();
        let panes = manager.active_pane_count();
        let cwd = manager.active_cwd();
        let title = manager.active_title_override();
        let theme = manager.active_tab_theme_id();
        let ok = tabs == 2
            && panes == 2
            && theme.as_deref() == Some("gruvbox-dark")
            && cwd
                .as_ref()
                .map(|path| path.ends_with("tmp"))
                .unwrap_or(false)
            && title.as_deref() == Some("seed-tab");
        eprintln!(
            "termust-session-verify: tabs={tabs} panes={panes} cwd={cwd:?} title={title:?} tema={theme:?} {}",
            if ok { "ok" } else { "FAIL" }
        );
        if !ok {
            std::process::exit(1);
        }
        app.quit();
    });
}
