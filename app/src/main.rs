// Los accesores `*_for_test` solo los usan los hooks; en release quedan sin
// llamadas a propósito.
#![cfg_attr(not(feature = "test-hooks"), allow(dead_code))]

mod actions;
mod appearance;
mod backup;
mod diff_render;
mod diff_view;
mod files;
mod git_async;
mod git_host;
mod git_panel;
mod history;
mod history_ui;
mod i18n;
mod key_dispatch;
mod markdown;
mod metrics;
mod preferences;
mod remotes;
#[cfg(feature = "test-hooks")]
mod screenshot;
mod session_sync;
mod settings;
mod shortcuts;
mod tab_sidebar;
mod tabs;
mod viewer;
mod window;
mod work_area;

use actions::update_agent_bar;
use appearance::{Appearance, AUTO_THEME};
use git_panel::GitPanel;
use gtk::gdk;
use gtk::glib;
use gtk4 as gtk;
use history_ui::open_history;
use key_dispatch::{map_key, viewer_key, ViewerKey};
use libadwaita::prelude::*;
use libadwaita::{Application, ApplicationWindow, HeaderBar, ToolbarView};
#[cfg(feature = "test-hooks")]
use metrics::{cpu_percent_between, file_hash, process_cpu_ticks, pss_kb, rss_kb};
use preferences::PreferencesController;
use session_sync::SessionSaver;
use settings::{gsettings_with_key, restore_preference, setting_bool};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use tab_sidebar::TabSidebar;
use tabs::TabManager;
use termust_agents::AgentCatalog;
#[cfg(feature = "test-hooks")]
use termust_agents::AgentState;
#[cfg(feature = "test-hooks")]
use termust_agents::AgentStatus;
use termust_core::history::{HistoryEntry, HistoryIndex, HistorySource};
use termust_core::keymap::{Action, Focus, Key as CoreKey, KeyEvent, Mods};
#[cfg(feature = "test-hooks")]
use termust_core::tabs::Direction;
use termust_core::tabs::{Preset, SplitOrientation};
use termust_pty_unix::UnixPtySpawner;
use viewer::{Viewer, ViewerColors};
use window::{install_css, show_about, show_error};

fn main() -> glib::ExitCode {
    // ADR-003: Cairo es el renderer de v1. GSK con GL agrega ~22 MB PSS a una
    // ventana vacía y rompe el presupuesto de RAM. Se respeta un override explícito.
    if std::env::var_os("GSK_RENDERER").is_none() {
        std::env::set_var("GSK_RENDERER", "cairo");
    }

    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("termust {}", env!("CARGO_PKG_VERSION"));
        return glib::ExitCode::SUCCESS;
    }

    // Antes de Application/GLib: setlocale y LANGUAGE no son thread-safe.
    i18n::init();

    let app = Application::builder()
        .application_id(termust_core::APP_ID)
        .build();
    app.set_flags(gtk::gio::ApplicationFlags::HANDLES_COMMAND_LINE);
    let no_restore = Rc::new(Cell::new(false));
    {
        let no_restore = no_restore.clone();
        app.connect_command_line(move |app, command_line| {
            let args: Vec<String> = command_line
                .arguments()
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            no_restore.set(args.iter().any(|arg| arg == "--no-restore"));
            app.activate();
            glib::ExitCode::SUCCESS
        });
    }
    let slot: Rc<RefCell<Option<ApplicationWindow>>> = Rc::new(RefCell::new(None));
    let activate_slot = slot.clone();
    let activate_no_restore = no_restore.clone();
    app.connect_activate(move |app| {
        if let Some(window) = activate_slot.borrow().as_ref() {
            window.present();
            return;
        }
        let window = build_ui(app, activate_no_restore.get());
        *activate_slot.borrow_mut() = Some(window);
    });
    app.run()
}

