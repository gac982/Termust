#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_PANE_EXIT_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(900), move || {
        let split = manager
            .borrow_mut()
            .split_active(SplitOrientation::Horizontal)
            .is_ok();
        manager.borrow().send_active(b"exit\n");
        let manager2 = manager.clone();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(2500), move || {
            let mgr = manager2.borrow();
            let count = mgr.active_pane_count();
            let children = mgr.active_container_children();
            let mapped = mgr.active_view().map(|view| view.widget().is_mapped());
            eprintln!(
                "termust-pane-exit-test: split={split} paneles={count} hijos={children} mapeado={mapped:?}"
            );
            if !split || count != 1 || children != 1 || mapped != Some(true) {
                std::process::exit(1);
            }
            app2.quit();
        });
    });
}
