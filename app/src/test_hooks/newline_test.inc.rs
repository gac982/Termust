#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_NEWLINE_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    let marker = std::env::temp_dir().join(format!("termust-newline-{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let marker2 = marker.clone();
    glib::timeout_add_local_once(Duration::from_millis(1500), move || {
        let inserted = {
            let manager = manager.borrow();
            match manager.active_view() {
                Some(view) => {
                    view.write_input(format!("touch '{}'", marker2.display()).as_bytes());
                    view.insert_newline()
                }
                None => false,
            }
        };
        let manager = manager.clone();
        let app = app.clone();
        let marker = marker2.clone();
        glib::timeout_add_local_once(Duration::from_millis(700), move || {
            // Antes de Enter el comando no debe haberse ejecutado.
            let ran_early = marker.exists();
            if let Some(view) = manager.borrow().active_view() {
                view.write_input(b"\r");
            }
            let app = app.clone();
            glib::timeout_add_local_once(Duration::from_millis(700), move || {
                let ran = marker.exists();
                let ok = inserted && !ran_early && ran;
                eprintln!(
                    "termust-newline: bracketed={inserted} temprano={ran_early} ejecutado={ran} {}",
                    if ok { "ok" } else { "FAIL" }
                );
                let _ = std::fs::remove_file(&marker);
                if !ok {
                    std::process::exit(1);
                }
                app.quit();
            });
        });
    });
}
