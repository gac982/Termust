#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_SESSION_SEED").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    let home = home.clone();
    glib::timeout_add_local_once(Duration::from_millis(1500), move || {
        manager.borrow().send_active(b"cd /tmp\n");
        let manager2 = manager.clone();
        let app2 = app.clone();
        let home2 = home.clone();
        glib::timeout_add_local_once(Duration::from_millis(1200), move || {
            {
                let mut manager = manager2.borrow_mut();
                let _ = manager.split_active(SplitOrientation::Horizontal);
                manager.rename_tab("seed-tab");
                manager.set_active_tab_theme(Some("gruvbox-dark".to_string()));
                let _ = manager.open_tab(home2.clone());
                manager.select_index(0);
            }
            let manager3 = manager2.clone();
            let app3 = app2.clone();
            glib::timeout_add_local_once(Duration::from_millis(1200), move || {
                let snapshot = manager3.borrow().snapshot();
                let path = session_path.clone();
                match termust_store::save_snapshot(&path, &snapshot) {
                    Ok(()) => eprintln!("termust-session-seed: ok"),
                    Err(e) => eprintln!("termust-session-seed: FAIL {e}"),
                }
                app3.quit();
            });
        });
    });
}
