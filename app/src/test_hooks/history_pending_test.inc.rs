#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_HISTORY_PENDING_TEST").is_some() {
    let manager = manager.clone();
    let history = history.clone();
    let history_index = history_index.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(2000), move || {
        let anchor = manager
            .borrow()
            .active_view()
            .map(|view| view.widget().clone());
        let Some(anchor) = anchor else {
            eprintln!("termust-history-pending: FAIL sin vista");
            std::process::exit(1);
        };
        let insert: history::InsertFn = Rc::new(|_| {});
        let panes = manager.borrow().active_tab_panes().into_iter().collect();
        history.open_for(&anchor, insert, panes);
        manager.borrow().send_active(b"sleep 5\n");
        let history2 = history.clone();
        let history_index2 = history_index.clone();
        let manager2 = manager.clone();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(1200), move || {
            let rows = history2.row_texts();
            let started = rows.first().is_some_and(|row| row == "sleep 5")
                && history_index2
                    .borrow()
                    .search("sleep 5", 5)
                    .iter()
                    .any(|entry| entry.text == "sleep 5" && entry.exit_code.is_none());
            manager2.borrow().send_active(&[3]);
            let history3 = history2.clone();
            let history_index3 = history_index2.clone();
            let app3 = app2.clone();
            glib::timeout_add_local_once(Duration::from_millis(1200), move || {
                let rows = history3.row_texts();
                let finished = rows.first().is_some_and(|row| row == "sleep 5")
                    && history_index3
                        .borrow()
                        .search("sleep 5", 5)
                        .iter()
                        .any(|entry| entry.text == "sleep 5" && entry.exit_code.is_some());
                let ok = started && finished;
                eprintln!(
                    "termust-history-pending: started={started} finished={finished} {}",
                    if ok { "ok" } else { "FAIL" }
                );
                if !ok {
                    std::process::exit(1);
                }
                app3.quit();
            });
        });
    });
}
