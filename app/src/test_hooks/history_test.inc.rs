#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_HISTORY_TEST").is_some() {
    history_index.borrow_mut().insert(HistoryEntry::new(
        "echo HISTORY_OK",
        home.clone(),
        0,
        Some(0),
        HistorySource::Session,
    ));
    let manager = manager.clone();
    let history = history.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(900), move || {
        let anchor = manager
            .borrow()
            .active_view()
            .map(|view| view.widget().clone());
        let Some(anchor) = anchor else {
            eprintln!("termust-history-test: FAIL sin vista");
            std::process::exit(1);
        };
        let inserted: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let captured = inserted.clone();
        let insert: Rc<dyn Fn(String)> =
            Rc::new(move |text| *captured.borrow_mut() = Some(text));
        let panes = manager.borrow().active_tab_panes().into_iter().collect();
        history.open_for(&anchor, insert, panes);
        let history2 = history.clone();
        let app2 = app.clone();
        let inserted2 = inserted.clone();
        glib::timeout_add_local_once(Duration::from_millis(300), move || {
            let open = history2.is_open();
            let rows = history2.row_count();
            history2.insert_selected();
            let text = inserted2.borrow().clone();
            // El historial real importado puede tener entradas antes de la
            // del test; lo relevante es que haya filas, que se inserte una
            // y que el diálogo se cierre.
            let ok = open
                && rows >= 1
                && text.as_deref().is_some_and(|text| !text.is_empty())
                && !history2.is_open();
            eprintln!(
                "termust-history-test: open={open} rows={rows} text={text:?} closed={} {}",
                !history2.is_open(),
                if ok { "ok" } else { "FAIL" }
            );
            if !ok {
                std::process::exit(1);
            }
            app2.quit();
        });
    });
}
