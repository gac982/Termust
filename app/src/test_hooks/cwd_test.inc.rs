#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_CWD_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(900), move || {
        manager.borrow().send_active(b"cd /tmp\n");
        let manager2 = manager.clone();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(900), move || {
            let mut failed = false;
            let mut check = |label: &str, ok: bool| {
                eprintln!(
                    "termust-cwd-test: {label} {}",
                    if ok { "ok" } else { "FAIL" }
                );
                failed |= !ok;
            };
            let cwd = manager2.borrow().active_cwd();
            check(
                "cwd /tmp antes del split",
                cwd.as_ref().map(|p| p.ends_with("tmp")).unwrap_or(false),
            );
            {
                let mut mgr = manager2.borrow_mut();
                check(
                    "split hereda cwd",
                    mgr.split_active(SplitOrientation::Horizontal).is_ok(),
                );
                check("2 paneles", mgr.active_pane_count() == 2);
                check(
                    "ratio inicial 0.5",
                    mgr.ratio(&[])
                        .map(|r| (r - 0.5).abs() < 0.01)
                        .unwrap_or(false),
                );
                mgr.resize_direction(Direction::Right);
                check(
                    "resize a la derecha",
                    mgr.ratio(&[]).map(|r| r > 0.5).unwrap_or(false),
                );
                let active_before = mgr.active_pane();
                check(
                    "preset cuadrícula 2x2",
                    mgr.apply_preset(Preset::Grid2x2).is_ok(),
                );
                check(
                    "preset conserva panel activo",
                    active_before.is_some() && active_before == mgr.active_pane(),
                );
                check("4 paneles tras preset", mgr.active_pane_count() == 4);
                check(
                    "preset menor rechazado",
                    mgr.apply_preset(Preset::TwoColumns).is_err(),
                );
            }
            let manager3 = manager2.clone();
            let app3 = app2.clone();
            glib::timeout_add_local_once(Duration::from_millis(2000), move || {
                let mut failed = false;
                let mut check = |label: &str, ok: bool| {
                    eprintln!(
                        "termust-cwd-test: {label} {}",
                        if ok { "ok" } else { "FAIL" }
                    );
                    failed |= !ok;
                };
                let cwd = manager3.borrow().active_cwd();
                eprintln!("termust-cwd-test: cwd final = {cwd:?}");
                check(
                    "panel nuevo en /tmp",
                    cwd.as_ref().map(|p| p.ends_with("tmp")).unwrap_or(false),
                );
                if failed {
                    std::process::exit(1);
                }
                app3.quit();
            });
            if failed {
                std::process::exit(1);
            }
        });
    });
}
