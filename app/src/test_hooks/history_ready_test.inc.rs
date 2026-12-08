#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_HISTORY_READY_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(2500), move || {
        let initial = manager
            .borrow()
            .active_view()
            .map(|view| view.history_ready())
            .unwrap_or(false);
        manager.borrow().send_active(b"x");
        let manager2 = manager.clone();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(400), move || {
            let typed = manager2
                .borrow()
                .active_view()
                .map(|view| view.history_ready())
                .unwrap_or(true);
            manager2.borrow().send_active(&[3]);
            let manager3 = manager2.clone();
            let app3 = app2.clone();
            glib::timeout_add_local_once(Duration::from_millis(800), move || {
                let again = manager3
                    .borrow()
                    .active_view()
                    .map(|view| view.history_ready())
                    .unwrap_or(false);
                let ok = initial && !typed && again;
                eprintln!(
                    "termust-history-ready: inicial={initial} con_texto={} tras_ctrl_c={again} {}",
                    !typed,
                    if ok { "ok" } else { "FAIL" }
                );
                if !ok {
                    std::process::exit(1);
                }
                app3.quit();
            });
        });
    });
}
