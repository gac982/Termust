#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_STARTUP9_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local(Duration::from_millis(20), move || {
        let (tabs, ready) = manager
            .try_borrow()
            .map(|manager| (manager.tab_count(), manager.ready_views()))
            .unwrap_or((0, 0));
        if (tabs >= 9 && ready >= 9) || started.elapsed() > Duration::from_secs(3) {
            eprintln!(
                "termust-startup9: pestañas={tabs} listas={ready} en {} ms",
                started.elapsed().as_millis()
            );
            app.quit();
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}
