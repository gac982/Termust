#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_CLOSE_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(800), move || {
        for _ in 0..3 {
            manager.borrow_mut().close_active();
        }
        let app = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(500), move || app.quit());
    });
}
