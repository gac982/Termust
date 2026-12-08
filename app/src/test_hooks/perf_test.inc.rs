#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_PERF_TEST").is_some() {
    let manager = manager.clone();
    let app = app.clone();
    let home = home.clone();
    let case = std::env::var("TERMUST_PERF_CASE").unwrap_or_else(|_| "1t".into());
    let tabs: usize = match case.as_str() {
        "1t" => 1,
        "9t" | "9h" | "idle9" => 9,
        "30t" | "30h" => 30,
        other => other.parse().unwrap_or(1),
    };
    glib::timeout_add_local_once(Duration::from_millis(900), move || {
        for _ in 1..tabs {
            if manager.borrow_mut().open_tab(home.clone()).is_err() {
                break;
            }
        }
        let manager2 = manager.clone();
        let app2 = app.clone();
        let case2 = case.clone();
        glib::timeout_add_local_once(Duration::from_millis(1200), move || {
            if case2.ends_with('h') {
                for index in 0..tabs {
                    manager2.borrow_mut().select_index(index);
                    manager2.borrow().send_active(b"seq 1 2000\n");
                }
                manager2.borrow_mut().select_index(0);
            }
            let manager3 = manager2.clone();
            let app3 = app2.clone();
            let case3 = case2.clone();
            let cpu_before = process_cpu_ticks();
            let cpu_clock = std::time::Instant::now();
            let wait_ms = if case3 == "idle9" { 10_000 } else { 2_200 };
            glib::timeout_add_local_once(Duration::from_millis(wait_ms), move || {
                let pss = pss_kb();
                let rss = rss_kb();
                let mut cpu = 0.0;
                if case3 == "idle9" {
                    cpu = cpu_percent_between(cpu_before, cpu_clock.elapsed());
                }
                eprintln!(
                    "termust-perf: caso={case3} pestañas={} pss={pss} kB rss={rss} kB cpu={cpu:.2}% history={}",
                    manager3.borrow().tab_count(),
                    manager3.borrow().history_total()
                );
                app3.quit();
            });
        });
    });
}
