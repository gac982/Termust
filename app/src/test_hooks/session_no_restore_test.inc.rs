#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_SESSION_NO_RESTORE_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(1500), move || {
        let manager = manager.borrow();
        let tabs = manager.tab_count();
        let panes = manager.active_pane_count();
        let cwd = manager.active_cwd();
        let title = manager.active_title_override();
        let ok = tabs == 1
            && panes == 1
            && !cwd
                .as_ref()
                .map(|path| path.ends_with("tmp"))
                .unwrap_or(true)
            && title.is_none();
        eprintln!(
            "termust-session-no-restore: tabs={tabs} panes={panes} cwd={cwd:?} title={title:?} {}",
            if ok { "ok" } else { "FAIL" }
        );
        if !ok {
            std::process::exit(1);
        }
        app.quit();
    });
}
