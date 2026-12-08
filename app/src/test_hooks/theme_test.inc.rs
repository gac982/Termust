#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_THEME_TEST").is_some() {
    let appearance = appearance.clone();
    let manager = manager.clone();
    let preferences = preferences.clone();
    let window = window.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(900), move || {
        let before_theme = appearance.theme_id();
        let before_opacity = appearance.opacity();
        let before_scale = appearance.font_scale();
        appearance.set_theme_id(Some("catppuccin-mocha"));
        appearance.set_opacity(50);
        appearance.set_font_scale(1.5);
        let expected = appearance.theme("catppuccin-mocha").map(|theme| theme.fg);
        let gruvbox = appearance.theme("gruvbox-dark").map(|theme| theme.fg);
        let base = {
            let chosen = appearance.font_size();
            if chosen > 0.0 {
                chosen
            } else {
                appearance.base_font().size
            }
        };
        let high = appearance.high_contrast();
        let manager2 = manager.clone();
        let appearance2 = appearance.clone();
        let preferences2 = preferences.clone();
        let window2 = window.clone();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(400), move || {
            let mut failed = false;
            let mut check = |label: &str, ok: bool| {
                eprintln!(
                    "termust-theme-test: {label} {}",
                    if ok { "ok" } else { "FAIL" }
                );
                failed |= !ok;
            };
            let state = manager2
                .borrow()
                .active_view()
                .map(|view| (view.theme_fg(), view.bg_alpha(), view.font_size()));
            let Some((fg, alpha, size)) = state else {
                eprintln!("termust-theme-test: sin vista FAIL");
                std::process::exit(1);
            };
            check("tema global aplicado", Some(fg) == expected);
            check(
                "opacidad solo de fondo",
                if high {
                    alpha == 1.0
                } else {
                    (alpha - 0.5).abs() < 0.01
                },
            );
            check("zoom aplicado", (size - base * 1.5).abs() < 0.01);
            check(
                "ventana transparente",
                window2.has_css_class("termust-transparent") == !high,
            );

            manager2
                .borrow_mut()
                .set_active_tab_theme(Some("gruvbox-dark".to_string()));
            let tab_fg = manager2.borrow().active_view().map(|view| view.theme_fg());
            check("tema por pestaña", tab_fg == gruvbox);
            manager2.borrow_mut().set_active_tab_theme(None);
            let back_fg = manager2.borrow().active_view().map(|view| view.theme_fg());
            check("vuelve al tema global", back_fg == expected);

            preferences2.sync_now();
            check(
                "preferencias listan el catálogo",
                preferences2.theme_count() >= 30,
            );
            check(
                "preferencias reflejan opacidad",
                (preferences2.opacity_value() - 50.0).abs() < 0.01,
            );
            check(
                "preferencias reflejan zoom",
                (preferences2.zoom_value() - 1.5).abs() < 0.01,
            );
            check(
                "transparencia según alto contraste",
                preferences2.transparency_sensitive() == !high,
            );
            appearance2.set_opacity(90);
            preferences2.sync_now();
            check(
                "aviso de contraste con transparencia",
                if high {
                    !preferences2.warning_visible()
                } else {
                    preferences2.warning_visible()
                },
            );

            let persisted = gtk::gio::SettingsSchemaSource::default()
                .filter(|source| source.lookup(termust_core::APP_ID, true).is_some())
                .map(|_| gtk::gio::Settings::new(termust_core::APP_ID))
                .filter(|settings| {
                    settings
                        .settings_schema()
                        .map(|schema| schema.has_key("theme"))
                        .unwrap_or(false)
                });
            if let Some(settings) = persisted {
                check(
                    "tema persistido en GSettings",
                    settings.string("theme") == "catppuccin-mocha",
                );
                check(
                    "zoom persistido en GSettings",
                    (settings.double("font-scale") - 1.5).abs() < 0.01,
                );
            }

            appearance2.set_theme_id(if before_theme == AUTO_THEME {
                None
            } else {
                Some(before_theme.as_str())
            });
            appearance2.set_opacity(before_opacity);
            appearance2.set_font_scale(before_scale);
            manager2.borrow().refresh_appearance();
            eprintln!("termust-theme-test: {}", if failed { "FAIL" } else { "ok" });
            if failed {
                std::process::exit(1);
            }
            app2.quit();
        });
    });
}
