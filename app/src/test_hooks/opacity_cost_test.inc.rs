#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_OPACITY_COST_TEST").is_some() {
    let appearance = appearance.clone();
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(1000), move || {
        let before = appearance.opacity();
        let high = appearance.high_contrast();
        let mut failed = false;
        let mut results = Vec::new();
        for percent in [0, 50, 100] {
            appearance.set_opacity(percent);
            manager.borrow().refresh_appearance();
            let sample = {
                let manager = manager.borrow();
                manager.active_view().map(|view| {
                    let per_frame = view.render_benchmark(800, 600, 40);
                    (per_frame, view.bg_alpha())
                })
            };
            let Some((per_frame, alpha)) = sample else {
                eprintln!("termust-opacity-cost: sin vista FAIL");
                std::process::exit(1);
            };
            let expected = if high {
                1.0
            } else {
                termust_core::appearance::bg_alpha(percent)
            };
            let alpha_ok = (alpha - expected).abs() < 0.01;
            failed |= !alpha_ok;
            results.push((percent, per_frame, alpha));
        }
        for (percent, per_frame, alpha) in &results {
            eprintln!(
                "termust-opacity-cost: opacidad={percent}% cuadro={:.2} ms alpha={alpha:.2} rss={} kB",
                per_frame.as_secs_f64() * 1000.0,
                rss_kb()
            );
        }
        for (_, per_frame, _) in &results {
            if per_frame.as_secs_f64() * 1000.0 > 100.0 {
                failed = true;
            }
        }
        appearance.set_opacity(before);
        manager.borrow().refresh_appearance();
        eprintln!(
            "termust-opacity-cost: {}",
            if failed { "FAIL" } else { "ok" }
        );
        if failed {
            std::process::exit(1);
        }
        app.quit();
    });
}
