#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_VERTICAL_TABS_TEST").is_some() {
    let manager = manager.clone();
    let window = window.clone();
    let tabs_button = tabs_button.clone();
    let tab_sidebar = tab_sidebar.clone();
    let tab_bar = tab_bar.clone();
    let outer_split = outer_split.clone();
    let home = home.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(900), move || {
        let mut failed = false;
        let mut check = |label: &str, ok: bool| {
            eprintln!(
                "termust-vertical-tabs: {label} {}",
                if ok { "ok" } else { "FAIL" }
            );
            failed |= !ok;
        };
        {
            let mut manager = manager.borrow_mut();
            manager.rename_tab("vertical");
            let _ = manager.split_active(SplitOrientation::Horizontal);
            let _ = manager.open_tab(home.clone());
            manager.rename_tab("otra");
            let _ = manager.split_active(SplitOrientation::Horizontal);
        }
        let first_id = manager.borrow().tab_summaries()[0].id;
        let second_id = manager.borrow().tab_summaries()[1].id;
        manager.borrow_mut().select_tab(first_id);
        check(
            "selección por id actualiza el modelo",
            manager.borrow().active_tab_id() == Some(first_id),
        );
        let focused = gtk::prelude::GtkWindowExt::focus(&window).and_then(|widget| {
            manager
                .borrow()
                .active_view()
                .map(|view| view.widget() == &widget)
        });
        check("selección enfoca el terminal", focused == Some(true));

        let tabs = manager.borrow().tab_count();
        let panes = manager.borrow().active_pane_count();
        let cwd = manager.borrow().active_cwd();
        check("2 paneles antes", panes == 2);
        check("dos pestañas", tabs == 2);

        tabs_button.set_active(true);
        tab_sidebar.refresh();
        check(
            "sidebar visible",
            outer_split.shows_sidebar() && !tab_bar.is_visible(),
        );
        check(
            "una fila por pestaña",
            tab_sidebar.row_count() == tabs && tabs >= 1,
        );
        check(
            "vertical↔horizontal no pierde paneles",
            manager.borrow().tab_count() == tabs
                && manager.borrow().active_pane_count() == panes
                && manager.borrow().active_cwd() == cwd,
        );
        check(
            "vertical-tabs persistido",
            gsettings_with_key("vertical-tabs")
                .as_ref()
                .map(|settings| settings.boolean("vertical-tabs"))
                .unwrap_or(true),
        );

        tabs_button.set_active(false);
        check(
            "vuelve la barra horizontal",
            !outer_split.shows_sidebar() && tab_bar.is_visible(),
        );
        check(
            "horizontal conserva paneles",
            manager.borrow().tab_count() == tabs
                && manager.borrow().active_pane_count() == panes
                && manager.borrow().active_cwd() == cwd,
        );
        TabManager::close_tab(&manager, second_id);
        let manager2 = manager.clone();
        let app2 = app.clone();
        let mut failed2 = failed;
        glib::timeout_add_local_once(Duration::from_millis(400), move || {
            let mut check = |label: &str, ok: bool| {
                eprintln!(
                    "termust-vertical-tabs: {label} {}",
                    if ok { "ok" } else { "FAIL" }
                );
                failed2 |= !ok;
            };
            check(
                "cerrar por id cierra la pestaña completa",
                manager2.borrow().tab_count() == 1
                    && manager2.borrow().active_tab_id() == Some(first_id),
            );
            eprintln!(
                "termust-vertical-tabs: {}",
                if failed2 { "FAIL" } else { "ok" }
            );
            if failed2 {
                std::process::exit(1);
            }
            app2.quit();
        });
    });
}
