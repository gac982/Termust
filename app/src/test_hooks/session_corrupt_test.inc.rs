#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_SESSION_CORRUPT_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(1200), move || {
        let manager = manager.borrow();
        let tabs = manager.tab_count();
        let panes = manager.active_pane_count();
        let ok = tabs == 1 && panes == 1;
        eprintln!(
            "termust-session-corrupt: tabs={tabs} panes={panes} {}",
            if ok { "ok" } else { "FAIL" }
        );
        if !ok {
            std::process::exit(1);
        }
        app.quit();
    });
}
