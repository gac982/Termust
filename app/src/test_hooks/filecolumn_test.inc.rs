#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_FILECOLUMN_TEST").is_some() {
    let natural_narrow = std::env::var("TERMUST_FILECOLUMN_TEST")
        .map(|mode| mode == "narrow")
        .unwrap_or(false);
    let app = app.clone();
    let viewer = viewer.clone();
    let diff_view = diff_view.clone();
    let file_split = file_split.clone();
    let files_split = files_split.clone();
    let files_button = files_button.clone();
    let file_panel = file_panel.clone();
    let manager = manager.clone();
    let window = window.clone();
    glib::timeout_add_local_once(Duration::from_millis(700), move || {
        let root =
            std::env::temp_dir().join(format!("termust-filecolumn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let git = |args: &[&str]| {
            let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
            termust_host_exec::host_command("git", &args, Some(&root))
                .output()
                .unwrap()
        };
        git(&["init", "-q"]);
        git(&["config", "user.email", "t@t"]);
        git(&["config", "user.name", "t"]);
        std::fs::write(root.join("demo.rs"), "fn main() {}\n").unwrap();
        std::fs::write(root.join("demo2.rs"), "fn other() {}\n").unwrap();
        git(&["add", "demo.rs"]);
        git(&["commit", "-qm", "init"]);
        std::fs::write(
            root.join("demo.rs"),
            "fn main() {\n    println!(\"hola\");\n}\n",
        )
        .unwrap();

        let mut failed = false;
        let mut check = |label: &str, ok: bool| {
            eprintln!(
                "termust-filecolumn-test: {label} {}",
                if ok { "ok" } else { "FAIL" }
            );
            failed |= !ok;
        };
        // El arranque puede traer F9 activo desde GSettings; en angosto el
        // breakpoint colapsa y oculta el sidebar. Forzar el ciclo visible.
        files_button.set_active(false);
        files_button.set_active(true);
        let _ = file_panel.set_root(&root);
        check("arbol visible", files_split.shows_sidebar());
        let opened = file_panel.activate_root("demo.rs");
        check("archivo abierto", opened && viewer.is_open());
        check("columna visible", file_split.shows_sidebar());
        check("terminal visible", manager.borrow().tab_view().width() > 0);
        check(
            "arranca en archivo",
            viewer.is_showing_file_page() && !viewer.is_showing_diff(),
        );
        viewer.show_diff_page();

        let app2 = app.clone();
        let viewer2 = viewer.clone();
        let diff_view2 = diff_view.clone();
        let file_split2 = file_split.clone();
        let files_split2 = files_split.clone();
        let files_button2 = files_button.clone();
        let file_panel2 = file_panel.clone();
        let root2 = root.clone();
        glib::timeout_add_local_once(Duration::from_millis(1500), move || {
            let mut failed2 = failed;
            let mut check = |label: &str, ok: bool| {
                eprintln!(
                    "termust-filecolumn-test: {label} {}",
                    if ok { "ok" } else { "FAIL" }
                );
                failed2 |= !ok;
            };
            check(
                "diff cargado",
                diff_view2.line_count() > 0 && diff_view2.diff_text().contains("+"),
            );
            viewer2.close();
            check("columna oculta", !file_split2.shows_sidebar());
            let focused = gtk::prelude::GtkWindowExt::focus(&window)
                .map(|widget| widget.type_().name().to_string())
                .unwrap_or_default();
            check("foco terminal", focused.contains("GtkDrawingArea"));

            if natural_narrow {
                check("breakpoint angosto", file_split2.is_collapsed());
            }
            file_split2.set_collapsed(true);
            check("angosto simulado", file_split2.is_collapsed());
            files_button2.set_active(true);
            check("arbol visible angosto", files_split2.shows_sidebar());
            let before = gsettings_with_key("files-panel")
                .map(|settings| settings.boolean("files-panel"))
                .unwrap_or(false);
            let _ = file_panel2.set_root(&root2);
            check(
                "demo2 listado",
                file_panel2
                    .visible_names()
                    .iter()
                    .any(|name| name == "demo2.rs"),
            );
            let opened2 = file_panel2.activate_root("demo2.rs");
            check("segundo archivo", opened2 && viewer2.is_open());
            check("angosto oculta arbol", !files_split2.shows_sidebar());
            check("columna visible angosto", file_split2.shows_sidebar());
            check(
                "preferencia intacta",
                gsettings_with_key("files-panel")
                    .map(|settings| settings.boolean("files-panel"))
                    .unwrap_or(false)
                    == before,
            );

            let _ = std::fs::remove_dir_all(&root2);
            eprintln!(
                "termust-filecolumn-test: {}",
                if failed2 { "FAIL" } else { "ok" }
            );
            if failed2 {
                std::process::exit(1);
            }
            app2.quit();
        });
    });
}
