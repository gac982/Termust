#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_VIEWER_TEST").is_some() {
    let viewer = viewer.clone();
    let file_panel = file_panel.clone();
    let files_button = files_button.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(900), move || {
        let root = std::env::temp_dir().join(format!("termust-viewer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let rust = "struct App {\n    name: String,\n}\n\nimpl App {\n    fn new() -> Self {\n        Self { name: String::new() }\n    }\n}\n\nfn main() {\n    let app = App::new();\n    println!(\"{}\", app.name);\n}\n";
        std::fs::write(root.join("main.rs"), rust).unwrap();
        std::fs::write(
            root.join("widget.vue"),
            "<template><div>{{ msg }}</div></template>\n<script>\nconst msg = 1;\nfunction hi() { return msg; }\n</script>\n",
        )
        .unwrap();
        std::fs::write(root.join("data.bin"), [0u8, 159, 146, 150, 0, 1]).unwrap();
        std::fs::write(root.join("large.txt"), vec![b'a'; 2 * 1024 * 1024 + 10]).unwrap();
        std::fs::write(root.join("latin1.txt"), b"hola \xff mundo\n").unwrap();
        let hash_before = file_hash(&root.join("main.rs"));

        let mut failed = false;
        let mut check = |label: &str, ok: bool| {
            eprintln!(
                "termust-viewer-test: {label} {}",
                if ok { "ok" } else { "FAIL" }
            );
            failed |= !ok;
        };
        files_button.set_active(true);
        file_panel.set_root(&root);
        check(
            "el panel abre el archivo en el visor",
            file_panel.activate_root("main.rs") && viewer.is_open(),
        );
        check("muestra texto", viewer.is_showing_text());
        check(
            "lee el contenido",
            viewer.buffer_text().contains("struct App") && viewer.line_count() > 5,
        );
        check("lenguaje detectado", viewer.language_label() == "Rust");
        check(
            "ruta abierta",
            viewer.path().as_deref() == Some(root.join("main.rs").as_path()),
        );
        check("solo lectura", !viewer.is_editable());
        check("números de línea", viewer.line_count() > 0);

        let viewer2 = viewer.clone();
        let root2 = root.clone();
        let app2 = app.clone();
        let mut failed2 = failed;
        glib::timeout_add_local_once(Duration::from_millis(800), move || {
            let mut check = |label: &str, ok: bool| {
                eprintln!(
                    "termust-viewer-test: {label} {}",
                    if ok { "ok" } else { "FAIL" }
                );
                failed2 |= !ok;
            };
            check("resaltado del viewport", viewer2.highlight_count() > 0);
            check("folds calculados", viewer2.fold_count() > 0);
            check("outline calculado", viewer2.outline_count() > 0);
            let fold_line = viewer2.first_fold_line().unwrap_or(0);
            viewer2.toggle_fold_at_line(fold_line);
            check("plegar bloque", viewer2.folded_count() == 1);
            viewer2.toggle_fold_at_line(fold_line);
            check("desplegar bloque", viewer2.folded_count() == 0);
            check("búsqueda", viewer2.find("println"));
            check(
                "búsqueda selecciona",
                viewer2.selection_text().as_deref() == Some("println"),
            );
            let _buffer_changed = viewer2.try_insert_for_test("HACK");
            check(
                "viewer_never_writes_file",
                file_hash(&root2.join("main.rs")) == hash_before,
            );

            viewer2.open_file_now(&root2.join("data.bin"));
            check("viewer_binary_status_page", viewer2.is_showing_status());
            viewer2.open_file_now(&root2.join("large.txt"));
            check("archivo grande avisa", viewer2.banner_visible());
            viewer2.open_file_now(&root2.join("latin1.txt"));
            check("no UTF-8 avisa", viewer2.banner_visible());
            viewer2.open_file_now(&root2.join("widget.vue"));
            check("Vue detectado", viewer2.language_label().contains("Vue"));

            let viewer3 = viewer2.clone();
            let root3 = root2.clone();
            let app3 = app2.clone();
            let mut failed3 = failed2;
            glib::timeout_add_local_once(Duration::from_millis(700), move || {
                let mut check = |label: &str, ok: bool| {
                    eprintln!(
                        "termust-viewer-test: {label} {}",
                        if ok { "ok" } else { "FAIL" }
                    );
                    failed3 |= !ok;
                };
                check("Vue resaltado por inyección", viewer3.highlight_count() > 0);
                check(
                    "pagina archivo",
                    viewer3.is_showing_file_page() && !viewer3.is_showing_diff(),
                );
                let missing = root3.join("no-existe.rs");
                viewer3.open_file_now(&missing);
                check(
                    "ruta en error",
                    viewer3.path().as_deref() == Some(missing.as_path()),
                );
                check("estado en error", viewer3.is_showing_status());
                viewer3.show_diff_page();
                check("pagina diff", viewer3.is_showing_diff());
                viewer3.show_file_page();
                check(
                    "sin texto viejo",
                    viewer3.is_showing_status() && !viewer3.is_showing_text(),
                );
                check("sin buffer viejo", viewer3.buffer_text().is_empty());
                viewer3.close();
                check("cierra el visor", !viewer3.is_open());
                let _ = std::fs::remove_dir_all(&root3);
                eprintln!(
                    "termust-viewer-test: {}",
                    if failed3 { "FAIL" } else { "ok" }
                );
                if failed3 {
                    std::process::exit(1);
                }
                app3.quit();
            });
        });
    });
}
