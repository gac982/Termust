#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_HISTORY_CAPTURE_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    let history_index = history_index.clone();
    glib::timeout_add_local_once(Duration::from_millis(2500), move || {
        manager.borrow().send_active(b"echo HISTORY_REC\n");
        let history_index = history_index.clone();
        let app = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(1500), move || {
            let found = history_index
                .borrow()
                .search("HISTORY_REC", 5)
                .iter()
                .any(|entry| entry.text == "echo HISTORY_REC");
            eprintln!(
                "termust-history-capture: encontrado={found} {}",
                if found { "ok" } else { "FAIL" }
            );
            if !found {
                std::process::exit(1);
            }
            app.quit();
        });
    });
}
