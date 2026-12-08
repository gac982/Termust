#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_PANES_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(700), move || {
        let mut failed = false;
        let mut check = |label: &str, ok: bool| {
            eprintln!(
                "termust-panes-test: {label} {}",
                if ok { "ok" } else { "FAIL" }
            );
            failed |= !ok;
        };
        {
            let mut mgr = manager.borrow_mut();
            check("inicio 1 panel", mgr.active_pane_count() == 1);
            check(
                "split horizontal",
                mgr.split_active(SplitOrientation::Horizontal).is_ok(),
            );
            check("2 paneles", mgr.active_pane_count() == 2);
            check("foco izquierda", mgr.focus_direction(Direction::Left));
            check("foco derecha", mgr.focus_direction(Direction::Right));
            check(
                "split vertical",
                mgr.split_active(SplitOrientation::Vertical).is_ok(),
            );
            check("3 paneles", mgr.active_pane_count() == 3);
            check(
                "split vertical 2",
                mgr.split_active(SplitOrientation::Vertical).is_ok(),
            );
            check("4 paneles", mgr.active_pane_count() == 4);
            check(
                "quinto panel rechazado",
                mgr.split_active(SplitOrientation::Vertical).is_err(),
            );
            mgr.close_active();
            check("cierre 4->3", mgr.active_pane_count() == 3);
            mgr.close_active();
            check("cierre 3->2", mgr.active_pane_count() == 2);
            mgr.close_active();
            check("cierre 2->1", mgr.active_pane_count() == 1);
        }
        if failed {
            std::process::exit(1);
        }
        app.quit();
    });
}
