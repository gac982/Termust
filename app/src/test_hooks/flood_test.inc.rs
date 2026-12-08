#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_FLOOD_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    let home = home.clone();
    glib::timeout_add_local_once(Duration::from_millis(900), move || {
        for _ in 1..3 {
            let _ = manager.borrow_mut().open_tab(home.clone());
        }
        for index in 0..3 {
            manager.borrow_mut().select_index(index);
            manager.borrow().send_active(b"yes\n");
        }
        manager.borrow_mut().select_index(0);
        let manager2 = manager.clone();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(6000), move || {
            let pss1 = pss_kb();
            let manager3 = manager2.clone();
            let app3 = app2.clone();
            glib::timeout_add_local_once(Duration::from_millis(4000), move || {
                let pss2 = pss_kb();
                eprintln!(
                    "termust-flood: pss_6s={pss1} kB pss_10s={pss2} kB delta={} kB",
                    pss2 as i64 - pss1 as i64
                );
                app3.quit();
                let _ = manager3;
            });
        });
    });
}
