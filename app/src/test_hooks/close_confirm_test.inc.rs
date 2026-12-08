#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_CLOSE_CONFIRM_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(800), move || {
        {
            let mut mgr = manager.borrow_mut();
            let _ = mgr.split_active(SplitOrientation::Horizontal);
            mgr.send_active(b"sleep 30\n");
        }
        let manager2 = manager.clone();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(800), move || {
            let before = manager2.borrow().active_pane_count();
            TabManager::close_request(&manager2);
            let manager3 = manager2.clone();
            let app3 = app2.clone();
            glib::timeout_add_local_once(Duration::from_millis(500), move || {
                let mut failed = false;
                let mut check = |label: &str, ok: bool| {
                    eprintln!(
                        "termust-close-confirm-test: {label} {}",
                        if ok { "ok" } else { "FAIL" }
                    );
                    failed |= !ok;
                };
                check(
                    "no cerró con foreground",
                    manager3.borrow().active_pane_count() == before,
                );
                {
                    let mut mgr = manager3.borrow_mut();
                    mgr.focus_direction(Direction::Left);
                }
                TabManager::close_request(&manager3);
                let manager4 = manager3.clone();
                let app4 = app3.clone();
                glib::timeout_add_local_once(Duration::from_millis(500), move || {
                    let mut failed = false;
                    let mut check = |label: &str, ok: bool| {
                        eprintln!(
                            "termust-close-confirm-test: {label} {}",
                            if ok { "ok" } else { "FAIL" }
                        );
                        failed |= !ok;
                    };
                    check(
                        "cerró el panel inactivo",
                        manager4.borrow().active_pane_count() == 1,
                    );
                    if failed {
                        std::process::exit(1);
                    }
                    // Cerrar la pestaña (X) con foreground debe quedar en Stop
                    // y no cerrar hasta confirmar.
                    TabManager::close_request(&manager4);
                    let manager5 = manager4.clone();
                    let app5 = app4.clone();
                    glib::timeout_add_local_once(Duration::from_millis(400), move || {
                        let pages = manager5.borrow().tab_view().n_pages();
                        let ok = pages == 1;
                        eprintln!(
                            "termust-close-confirm-test: pestaña no cerró sin confirmar {}",
                            if ok { "ok" } else { "FAIL" }
                        );
                        if !ok {
                            std::process::exit(1);
                        }
                        app5.quit();
                    });
                });
                if failed {
                    std::process::exit(1);
                }
            });
        });
    });
}
