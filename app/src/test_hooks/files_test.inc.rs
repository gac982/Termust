#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_FILES_TEST").is_some() {
    let manager = manager.clone();
    let file_panel = file_panel.clone();
    let files_button = files_button.clone();
    let files_split = files_split.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(900), move || {
        let mut failed = false;
        let mut check = |label: &str, ok: bool| {
            eprintln!(
                "termust-files-test: {label} {}",
                if ok { "ok" } else { "FAIL" }
            );
            failed |= !ok;
        };
        let root = std::env::temp_dir().join(format!("termust-m8-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("a-dir")).unwrap();
        std::fs::create_dir_all(root.join("big")).unwrap();
        std::fs::create_dir_all(root.join("locked")).unwrap();
        std::fs::set_permissions(
            root.join("locked"),
            std::os::unix::fs::PermissionsExt::from_mode(0o000),
        )
        .unwrap();
        std::fs::write(root.join("a-dir/nested.txt"), b"nested").unwrap();
        std::fs::write(root.join("b.txt"), b"b").unwrap();
        std::fs::write(root.join("c.rs"), b"fn main() {}").unwrap();
        std::fs::write(root.join(".hidden"), b"h").unwrap();
        let _ = std::os::unix::fs::symlink("/ruta/que/no/existe", root.join("roto"));
        for index in 0..10_000 {
            std::fs::write(root.join(format!("big/f-{index:05}.txt")), b"").unwrap();
        }

        files_button.set_active(true);
        check("panel visible", files_split.shows_sidebar());
        file_panel.set_root(&root);
        let names = file_panel.visible_names();
        check(
            "tree_sorted_folders_first",
            names == vec!["a-dir", "big", "locked", "b.txt", "c.rs", "roto"],
        );
        let panel_settings = gsettings_with_key("files-panel");
        check(
            "files_panel_toggle_persists",
            panel_settings
                .as_ref()
                .map(|settings| settings.boolean("files-panel"))
                .unwrap_or(true),
        );

        file_panel.set_search("C.R");
        check(
            "files_search_typeahead",
            file_panel.visible_names() == vec!["c.rs"],
        );
        file_panel.set_search("");
        check("filtro limpiado", file_panel.rows() == 6);

        check(
            "roto no navegable",
            file_panel.name_is_navigable("roto") == Some(false),
        );
        let before = file_panel.current();
        check("activar roto no navega", !file_panel.activate_root("roto"));
        check(
            "files_broken_symlink_is_inert",
            file_panel.current() == before,
        );
        check(
            "carpeta sin permisos es fila inerte",
            file_panel.name_is_navigable("locked") == Some(false)
                && !file_panel.activate_root("locked")
                && file_panel.current() == before,
        );
        check("subir visible", file_panel.up_visible());

        let rows_before = file_panel.visible_names().len();
        check("expandir carpeta", file_panel.expand_root("a-dir"));
        check(
            "árbol lazy carga hijos al expandir",
            file_panel.visible_names().len() > rows_before
                && file_panel.visible_names().iter().any(|n| n == "nested.txt"),
        );

        file_panel.set_show_hidden(true);
        check(
            "archivos ocultos visibles",
            file_panel.visible_names().iter().any(|n| n == ".hidden"),
        );
        file_panel.set_show_hidden(false);

        std::fs::create_dir(root.join("vacia")).unwrap();
        file_panel.set_root(&root.join("vacia"));
        check(
            "carpeta vacía muestra estado",
            file_panel.is_showing_status()
                && file_panel.status_title() == i18n::tr("Empty folder"),
        );

        file_panel.set_root(&root.join("big"));
        check("subir visible en subcarpeta", file_panel.up_visible());
        let load_ms = file_panel.load_ms();
        eprintln!(
            "termust-files-test: 10k filas={} en {load_ms:.1} ms (objetivo 150 / duro 400)",
            file_panel.rows()
        );
        check(
            "tree_10k_entries_within_budget",
            file_panel.rows() == 10_000 && load_ms < 400.0,
        );

        file_panel.set_root(&root);
        manager.borrow().send_active(b"cd /tmp\n");
        let manager2 = manager.clone();
        let file_panel2 = file_panel.clone();
        let files_button2 = files_button.clone();
        let root2 = root.clone();
        let app2 = app.clone();
        let mut failed2 = failed;
        glib::timeout_add_local_once(Duration::from_millis(1600), move || {
            let mut check = |label: &str, ok: bool| {
                eprintln!(
                    "termust-files-test: {label} {}",
                    if ok { "ok" } else { "FAIL" }
                );
                failed2 |= !ok;
            };
            check(
                "files_follow_active_pane",
                file_panel2.current().ends_with("tmp"),
            );
            file_panel2.set_follow(false);
            manager2.borrow().send_active(b"cd /\n");
            let file_panel3 = file_panel2.clone();
            let files_button3 = files_button2.clone();
            let root3 = root2.clone();
            let app3 = app2.clone();
            let mut failed3 = failed2;
            glib::timeout_add_local_once(Duration::from_millis(1600), move || {
                let mut check = |label: &str, ok: bool| {
                    eprintln!(
                        "termust-files-test: {label} {}",
                        if ok { "ok" } else { "FAIL" }
                    );
                    failed3 |= !ok;
                };
                check(
                    "follow desactivado no navega",
                    file_panel3.current().ends_with("tmp"),
                );
                files_button3.set_active(false);
                let panel_settings = gsettings_with_key("files-panel");
                check(
                    "panel oculto",
                    panel_settings
                        .as_ref()
                        .map(|settings| !settings.boolean("files-panel"))
                        .unwrap_or(true),
                );
                files_button3.set_active(true);
                check(
                    "panel reabierto",
                    panel_settings
                        .as_ref()
                        .map(|settings| settings.boolean("files-panel"))
                        .unwrap_or(true),
                );

                file_panel3.set_root(&root3);
                {
                    // GIO establece el watch de forma asíncrona; se espera
                    // antes de crear el archivo para probar la notificación.
                    let root_watch = root3.clone();
                    glib::timeout_add_local_once(Duration::from_millis(350), move || {
                        let _ = std::fs::write(root_watch.join("watch-now.txt"), b"new");
                    });
                }
                let app4 = app3.clone();
                let file_panel4 = file_panel3.clone();
                let files_button4 = files_button3.clone();
                let root4 = root3.clone();
                let mut failed4 = failed3;
                glib::timeout_add_local_once(Duration::from_millis(900), move || {
                    let mut check = |label: &str, ok: bool| {
                        eprintln!(
                            "termust-files-test: {label} {}",
                            if ok { "ok" } else { "FAIL" }
                        );
                        failed4 |= !ok;
                    };
                    check(
                        "watch refresca la carpeta",
                        file_panel4
                            .visible_names()
                            .iter()
                            .any(|name| name == "watch-now.txt"),
                    );
                    file_panel4.set_follow(true);
                    files_button4.set_active(false);
                    let _ = std::fs::set_permissions(
                        root4.join("locked"),
                        std::os::unix::fs::PermissionsExt::from_mode(0o700),
                    );
                    let _ = std::fs::remove_dir_all(&root4);
                    eprintln!(
                        "termust-files-test: {}",
                        if failed4 { "FAIL" } else { "ok" }
                    );
                    if failed4 {
                        std::process::exit(1);
                    }
                    app4.quit();
                });
            });
        });
    });
}
