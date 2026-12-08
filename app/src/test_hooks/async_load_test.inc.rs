#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_ASYNC_LOAD_TEST").is_some() {
    let viewer = viewer.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(500), move || {
        viewer.open_file(std::path::Path::new("Cargo.toml"));
        let viewer2 = viewer.clone();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(700), move || {
            let ok = viewer2.is_showing_text() && viewer2.buffer_text().contains("[workspace]");
            eprintln!(
                "termust-async-load-test: texto={} {}",
                viewer2.is_showing_text(),
                if ok { "ok" } else { "FAIL" }
            );
            if !ok {
                std::process::exit(1);
            }
            app2.quit();
        });
    });
}
