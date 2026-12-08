#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_HIG_TEST").is_some() {
    let window = window.clone();
    let overview_button = overview_button.clone();
    let tab_overview = tab_overview.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(700), move || {
        shortcuts::present(window.upcast_ref(), keymap.clone());
        let window2 = window.clone();
        let overview_button2 = overview_button.clone();
        let tab_overview2 = tab_overview.clone();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(500), move || {
            show_about(&window2);
            overview_button2.set_active(true);
            let tab_overview3 = tab_overview2.clone();
            let app3 = app2.clone();
            glib::timeout_add_local_once(Duration::from_millis(400), move || {
                let overview = tab_overview3.is_open();
                // La cabecera interna del overview no debe repetir los
                // controles de ventana de la barra principal.
                let own_controls = tab_overview3.shows_start_title_buttons()
                    || tab_overview3.shows_end_title_buttons();
                tab_overview3.set_open(false);
                eprintln!(
                    "termust-hig-test: atajos+acerca+overview={} {}, controles-propios={}",
                    if overview { "vista" } else { "cerrada" },
                    if overview { "ok" } else { "FAIL" },
                    if own_controls { "FAIL" } else { "off ok" }
                );
                if !overview || own_controls {
                    std::process::exit(1);
                }
                app3.quit();
            });
        });
    });
}
