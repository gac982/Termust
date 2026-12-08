#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_STARTUP_TEST").is_some() {
    eprintln!(
        "termust-startup: pestaña activa adjunta en {} ms",
        started.elapsed().as_millis()
    );
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local(Duration::from_millis(5), move || {
        let ready = manager
            .try_borrow()
            .ok()
            .and_then(|manager| manager.active_view().map(|view| view.history_ready()))
            .unwrap_or(false);
        if ready || started.elapsed() > Duration::from_secs(2) {
            eprintln!(
                "termust-startup: primer prompt en {} ms",
                started.elapsed().as_millis()
            );
            app.quit();
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}
