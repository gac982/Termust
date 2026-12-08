#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_HISTORY_BENCH").is_some() {
    use termust_core::history::{HistoryEntry, HistoryIndex, HistorySource};
    let app = app.clone();
    let home = home.clone();
    let mut index = HistoryIndex::new();
    for item in 0..10_000 {
        index.insert(HistoryEntry::new(
            format!("comando-{item} --flag"),
            home.clone(),
            item,
            Some(0),
            HistorySource::Session,
        ));
    }
    let mut samples = Vec::new();
    for query in 0..1_000 {
        let text = format!("comando-{}", query * 7 % 10_000);
        let start = std::time::Instant::now();
        let results = index.search(&text, 50);
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
        std::hint::black_box(results);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let p95 = samples[(samples.len() * 95) / 100];
    eprintln!(
        "termust-history-bench: entries=10000 mean={mean:.3} ms p95={p95:.3} ms max={:.3} ms",
        samples.last().copied().unwrap_or(0.0)
    );
    app.quit();
}
