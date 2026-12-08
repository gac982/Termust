#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_EXIT_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(1200), move || {
        manager.borrow().send_active(b"exit\n");
        let app = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(3500), move || {
            eprintln!("termust-exit-test: la app no se cerró FAIL");
            app.quit();
            std::process::exit(1);
        });
    });
}
