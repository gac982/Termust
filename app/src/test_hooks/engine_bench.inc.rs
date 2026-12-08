#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_ENGINE_BENCH").is_some() {
    use termust_core::terminal::{Size, TerminalEngine};
    use termust_text_render::{PaintOpts, TextRenderer};
    let app = app.clone();
    let mut engine = termust_term_engine::AlacrittyEngine::new(Size::new(120, 40), 2_000);
    let chunk = "x".repeat(120) + "\n";
    let mut payload = String::with_capacity(10 * 1024 * 1024);
    while payload.len() < 10 * 1024 * 1024 {
        payload.push_str(&chunk);
    }
    let bytes = payload.as_bytes();
    let started = std::time::Instant::now();
    for part in bytes.chunks(64 * 1024) {
        engine.feed(part);
    }
    let elapsed = started.elapsed();
    let mbps = bytes.len() as f64 / 1024.0 / 1024.0 / elapsed.as_secs_f64();
    let snapshot = engine.snapshot();
    let renderer = termust_render_cairo::CairoRenderer::new();
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 1280, 800).unwrap();
    let ctx = cairo::Context::new(&surface).unwrap();
    let opts = PaintOpts {
        font: termust_text_render::FontSpec::default(),
        selection: None,
        bg_alpha: 1.0,
    };
    let mut frames = Vec::new();
    for _ in 0..120 {
        let frame_start = std::time::Instant::now();
        renderer.paint(
            &ctx,
            &snapshot,
            &termust_text_render::Theme::default(),
            &opts,
        );
        frames.push(frame_start.elapsed().as_secs_f64() * 1000.0);
    }
    frames.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p50 = frames[frames.len() / 2];
    let p95 = frames[(frames.len() * 95) / 100];
    let mut key_frames = Vec::new();
    for _ in 0..200 {
        let start = std::time::Instant::now();
        engine.feed(b"a");
        let snapshot = engine.snapshot();
        renderer.paint(
            &ctx,
            &snapshot,
            &termust_text_render::Theme::default(),
            &opts,
        );
        key_frames.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    key_frames.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let key_p50 = key_frames[key_frames.len() / 2];
    let key_p95 = key_frames[(key_frames.len() * 95) / 100];
    eprintln!(
        "termust-engine-bench: parse={mbps:.1} MB/s frame_p50={p50:.2} ms frame_p95={p95:.2} ms key_p50={key_p50:.2} ms key_p95={key_p95:.2} ms"
    );
    app.quit();
}
