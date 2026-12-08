#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_GIT_TEST").is_some() {
    let git_panel = git_panel.clone();
    let app = app.clone();
    let step = Rc::new(Cell::new(0usize));
    let fixture = std::env::var_os("TERMUST_GIT_DIR").map(PathBuf::from);
    let mut failed = false;
    glib::timeout_add_local(Duration::from_millis(700), move || {
        let mut check = |label: &str, ok: bool| {
            eprintln!(
                "termust-git-test: {label} {}",
                if ok { "ok" } else { "FAIL" }
            );
            failed |= !ok;
        };
        let current = step.get();
        step.set(current + 1);
        match current {
            0 => {
                if let Some(dir) = &fixture {
                    git_panel.open(dir);
                } else {
                    check("TERMUST_GIT_DIR definido", false);
                }
            }
            1 => {
                check("panel abierto", git_panel.is_open());
                check(
                    "repo descubierto",
                    fixture
                        .as_ref()
                        .and_then(|dir| std::fs::canonicalize(dir).ok())
                        .zip(
                            git_panel
                                .repo_path()
                                .and_then(|p| std::fs::canonicalize(p).ok()),
                        )
                        .map(|(a, b)| a == b)
                        .unwrap_or(false),
                );
                check("rama main", git_panel.branch() == "main");
                check("seis cambios", git_panel.file_count() == 6);
                check("modificado", git_panel.has_file("mod.txt"));
                check("sin preparar", git_panel.has_file("nuevo.txt"));
                check(
                    "rename",
                    git_panel.kind_of("renombrado.txt")
                        == Some(termust_git_local::ChangeKind::Renamed),
                );
                check("unicode", git_panel.has_file("ñandú file.txt"));
                check("select binario", git_panel.select_path("bin.dat"));
            }
            2 => {
                check("diff binario", git_panel.diff_is_binary());
                check("select grande", git_panel.select_path("big.txt"));
                git_panel.set_staged_view(true);
            }
            3 => {
                check("diff cap 5k", git_panel.diff_truncated());
                git_panel.load_full_diff_now();
            }
            4 => {
                check(
                    "cargar más",
                    !git_panel.diff_truncated() && git_panel.diff_line_count() > 5_000,
                );
                git_panel.set_staged_view(false);
                check("select mod", git_panel.select_path("mod.txt"));
                git_panel.stage_selected_now();
            }
            5 => {
                check(
                    "stage aplicado",
                    git_panel.index_status_of("mod.txt") == Some('M'),
                );
                git_panel.unstage_selected_now();
            }
            6 => {
                check(
                    "unstage aplicado",
                    git_panel.index_status_of("mod.txt") == Some('.'),
                );
                check("select mod", git_panel.select_path("mod.txt"));
                git_panel.stage_selected_now();
            }
            7 => {
                check(
                    "stage previo al commit",
                    git_panel.index_status_of("mod.txt") == Some('M'),
                );
                git_panel.set_message("test: commit desde Termust", "");
                git_panel.commit_now();
            }
            8 => {
                check(
                    "commit aplicado",
                    !git_panel.has_file("mod.txt") && !git_panel.has_file("big.txt"),
                );
                check("sin preparar sigue", git_panel.has_file("nuevo.txt"));
                check("rama tras commit", git_panel.branch() == "main");
                git_panel.close();
                check("panel cerrado", !git_panel.is_open());
                eprintln!("termust-git-test: {}", if failed { "FAIL" } else { "ok" });
                if failed {
                    std::process::exit(1);
                }
                app.quit();
                return glib::ControlFlow::Break;
            }
            _ => {}
        }
        glib::ControlFlow::Continue
    });
}
