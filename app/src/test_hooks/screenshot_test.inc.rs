#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_SCREENSHOT_TEST").is_some() {
    let window = window.clone();
    let manager = manager.clone();
    let viewer = viewer.clone();
    let file_split = file_split.clone();
    let files_button = files_button.clone();
    let file_panel = file_panel.clone();
    let preferences = preferences.clone();
    let history = history.clone();
    let agent_bar = agent_bar.clone();
    let keymap = keymap.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(1200), move || {
        let _ = std::fs::create_dir_all("data/screenshots");
        let repo = std::env::current_dir().unwrap_or_default();
        let cwd = std::env::temp_dir().join("opencode").join("proyecto");
        let _ = std::fs::remove_dir_all(&cwd);
        std::fs::create_dir_all(&cwd).unwrap();
        for dir in ["app", "crates", "data", "flatpak", "scripts"] {
            let _ = std::fs::create_dir_all(cwd.join(dir));
        }
        for file in [
            "CHANGELOG.md",
            "README.md",
            "Cargo.toml",
            "LICENSE",
            "NOTICE",
            "rust-toolchain.toml",
        ] {
            let _ = std::fs::copy(repo.join(file), cwd.join(file));
        }
        agent_bar.set_opacity(0.0);
        files_button.set_active(true);
        file_panel.set_follow(false);
        let _ = file_panel.set_root(&cwd);
        viewer.open_file_now(&cwd.join("CHANGELOG.md"));
        file_split.set_show_sidebar(true);
        let command = format!(
            "PS1='\\[\\e[1;32m\\]usuario@equipo\\[\\e[0m\\]:\\[\\e[1;34m\\]~/proyecto\\[\\e[0m\\]$ '; cd '{}'; clear\n",
            cwd.display()
        );
        manager.borrow().send_active(command.as_bytes());

        let window2 = window.clone();
        let preferences2 = preferences.clone();
        let manager2 = manager.clone();
        let history2 = history.clone();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(1600), move || {
            let main_ok =
                screenshot::save_widget_png(&window2, "data/screenshots/terminal.png");
            eprintln!("termust-screenshot: terminal={main_ok}");
            preferences2.present(&window2);

            let preferences3 = preferences2.clone();
            let manager3 = manager2.clone();
            let history3 = history2.clone();
            let app3 = app2.clone();
            glib::timeout_add_local_once(Duration::from_millis(900), move || {
                let prefs_ok = screenshot::save_widget_png(
                    preferences3.dialog(),
                    "data/screenshots/preferences.png",
                );
                eprintln!("termust-screenshot: preferences={prefs_ok}");
                preferences3.close();

                let anchor = manager3
                    .borrow()
                    .active_view()
                    .map(|view| view.widget().clone());
                let Some(anchor) = anchor else {
                    eprintln!("termust-screenshot: sin terminal FAIL");
                    app3.quit();
                    return;
                };
                history3.seed_demo(&[
                    "cargo build --release",
                    "git status --short",
                    "cargo test --workspace",
                    "git log --oneline -5",
                    "btop",
                ]);
                let panes = manager3.borrow().active_tab_panes().into_iter().collect();
                history3.open_for(&anchor, Rc::new(|_| {}), panes);
                let history4 = history3.clone();
                let window4 = window2.clone();
                let keymap4 = keymap.clone();
                let app4 = app3.clone();
                glib::timeout_add_local_once(Duration::from_millis(700), move || {
                    let history_ok = screenshot::save_widget_png(
                        history4.dialog(),
                        "data/screenshots/history.png",
                    );
                    eprintln!("termust-screenshot: history={history_ok}");
                    history4.close();
                    let dialog = shortcuts::present(window4.upcast_ref(), keymap4);
                    let app5 = app4.clone();
                    glib::timeout_add_local_once(Duration::from_millis(600), move || {
                        let ok = screenshot::save_widget_png(
                            &dialog,
                            "data/screenshots/shortcuts.png",
                        );
                        eprintln!("termust-screenshot: shortcuts={ok}");
                        dialog.close();
                        let popover = manager3
                            .borrow()
                            .active_view()
                            .map(|view| view.open_context_menu_at(120.0, 140.0));
                        let app6 = app5.clone();
                        glib::timeout_add_local_once(Duration::from_millis(500), move || {
                            let menu_ok = popover
                                .as_ref()
                                .map(|popover| {
                                    screenshot::save_widget_png(
                                        popover,
                                        "data/screenshots/context-menu.png",
                                    )
                                })
                                .unwrap_or(false);
                            eprintln!("termust-screenshot: menu={menu_ok}");
                            if let Some(popover) = popover.as_ref() {
                                popover.popdown();
                            }
                            app6.quit();
                        });
                    });
                });
            });
        });
    });
}
