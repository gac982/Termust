#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_GIT_REMOTE_TEST").is_some() {
    let git_panel = git_panel.clone();
    let app = app.clone();
    let step = Rc::new(Cell::new(0usize));
    let fixture = std::env::var_os("TERMUST_GIT_DIR").map(PathBuf::from);
    let bare = std::env::var_os("TERMUST_GIT_BARE").map(PathBuf::from);
    let mut failed = false;
    glib::timeout_add_local(Duration::from_millis(700), move || {
        let mut check = |label: &str, ok: bool| {
            eprintln!(
                "termust-git-remote: {label} {}",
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
                check("un remoto", git_panel.remotes_count() == 1);
                check(
                    "origin presente",
                    git_panel.remote_names().iter().any(|name| name == "origin"),
                );
                check(
                    "agregar remoto válido",
                    git_panel.add_remote_for_test("test", "https://example.com/r.git"),
                );
                check(
                    "rechaza ext::",
                    !git_panel.add_remote_for_test("bad", "ext::sh -c whoami"),
                );
            }
            2 => {
                check("dos remotos", git_panel.remotes_count() == 2);
                check("quitar remoto", git_panel.remove_remote_for_test("test"));
            }
            3 => {
                check("un remoto tras quitar", git_panel.remotes_count() == 1);
                git_panel.push_now_for_test();
            }
            4 => {
                match git_panel.push_result() {
                    Some(Ok(message)) => check(&format!("push ok: {message}"), true),
                    Some(Err(error)) => check(&format!("push falló: {error}"), false),
                    None => check("push sin resultado", false),
                }
                if let Some(bare) = &bare {
                    let output = termust_host_exec::host_command(
                        "git",
                        &[
                            std::ffi::OsString::from(format!("--git-dir={}", bare.display())),
                            std::ffi::OsString::from("rev-parse"),
                            std::ffi::OsString::from("main"),
                        ],
                        None,
                    )
                    .output();
                    check(
                        "commit en el repo bare",
                        output
                            .map(|output| output.status.success())
                            .unwrap_or(false),
                    );
                }
                git_panel.close();
                eprintln!("termust-git-remote: {}", if failed { "FAIL" } else { "ok" });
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