fn build_ui(app: &Application, no_restore: bool) -> ApplicationWindow {
    #[cfg(feature = "test-hooks")]
    let started = std::time::Instant::now();
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"));
    let testing = std::env::vars_os().any(|(key, _)| {
        let key = key.to_string_lossy();
        key.starts_with("TERMUST_") && key.ends_with("_TEST")
    });
    if !testing && std::env::var_os("TERMUST_NO_BACKUP").is_none() {
        backup::backup_state(&home);
    }
    let dev_tabs = initial_tabs() > 1;
    let seed = std::env::var_os("TERMUST_SESSION_SEED").is_some();
    let verify = std::env::var_os("TERMUST_SESSION_VERIFY").is_some();
    let corrupt_test = std::env::var_os("TERMUST_SESSION_CORRUPT_TEST").is_some();
    let fresh_hooks = [
        "TERMUST_PANES_TEST",
        "TERMUST_CWD_TEST",
        "TERMUST_CLOSE_CONFIRM_TEST",
        "TERMUST_CLOSE_TEST",
    ]
    .iter()
    .any(|key| std::env::var_os(key).is_some());
    let session_path = if fresh_hooks && std::env::var_os("TERMUST_SESSION_PATH").is_none() {
        std::env::temp_dir().join(format!("termust-hook-session-{}.json", std::process::id()))
    } else {
        termust_store::session_path()
    };
    let restore_enabled = !no_restore
        && !dev_tabs
        && !seed
        && !fresh_hooks
        && (verify || corrupt_test || restore_preference());
    let load = if restore_enabled {
        termust_store::load(&session_path)
    } else {
        termust_store::LoadResult::Missing
    };
    let (win_width, win_height, maximized) = match &load {
        termust_store::LoadResult::Loaded(snapshot) => (
            snapshot.window.width,
            snapshot.window.height,
            snapshot.window.maximized,
        ),
        _ => (1024, 700, false),
    };
    // El hook angosto necesita una ventana real <720 px. GTK4/Wayland no tiene
    // resize programático, así que el tamaño se fija antes de mapear.
    let (win_width, win_height, maximized) =
        if std::env::var("TERMUST_FILECOLUMN_TEST").as_deref() == Ok("narrow") {
            (700, 600, false)
        } else if std::env::var_os("TERMUST_SCREENSHOT_TEST").is_some() {
            (1600, 950, false)
        } else {
            (win_width, win_height, maximized)
        };

    let header = HeaderBar::new();
    let toolbar = ToolbarView::new();
    toolbar.add_top_bar(&header);

    let agent_icon = gtk::Image::from_icon_name("avatar-default-symbolic");
    let agent_name = gtk::Label::new(None);
    agent_name.add_css_class("heading");
    let agent_task = gtk::Label::new(None);
    agent_task.set_ellipsize(gtk::pango::EllipsizeMode::End);
    agent_task.set_xalign(0.0);
    agent_task.set_hexpand(true);
    agent_task.add_css_class("dim-label");
    agent_task.add_css_class("caption");
    let agent_dot = gtk::Label::new(Some("●"));
    agent_dot.add_css_class("termust-agent-dot");
    let agent_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    agent_bar.add_css_class("termust-agent-bar");
    agent_bar.set_margin_top(4);
    agent_bar.set_margin_bottom(4);
    agent_bar.set_margin_start(10);
    agent_bar.set_margin_end(10);
    agent_bar.append(&agent_icon);
    agent_bar.append(&agent_name);
    agent_bar.append(&agent_task);
    agent_bar.append(&agent_dot);
    agent_bar.set_visible(false);
    toolbar.add_bottom_bar(&agent_bar);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Termust")
        .default_width(win_width)
        .default_height(win_height)
        .content(&toolbar)
        .build();

    let appearance = Appearance::load(&home, termust_ui::system_monospace_font());
    let keymap = Rc::new(RefCell::new(shortcuts::load()));
    let spawner = match UnixPtySpawner::new() {
        Ok(s) => Rc::new(s),
        Err(e) => {
            show_error(&toolbar, &e.to_string());
            window.present();
            return window;
        }
    };
    let shell = termust_host_exec::default_shell();
    let integration = match termust_host_exec::materialize() {
        Ok(si) => si,
        Err(e) => {
            show_error(&toolbar, &e.to_string());
            window.present();
            return window;
        }
    };

    let mut notice: Option<String> = None;
    let make_fresh = || {
        TabManager::new(
            spawner.clone(),
            shell.clone(),
            integration.clone(),
            home.clone(),
            window.clone(),
            appearance.clone(),
        )
    };
    let manager = match load {
        termust_store::LoadResult::Loaded(mut snapshot) => {
            let missing = termust_store::fallback_cwds(&mut snapshot, &home);
            match tabs::restored_session(&snapshot, &home) {
                Ok(restored) => match TabManager::restore(
                    spawner.clone(),
                    shell.clone(),
                    integration.clone(),
                    window.clone(),
                    appearance.clone(),
                    restored.model,
                    restored.pane_cwds,
                ) {
                    Ok(manager) => {
                        notice = Some(if missing {
                            i18n::tr("Session restored; some directories did not exist and $HOME was used.")
                        } else {
                            i18n::tr("Session restored. Processes are not restored.")
                        });
                        Ok(manager)
                    }
                    Err(e) => {
                        eprintln!("termust: no se pudo restaurar la sesión: {e}");
                        notice = Some(i18n::tr(
                            "Could not restore the session; a new one was started.",
                        ));
                        make_fresh()
                    }
                },
                Err(e) => {
                    eprintln!("termust: sesión inválida: {e}");
                    notice = Some(i18n::tr(
                        "The saved session is invalid; a new one was started.",
                    ));
                    make_fresh()
                }
            }
        }
        termust_store::LoadResult::Corrupt(e) => {
            eprintln!("termust: sesión corrupta: {e}");
            notice = Some(i18n::tr(
                "Could not read the saved session; a new one was started.",
            ));
            make_fresh()
        }
        termust_store::LoadResult::FutureVersion(version) => {
            eprintln!("termust: sesión con schema v{version} no soportado");
            notice = Some(i18n::tr(
                "The saved session is from a newer version; it was ignored.",
            ));
            make_fresh()
        }
        termust_store::LoadResult::Missing => make_fresh(),
    };
    let manager = match manager {
        Ok(m) => Rc::new(RefCell::new(m)),
        Err(e) => {
            show_error(&toolbar, &e);
            window.present();
            return window;
        }
    };
    TabManager::connect(&manager);
    {
        let manager = Rc::downgrade(&manager);
        appearance.on_change(move || {
            if let Some(manager) = manager.upgrade() {
                if let Ok(manager) = manager.try_borrow() {
                    manager.refresh_appearance();
                }
            }
        });
    }
    manager.borrow().refresh_appearance();
    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/startup_test.inc.rs");
    }
    let agent_catalog = Rc::new(AgentCatalog::load());
    for error in &agent_catalog.errors {
        eprintln!("termust: regla de agente ignorada: {error}");
    }
    for _ in 1..initial_tabs() {
        if let Err(e) = manager.borrow_mut().open_tab(home.clone()) {
            eprintln!("termust: no se pudo abrir pestaña: {e}");
            break;
        }
    }
    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/startup9_test.inc.rs");
    }

    install_css();
    let new_tab = gtk::Button::builder()
        .icon_name("tab-new-symbolic")
        .tooltip_text(i18n::tr("New tab"))
        .build();
    new_tab.add_css_class("flat");
    new_tab.update_property(&[gtk::accessible::Property::Label(&i18n::tr("New tab"))]);
    {
        let manager = manager.clone();
        let home = home.clone();
        new_tab.connect_clicked(move |_| {
            if let Err(e) = manager.borrow_mut().open_tab(home.clone()) {
                eprintln!("termust: no se pudo abrir pestaña: {e}");
            }
        });
    }
    let files_visible = setting_bool("files-panel", false);
    let vertical_visible = setting_bool("vertical-tabs", false);
    let files_button = gtk::ToggleButton::builder()
        .icon_name("sidebar-show-symbolic")
        .tooltip_text(i18n::tr("File panel (F9)"))
        .active(files_visible)
        .build();
    files_button.add_css_class("flat");
    files_button.update_property(&[gtk::accessible::Property::Label(&i18n::tr("File panel"))]);
    let tabs_button = gtk::ToggleButton::builder()
        .icon_name("view-list-symbolic")
        .tooltip_text(i18n::tr("Vertical tabs (Ctrl+Shift+L)"))
        .active(vertical_visible)
        .build();
    tabs_button.add_css_class("flat");
    tabs_button.update_property(&[gtk::accessible::Property::Label(&i18n::tr("Vertical tabs"))]);
    let git_button = gtk::ToggleButton::builder()
        .label("Git")
        .tooltip_text(i18n::tr("Git (Ctrl+Shift+G)"))
        .build();
    git_button.add_css_class("flat");
    git_button.update_property(&[gtk::accessible::Property::Label(&i18n::tr("Git"))]);
    header.pack_start(&files_button);
    header.pack_start(&new_tab);
    header.pack_start(&tabs_button);
    header.pack_start(&git_button);
    let overview_button = gtk::ToggleButton::builder()
        .icon_name("view-grid-symbolic")
        .tooltip_text(i18n::tr("Tab overview"))
        .build();
    overview_button.add_css_class("flat");
    overview_button.update_property(&[gtk::accessible::Property::Label(&i18n::tr("Tab overview"))]);
    header.pack_start(&overview_button);
    let tab_bar = manager.borrow().tab_bar().clone();
    tab_bar.set_hexpand(true);
    tab_bar.set_halign(gtk::Align::Fill);
    tab_bar.set_visible(!vertical_visible);
    header.set_title_widget(Some(&tab_bar));
    let toast_overlay = libadwaita::ToastOverlay::new();
    toast_overlay.set_child(Some(manager.borrow().tab_view()));

    let viewer = Viewer::new(
        ViewerColors::from_theme(&appearance.render_theme(None)),
        toast_overlay.clone(),
    );
    let diff_view = diff_view::DiffView::new();
    viewer.set_diff_page(diff_view.widget());
    {
        let viewer = Rc::downgrade(&viewer);
        let theme_appearance = Rc::downgrade(&appearance);
        appearance.on_change(move || {
            let Some(appearance) = theme_appearance.upgrade() else {
                return;
            };
            if let Some(viewer) = viewer.upgrade() {
                viewer.apply_colors(&viewer::ViewerColors::from_theme(
                    &appearance.render_theme(None),
                ));
            }
        });
    }
    {
        let weak = Rc::downgrade(&viewer);
        let diff_view = diff_view.clone();
        viewer.set_on_page_changed(move |diff| {
            if !diff {
                return;
            }
            if let Some(viewer) = weak.upgrade() {
                if let Some(path) = viewer.path() {
                    diff_view.load(&path);
                }
            }
        });
    }
    let file_split = libadwaita::OverlaySplitView::new();
    file_split.set_sidebar(Some(viewer.widget()));
    file_split.set_content(Some(&toast_overlay));
    file_split.set_sidebar_position(gtk::PackType::End);
    file_split.set_min_sidebar_width(300.0);
    file_split.set_max_sidebar_width(760.0);
    file_split.set_sidebar_width_fraction(0.35);
    file_split.set_show_sidebar(false);
    viewer.widget().set_hexpand(true);
    viewer.widget().set_vexpand(true);
    {
        let manager = Rc::downgrade(&manager);
        let file_split = file_split.clone();
        viewer.set_on_close(move || {
            file_split.set_show_sidebar(false);
            if let Some(manager) = manager.upgrade() {
                if let Ok(manager) = manager.try_borrow() {
                    manager.focus_active();
                }
            }
        });
    }
    let git_panel = GitPanel::new(toast_overlay.clone());
    {
        let git_panel = git_panel.clone();
        let git_button = git_button.clone();
        let manager = Rc::downgrade(&manager);
        git_panel.set_on_close(move || {
            if git_button.is_active() {
                git_button.set_active(false);
            }
            if let Some(manager) = manager.upgrade() {
                if let Ok(manager) = manager.try_borrow() {
                    manager.focus_active();
                }
            }
        });
    }
    let suppress_files_persist = Rc::new(Cell::new(false));
    let hide_files_panel_session: Rc<dyn Fn()> = {
        let suppress = suppress_files_persist.clone();
        let files_button = files_button.clone();
        Rc::new(move || {
            suppress.set(true);
            files_button.set_active(false);
            suppress.set(false);
        })
    };
    let file_panel = files::FilePanel::new(&home, toast_overlay.clone());
    {
        let viewer = viewer.clone();
        let git_panel = git_panel.clone();
        let git_button = git_button.clone();
        let file_split = file_split.clone();
        let hide_files_panel_session = hide_files_panel_session.clone();
        file_panel.set_open_handler(move |path| {
            git_panel.close();
            if git_button.is_active() {
                git_button.set_active(false);
            }
            #[cfg(feature = "test-hooks")]
            viewer.open_file_now(&path);
            #[cfg(not(feature = "test-hooks"))]
            viewer.open_file(&path);
            file_split.set_show_sidebar(true);
            if file_split.is_collapsed() {
                hide_files_panel_session();
            }
        });
    }
    if files_visible {
        file_panel.activate();
    }
    let files_split = libadwaita::OverlaySplitView::new();
    files_split.set_sidebar(Some(file_panel.widget()));
    files_split.set_content(Some(&file_split));
    files_split.set_sidebar_position(gtk::PackType::Start);
    files_split.set_min_sidebar_width(220.0);
    files_split.set_max_sidebar_width(420.0);
    files_split.set_sidebar_width_fraction(0.22);
    files_split.set_show_sidebar(files_visible);

    let tab_sidebar = TabSidebar::new(&manager);
    let outer_split = libadwaita::OverlaySplitView::new();
    outer_split.set_sidebar(Some(tab_sidebar.widget()));
    outer_split.set_content(Some(&files_split));
    outer_split.set_sidebar_position(gtk::PackType::Start);
    outer_split.set_min_sidebar_width(190.0);
    outer_split.set_max_sidebar_width(320.0);
    outer_split.set_sidebar_width_fraction(0.18);
    outer_split.set_show_sidebar(vertical_visible);

    let tab_overview = libadwaita::TabOverview::new();
    tab_overview.set_view(Some(manager.borrow().tab_view()));
    tab_overview.set_enable_new_tab(false);
    tab_overview.set_enable_search(false);
    // La vista de pestañas trae su propia cabecera; sin esto repite los
    // controles de ventana y quedan dos juegos de minimizar/maximizar/cerrar.
    tab_overview.set_show_start_title_buttons(false);
    tab_overview.set_show_end_title_buttons(false);
    // Cerrado sigue siendo un overlay visible que, si es targetable, se come
    // todos los clics del terminal y de los sidebars.
    tab_overview.set_can_target(false);
    tab_overview.set_focusable(false);

    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&outer_split));
    overlay.add_overlay(&tab_overview);
    git_panel.widget().set_halign(gtk::Align::Fill);
    git_panel.widget().set_valign(gtk::Align::Fill);
    overlay.add_overlay(git_panel.widget());
    toolbar.set_content(Some(&overlay));
    {
        let overview = tab_overview.clone();
        overview_button.connect_toggled(move |button| {
            overview.set_open(button.is_active());
        });
        let button = overview_button.clone();
        tab_overview.connect_notify_local(Some("open"), move |overview, _| {
            overview.set_can_target(overview.is_open());
            overview.set_focusable(overview.is_open());
            if button.is_active() != overview.is_open() {
                button.set_active(overview.is_open());
            }
        });
    }

    {
        let condition = libadwaita::BreakpointCondition::parse("max-width: 720px")
            .expect("condición de breakpoint");
        let breakpoint = libadwaita::Breakpoint::new(condition);
        let files = files_split.clone();
        let outer = outer_split.clone();
        let file = file_split.clone();
        breakpoint.connect_apply(move |_| {
            files.set_collapsed(true);
            outer.set_collapsed(true);
            file.set_collapsed(true);
        });
        let files = files_split.clone();
        let outer = outer_split.clone();
        let file = file_split.clone();
        breakpoint.connect_unapply(move |_| {
            files.set_collapsed(false);
            outer.set_collapsed(false);
            file.set_collapsed(false);
        });
        window.add_breakpoint(breakpoint);
    }

    {
        let split = files_split.clone();
        let settings = gsettings_with_key("files-panel");
        let panel = file_panel.clone();
        let viewer = viewer.clone();
        let manager = manager.clone();
        let suppress = suppress_files_persist.clone();
        files_button.connect_toggled(move |button| {
            let active = button.is_active();
            split.set_show_sidebar(active);
            if active {
                // Abrir siempre en el directorio de la pestaña activa, aunque
                // el seguimiento continuo esté apagado.
                if let Some(cwd) = manager.borrow().active_cwd() {
                    panel.open_at(&cwd);
                }
                panel.activate();
                if split.is_collapsed() && viewer.is_open() {
                    viewer.close();
                }
            } else {
                panel.deactivate();
            }
            if !suppress.get() {
                if let Some(settings) = &settings {
                    let _ = settings.set_boolean("files-panel", active);
                }
            }
        });
    }
    {
        let split = outer_split.clone();
        let bar = tab_bar.clone();
        let settings = gsettings_with_key("vertical-tabs");
        tabs_button.connect_toggled(move |button| {
            let active = button.is_active();
            split.set_show_sidebar(active);
            bar.set_visible(!active);
            if let Some(settings) = &settings {
                let _ = settings.set_boolean("vertical-tabs", active);
            }
        });
    }
    {
        let viewer = viewer.clone();
        let git_panel = git_panel.clone();
        let manager = manager.clone();
        let home = home.clone();
        git_button.connect_toggled(move |button| {
            if !button.is_active() {
                git_panel.close();
                return;
            }
            viewer.close();
            let cwd = manager
                .borrow()
                .active_cwd()
                .filter(|cwd| cwd.is_dir())
                .unwrap_or_else(|| home.clone());
            git_panel.open(&cwd);
        });
    }

    let history_index = Rc::new(RefCell::new(HistoryIndex::new()));
    // El historial de la sesión se persiste aparte del `.zsh_history`: si el
    // shell muere sin volcar (cierre de ventana, apagado), no se pierde.
    let history_store: Option<PathBuf> = if testing || no_restore {
        // Los tests escriben a un archivo temporal via TERMUST_HISTORY_PATH.
        std::env::var_os("TERMUST_HISTORY_PATH").map(PathBuf::from)
    } else {
        Some(termust_store::history_path())
    };
    if let Some(path) = history_store.as_deref() {
        let mut loaded = termust_store::load_history(path);
        if loaded.len() > 5_000
            || std::fs::metadata(path)
                .map(|m| m.len() > termust_store::MAX_HISTORY_FILE_BYTES)
                .unwrap_or(false)
        {
            let keep = loaded.len().saturating_sub(5_000);
            let _ = termust_store::rewrite_history(path, &loaded[keep..]);
            loaded.drain(..keep);
        }
        let mut index = history_index.borrow_mut();
        for record in loaded {
            let mut entry = HistoryEntry::new(
                record.text,
                record.cwd,
                record.timestamp,
                record.exit_code,
                HistorySource::Session,
            );
            entry.panes.extend(record.panes);
            index.insert(entry);
        }
    }
    let history =
        history::HistoryController::new(history_index.clone(), home.clone(), toast_overlay.clone());
    let preferences = PreferencesController::new(appearance.clone());
    preferences::add_session_page(preferences.dialog());

    {
        let group = gtk::gio::SimpleActionGroup::new();
        let history_action = gtk::gio::SimpleAction::new("history", None);
        {
            let manager = manager.clone();
            let history = history.clone();
            let toast = toast_overlay.clone();
            history_action.connect_activate(move |_, _| {
                open_history(&manager, &history, &toast);
            });
        }
        group.add_action(&history_action);
        let prefs_action = gtk::gio::SimpleAction::new("preferences", None);
        {
            let window = window.clone();
            let preferences = preferences.clone();
            prefs_action.connect_activate(move |_, _| {
                preferences.present(&window);
            });
        }
        group.add_action(&prefs_action);
        let shortcuts_action = gtk::gio::SimpleAction::new("shortcuts", None);
        {
            let window = window.clone();
            let keymap = keymap.clone();
            shortcuts_action.connect_activate(move |_, _| {
                shortcuts::present(window.upcast_ref(), keymap.clone());
            });
        }
        group.add_action(&shortcuts_action);
        let about_action = gtk::gio::SimpleAction::new("about", None);
        {
            let window = window.clone();
            about_action.connect_activate(move |_, _| show_about(&window));
        }
        group.add_action(&about_action);
        let tab_theme = gtk::gio::SimpleAction::new("tab-theme", Some(glib::VariantTy::STRING));
        {
            let manager = manager.clone();
            let toast = toast_overlay.clone();
            tab_theme.connect_activate(move |_, param| {
                let Some(id) = param.and_then(|value| value.str()).map(str::to_string) else {
                    return;
                };
                let theme_id = if id == AUTO_THEME { None } else { Some(id) };
                if !manager.borrow_mut().set_active_tab_theme(theme_id) {
                    toast.add_toast(libadwaita::Toast::new(&i18n::tr("No active tab")));
                }
            });
        }
        group.add_action(&tab_theme);
        let clear_history = gtk::gio::SimpleAction::new("clear-history", None);
        {
            let index = history_index.clone();
            let toast = toast_overlay.clone();
            let store = history_store.clone();
            clear_history.connect_activate(move |_, _| {
                index.borrow_mut().clear();
                if let Some(path) = store.as_deref() {
                    let _ = termust_store::rewrite_history(path, &[]);
                }
                toast.add_toast(libadwaita::Toast::new(&i18n::tr("Command history cleared")));
            });
        }
        group.add_action(&clear_history);
        let split_right = gtk::gio::SimpleAction::new("split-right", None);
        {
            let manager = manager.clone();
            let toast = toast_overlay.clone();
            split_right.connect_activate(move |_, _| {
                if let Err(e) = manager
                    .borrow_mut()
                    .split_active(SplitOrientation::Horizontal)
                {
                    toast.add_toast(libadwaita::Toast::new(&e));
                }
            });
        }
        group.add_action(&split_right);
        let split_down = gtk::gio::SimpleAction::new("split-down", None);
        {
            let manager = manager.clone();
            let toast = toast_overlay.clone();
            split_down.connect_activate(move |_, _| {
                if let Err(e) = manager
                    .borrow_mut()
                    .split_active(SplitOrientation::Vertical)
                {
                    toast.add_toast(libadwaita::Toast::new(&e));
                }
            });
        }
        group.add_action(&split_down);

        for (name, preset) in [
            ("preset-two-columns", Preset::TwoColumns),
            ("preset-two-rows", Preset::TwoRows),
            ("preset-three-columns", Preset::ThreeColumns),
            ("preset-grid", Preset::Grid2x2),
        ] {
            let action = gtk::gio::SimpleAction::new(name, None);
            let manager = manager.clone();
            let toast = toast_overlay.clone();
            action.connect_activate(move |_, _| {
                if let Err(e) = manager.borrow_mut().apply_preset(preset) {
                    toast.add_toast(libadwaita::Toast::new(&e));
                }
            });
            group.add_action(&action);
        }

        let close_pane = gtk::gio::SimpleAction::new("close-pane", None);
        {
            let manager = manager.clone();
            close_pane.connect_activate(move |_, _| TabManager::close_request(&manager));
        }
        group.add_action(&close_pane);
        let rename_tab = gtk::gio::SimpleAction::new("rename-tab", None);
        {
            let manager = manager.clone();
            rename_tab.connect_activate(move |_, _| TabManager::rename_dialog(&manager));
        }
        group.add_action(&rename_tab);
        window.insert_action_group("pane", Some(&group));

        let menu = gtk::gio::Menu::new();
        menu.append(
            Some(i18n::tr("Split right").as_str()),
            Some("pane.split-right"),
        );
        menu.append(
            Some(i18n::tr("Split down").as_str()),
            Some("pane.split-down"),
        );
        let designs = gtk::gio::Menu::new();
        designs.append(
            Some(i18n::tr("Two columns").as_str()),
            Some("pane.preset-two-columns"),
        );
        designs.append(
            Some(i18n::tr("Two rows").as_str()),
            Some("pane.preset-two-rows"),
        );
        designs.append(
            Some(i18n::tr("Three columns").as_str()),
            Some("pane.preset-three-columns"),
        );
        designs.append(
            Some(i18n::tr("2×2 grid").as_str()),
            Some("pane.preset-grid"),
        );
        menu.append_submenu(Some(i18n::tr("Layouts").as_str()), &designs);
        let themes_menu = gtk::gio::Menu::new();
        let global_theme = gtk::gio::MenuItem::new(Some(i18n::tr("Global theme").as_str()), None);
        global_theme
            .set_action_and_target_value(Some("pane.tab-theme"), Some(&AUTO_THEME.to_variant()));
        themes_menu.append_item(&global_theme);
        for theme in appearance.themes() {
            let item = gtk::gio::MenuItem::new(Some(&theme.name), None);
            item.set_action_and_target_value(Some("pane.tab-theme"), Some(&theme.id.to_variant()));
            themes_menu.append_item(&item);
        }
        menu.append_submenu(Some(i18n::tr("Tab theme").as_str()), &themes_menu);
        menu.append(
            Some(i18n::tr("Preferences").as_str()),
            Some("pane.preferences"),
        );
        menu.append(
            Some(i18n::tr("Keyboard shortcuts").as_str()),
            Some("pane.shortcuts"),
        );
        menu.append(Some(i18n::tr("About Termust").as_str()), Some("pane.about"));
        menu.append(
            Some(i18n::tr("Command history").as_str()),
            Some("pane.history"),
        );
        menu.append(
            Some(i18n::tr("Clear history").as_str()),
            Some("pane.clear-history"),
        );
        menu.append(
            Some(i18n::tr("Rename tab").as_str()),
            Some("pane.rename-tab"),
        );
        menu.append(
            Some(i18n::tr("Close pane").as_str()),
            Some("pane.close-pane"),
        );
        let menu_button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .tooltip_text(i18n::tr("Menu"))
            .build();
        menu_button.update_property(&[gtk::accessible::Property::Label(&i18n::tr("Menu"))]);
        menu_button.set_menu_model(Some(&menu));
        header.pack_end(&menu_button);
    }

    manager.borrow().focus_active();

    {
        let keymap = keymap.clone();
        let manager = manager.clone();
        let home = home.clone();
        let toast_overlay = toast_overlay.clone();
        let history = history.clone();
        let appearance = appearance.clone();
        let preferences = preferences.clone();
        let key_window = window.clone();
        let files_button = files_button.clone();
        let tabs_button = tabs_button.clone();
        let viewer = viewer.clone();
        let tab_overview = tab_overview.clone();
        let git_button = git_button.clone();
        let git_panel = git_panel.clone();
        let files_split = files_split.clone();
        let hide_files_panel_session = hide_files_panel_session.clone();
        let key = gtk::EventControllerKey::new();
        key.set_propagation_phase(gtk::PropagationPhase::Capture);
        key.connect_key_pressed(move |_, keyval, _, state| {
            if tab_overview.is_open() {
                if keyval == gdk::Key::Escape {
                    tab_overview.set_open(false);
                    return glib::Propagation::Stop;
                }
                return glib::Propagation::Proceed;
            }
            let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
            match viewer_key(
                viewer.is_open(),
                viewer.is_showing_file_page(),
                keyval,
                ctrl,
            ) {
                ViewerKey::Close => {
                    viewer.close();
                    return glib::Propagation::Stop;
                }
                ViewerKey::Search => {
                    viewer.toggle_search();
                    return glib::Propagation::Stop;
                }
                ViewerKey::Pass => {}
            }
            if git_panel.is_open() {
                if keyval == gdk::Key::Escape {
                    git_button.set_active(false);
                    return glib::Propagation::Stop;
                }
                return glib::Propagation::Proceed;
            }
            if files_split.is_collapsed()
                && files_split.shows_sidebar()
                && keyval == gdk::Key::Escape
            {
                hide_files_panel_session();
                return glib::Propagation::Stop;
            }
            if history.is_open() {
                return glib::Propagation::Proceed;
            }
            let Some(key) = map_key(keyval) else {
                return glib::Propagation::Proceed;
            };
            let mods = Mods {
                ctrl: state.contains(gdk::ModifierType::CONTROL_MASK),
                shift: state.contains(gdk::ModifierType::SHIFT_MASK),
                alt: state.contains(gdk::ModifierType::ALT_MASK),
                logo: state.contains(gdk::ModifierType::SUPER_MASK),
            };
            if key == CoreKey::Up && mods == Mods::none() {
                let ready = manager
                    .try_borrow()
                    .ok()
                    .and_then(|manager| manager.active_view().map(|view| view.history_ready()))
                    .unwrap_or(false);
                if ready {
                    open_history(&manager, &history, &toast_overlay);
                    return glib::Propagation::Stop;
                }
            }
            let focus = manager
                .try_borrow()
                .ok()
                .and_then(|manager| manager.active_view().map(|view| view.widget().has_focus()))
                .map(|focused| {
                    if focused {
                        Focus::Terminal
                    } else {
                        Focus::Chrome
                    }
                })
                .unwrap_or(Focus::Chrome);
            let Some(action) = keymap.borrow().resolve(KeyEvent::new(key, mods), focus) else {
                return glib::Propagation::Proceed;
            };

            if action == Action::Fullscreen {
                key_window.set_fullscreened(!key_window.is_fullscreen());
                return glib::Propagation::Stop;
            }

            if action == Action::Copy {
                if let Some(view) = manager.borrow().active_view() {
                    view.copy_selection();
                }
                return glib::Propagation::Stop;
            }
            if action == Action::Paste {
                if let Some(view) = manager.borrow().active_view() {
                    view.paste();
                }
                return glib::Propagation::Stop;
            }
            if action == Action::InsertNewline {
                // También dentro de una TUI (OpenCode, Claude Code, vim):
                // solo inserta el salto si el programa pidió bracketed paste;
                // si no, se deja pasar como Enter normal.
                let inserted = manager
                    .borrow()
                    .active_view()
                    .map(|view| view.insert_newline())
                    .unwrap_or(false);
                return if inserted {
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                };
            }

            if action == Action::Preferences {
                preferences.present(&key_window);
                return glib::Propagation::Stop;
            }
            if action == Action::Shortcuts {
                shortcuts::present(key_window.upcast_ref(), keymap.clone());
                return glib::Propagation::Stop;
            }
            if action == Action::ToggleFiles {
                files_button.set_active(!files_button.is_active());
                return glib::Propagation::Stop;
            }
            if action == Action::ToggleVerticalTabs {
                tabs_button.set_active(!tabs_button.is_active());
                return glib::Propagation::Stop;
            }
            if action == Action::ToggleGit {
                git_button.set_active(!git_button.is_active());
                return glib::Propagation::Stop;
            }
            if action == Action::RenameTab {
                TabManager::rename_dialog(&manager);
                return glib::Propagation::Stop;
            }
            if action == Action::CloseTab {
                TabManager::close_request(&manager);
                return glib::Propagation::Stop;
            }

            let mut mgr = manager.borrow_mut();
            match action {
                Action::NewTab => {
                    if let Err(e) = mgr.open_tab(home.clone()) {
                        eprintln!("termust: no se pudo abrir pestaña: {e}");
                    }
                }
                Action::NextTab => mgr.select_next(),
                Action::PrevTab => mgr.select_prev(),
                Action::Activate(n) => mgr.select_index(n.saturating_sub(1)),
                Action::ActivateLast => mgr.select_last(),
                Action::MoveTabLeft => mgr.move_active(-1),
                Action::MoveTabRight => mgr.move_active(1),
                Action::SplitPane(orientation) => {
                    if let Err(e) = mgr.split_active(orientation) {
                        toast_overlay.add_toast(libadwaita::Toast::new(&e));
                    }
                }
                Action::FocusPane(direction) => {
                    mgr.focus_direction(direction);
                }
                Action::ResizePane(direction) => {
                    mgr.resize_direction(direction);
                }
                Action::ZoomIn => {
                    appearance.zoom(1);
                }
                Action::ZoomOut => {
                    appearance.zoom(-1);
                }
                Action::ZoomReset => {
                    appearance.set_font_scale(1.0);
                }
                _ => {}
            }
            glib::Propagation::Stop
        });
        window.add_controller(key);
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/session_dirty_dev.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/close_test.inc.rs");
    }

    {
        let manager = manager.clone();
        let history_index = history_index.clone();
        let history = history.clone();
        let file_panel = file_panel.clone();
        let files_split = files_split.clone();
        let tab_sidebar = tab_sidebar.clone();
        let git_panel = git_panel.clone();
        let window = window.clone();
        let tabs_button = tabs_button.clone();
        let agent_catalog = agent_catalog.clone();
        let agent_bar = agent_bar.clone();
        let agent_icon = agent_icon.clone();
        let agent_name = agent_name.clone();
        let agent_task = agent_task.clone();
        let agent_dot = agent_dot.clone();
        let last_followed: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
        let last_git_cwd: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
        let last_panels: Rc<Cell<usize>> = Rc::new(Cell::new(usize::MAX));
        // Latido de estado: títulos, agentes, panel de archivos y flush del
        // historial. 1 s alcanza y evita despertar dos veces por segundo.
        glib::timeout_add_local(Duration::from_secs(1), move || {
            if manager.borrow_mut().close_exited() {
                let window = window.clone();
                glib::idle_add_local_once(move || window.close());
                return glib::ControlFlow::Continue;
            }
            manager.borrow_mut().update_titles();
            let panels = manager.borrow().panel_count();
            if panels != last_panels.get() {
                last_panels.set(panels);
                manager.borrow().apply_scrollback_budget();
            }
            manager.borrow_mut().update_agents(&agent_catalog);
            let agent = manager.borrow().active_agent();
            update_agent_bar(
                &agent_bar,
                &agent_icon,
                &agent_name,
                &agent_task,
                &agent_dot,
                agent.as_ref(),
            );
            if tabs_button.is_active() {
                tab_sidebar.refresh();
            }
            if files_split.shows_sidebar() {
                if let Some(cwd) = manager.borrow().active_cwd() {
                    if cwd.is_dir() {
                        let changed = last_followed.borrow().as_ref() != Some(&cwd);
                        if changed {
                            *last_followed.borrow_mut() = Some(cwd.clone());
                            if file_panel.follows_cwd() {
                                file_panel.force_follow(&cwd);
                            }
                        } else if file_panel.follows_cwd() {
                            file_panel.follow_if_idle(&cwd);
                        }
                    }
                }
            } else {
                *last_followed.borrow_mut() = None;
            }
            if git_panel.is_open() {
                if let Some(cwd) = manager.borrow().active_cwd() {
                    if cwd.is_dir() && last_git_cwd.borrow().as_ref() != Some(&cwd) {
                        *last_git_cwd.borrow_mut() = Some(cwd.clone());
                        git_panel.open(&cwd);
                    }
                }
            } else {
                *last_git_cwd.borrow_mut() = None;
            }
            let records = manager.borrow().take_history_records();
            if !records.is_empty() {
                let mut index = history_index.borrow_mut();
                let mut persisted = Vec::with_capacity(records.len());
                for (pane, record) in records {
                    persisted.push(termust_store::HistoryRecord {
                        text: record.text.clone(),
                        cwd: record.cwd.clone(),
                        timestamp: record.timestamp,
                        exit_code: record.exit_code,
                        panes: vec![pane],
                    });
                    index.insert(
                        HistoryEntry::new(
                            record.text,
                            record.cwd,
                            record.timestamp,
                            record.exit_code,
                            HistorySource::Session,
                        )
                        .with_pane(pane),
                    );
                }
                drop(index);
                if let Some(path) = history_store.as_deref() {
                    let _ = termust_store::append_history(path, &persisted);
                }
                history.refresh_if_open();
            }
            glib::ControlFlow::Continue
        });
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/panes_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/pane_exit_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/cwd_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/close_confirm_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/history_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/history_ready_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/history_pending_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/paste_image_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/newline_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/tab_title_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/history_capture_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/theme_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/opacity_cost_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/prefs_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/files_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/vertical_tabs_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/viewer_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/async_load_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/filecolumn_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/screenshot_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/markdown_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/resize_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/diffview_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/git_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/git_remote_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/vault_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/agent_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/perf_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/engine_bench.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/flood_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/history_bench.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/i18n_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/hig_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/pointer_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/exit_test.inc.rs");
    }

    // `--no-restore` y los hooks de test no deben pisar la sesión real.
    let read_only =
        no_restore || testing || std::env::var_os("TERMUST_SESSION_NO_RESTORE_TEST").is_some();
    if !read_only {
        let saver = SessionSaver::start(session_path.clone());
        let last_sig: Rc<Cell<Option<u64>>> = Rc::new(Cell::new(None));
        let last_window: Rc<Cell<Option<u64>>> = Rc::new(Cell::new(None));
        let ticks: Rc<Cell<u64>> = Rc::new(Cell::new(0));
        {
            let manager = manager.clone();
            let saver = saver.clone();
            let last_sig = last_sig.clone();
            let last_window = last_window.clone();
            let ticks = ticks.clone();
            let window = window.clone();
            glib::timeout_add_local(Duration::from_secs(1), move || {
                if let Ok(manager) = manager.try_borrow() {
                    let window_sig = (window.width() as u64)
                        ^ ((window.height() as u64) << 20)
                        ^ ((window.is_maximized() as u64) << 40)
                        ^ ((window.is_fullscreen() as u64) << 41);
                    let tick = ticks.get().wrapping_add(1);
                    ticks.set(tick);
                    let dirty = manager.take_dirty();
                    let window_changed = last_window.get() != Some(window_sig);
                    // Red de seguridad cada 10 s por si alguna mutación no
                    // marcó dirty; en el resto de ticks no se firma nada.
                    let mut signature = None;
                    let signature_changed = tick.is_multiple_of(10) && {
                        let current = manager.signature();
                        signature = Some(current);
                        last_sig.get().is_some_and(|last| last != current)
                    };
                    if dirty || window_changed || signature_changed {
                        last_window.set(Some(window_sig));
                        last_sig.set(Some(signature.unwrap_or_else(|| manager.signature())));
                        saver.schedule(manager.snapshot());
                    }
                }
                glib::ControlFlow::Continue
            });
        }
        {
            let manager = manager.clone();
            let path = session_path.clone();
            window.connect_close_request(move |_| {
                if let Ok(manager) = manager.try_borrow() {
                    let snapshot = manager.snapshot();
                    if let Err(e) = termust_store::save_snapshot(&path, &snapshot) {
                        eprintln!("termust: no se pudo guardar la sesión: {e}");
                    }
                }
                glib::Propagation::Proceed
            });
        }
    }

    if let Some(text) = notice.take() {
        let toast = toast_overlay.clone();
        glib::idle_add_local_once(move || {
            toast.add_toast(libadwaita::Toast::new(&text));
        });
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/session_seed.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/session_verify.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/session_corrupt_test.inc.rs");
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/session_no_restore_test.inc.rs");
    }

    window.present();
    // Maximizar después de presentar: antes de mapear, algunos compositores
    // ignoran el pedido y la ventana restaurada queda sin maximizar.
    work_area::install(window.upcast_ref());
    if maximized {
        window.maximize();
    }

    #[cfg(feature = "test-hooks")]
    {
        include!("test_hooks/workarea_test.inc.rs");
    }

    window
}

fn initial_tabs() -> usize {
    std::env::var("TERMUST_TABS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1)
        .clamp(1, 64)
}
