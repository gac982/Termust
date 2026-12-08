#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_SESSION_DIRTY_DEV").is_some() {
    let manager = manager.clone();
    let home = home.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(700), move || {
        let _ = manager.borrow_mut().open_tab(home.clone());
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(1500), move || app2.quit());
    });
}
