use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use termust_core::pty::{PtyEvent, PtySpawner, SpawnSpec};
use termust_core::terminal::Size;
use termust_pty_unix::UnixPtySpawner;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("termust-it-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_shell(
    shell: &str,
    extra_env: Vec<(OsString, OsString)>,
    home: &Path,
    shim: &Path,
) -> String {
    run_shell_at(shell, extra_env, home, shim, home)
}

fn run_shell_at(
    shell: &str,
    extra_env: Vec<(OsString, OsString)>,
    home: &Path,
    shim: &Path,
    cwd: &Path,
) -> String {
    let si = termust_host_exec::materialize_in(shim).unwrap();
    let cmd = termust_host_exec::shell_command(Path::new(shell), &si, false, None, None);
    let mut env = cmd.env;
    env.push((OsString::from("HOME"), home.as_os_str().to_owned()));
    env.extend(extra_env);

    let spawner = UnixPtySpawner::new().unwrap();
    let mut handle = spawner
        .spawn(SpawnSpec {
            argv: cmd.argv,
            cwd: Some(cwd.to_path_buf()),
            env,
            size: Size::new(80, 24),
        })
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(6);
    let mut out = Vec::new();
    let mut last_write = Instant::now() - Duration::from_secs(1);
    while Instant::now() < deadline {
        if last_write.elapsed() >= Duration::from_millis(500) {
            handle
                .session
                .write(b"echo TERMUST_IT_$((40+2))\n")
                .unwrap();
            last_write = Instant::now();
        }
        match handle.events.recv_timeout(Duration::from_millis(100)) {
            Ok(PtyEvent::Output(b)) => {
                out.extend_from_slice(&b);
                if String::from_utf8_lossy(&out).contains("TERMUST_IT_42") {
                    break;
                }
            }
            Ok(_) => {}
            Err(_) => {}
        }
    }
    let _ = handle.session.kill();
    String::from_utf8_lossy(&out).into_owned()
}

fn run_shell_commands(
    shell: &str,
    extra_env: Vec<(OsString, OsString)>,
    home: &Path,
    shim: &Path,
    commands: &[&str],
    marker: &str,
) -> String {
    let si = termust_host_exec::materialize_in(shim).unwrap();
    let cmd = termust_host_exec::shell_command(Path::new(shell), &si, false, None, None);
    let mut env = cmd.env;
    env.push((OsString::from("HOME"), home.as_os_str().to_owned()));
    env.extend(extra_env);

    let spawner = UnixPtySpawner::new().unwrap();
    let mut handle = spawner
        .spawn(SpawnSpec {
            argv: cmd.argv,
            cwd: Some(home.to_path_buf()),
            env,
            size: Size::new(80, 24),
        })
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(8);
    let mut out = Vec::new();
    let mut next = 0;
    let mut last_send = Instant::now();
    while Instant::now() < deadline {
        if next < commands.len() && last_send.elapsed() >= Duration::from_millis(600) {
            let mut line = commands[next].as_bytes().to_vec();
            line.push(b'\n');
            handle.session.write(&line).unwrap();
            next += 1;
            last_send = Instant::now();
        }
        match handle.events.recv_timeout(Duration::from_millis(100)) {
            Ok(PtyEvent::Output(bytes)) => {
                out.extend_from_slice(&bytes);
                if next >= commands.len() && String::from_utf8_lossy(&out).contains(marker) {
                    break;
                }
            }
            Ok(_) => {}
            Err(_) => {}
        }
    }
    let _ = handle.session.kill();
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn zsh_preserves_zdotdir_after_loading_user_rc() {
    if !Path::new("/usr/bin/zsh").exists() {
        return;
    }
    let root = temp_dir("zsh-zdotdir");
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(".zshrc"), "# user rc\n").unwrap();
    let out = run_shell_commands(
        "/usr/bin/zsh",
        vec![(
            OsString::from("TERMUST_ORIGINAL_ZDOTDIR"),
            home.as_os_str().to_owned(),
        )],
        &home,
        &root.join("si"),
        &["echo \"ZDOTDIR_IS=${ZDOTDIR-}\""],
        "ZDOTDIR_IS=/",
    );
    let expected = format!("ZDOTDIR_IS={}", home.display());
    assert!(out.contains(&expected), "ZDOTDIR no se preservó: {out:?}");
    assert!(
        !out.contains("ZDOTDIR_IS=\r"),
        "ZDOTDIR quedó vacío: {out:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn bash_ignorespace_still_emits_command_executed() {
    if !Path::new("/usr/bin/bash").exists() {
        return;
    }
    let root = temp_dir("bash-ignorespace");
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let out = run_shell_commands(
        "/usr/bin/bash",
        vec![(OsString::from("HISTCONTROL"), OsString::from("ignorespace"))],
        &home,
        &root.join("si"),
        &[" echo IGNORED_$((40+2))", "echo VISIBLE_$((40+2))"],
        "VISIBLE_42",
    );
    assert!(
        out.contains("\x1b]633;E;echo VISIBLE_$((40+2))"),
        "falta 633;E del comando visible: {out:?}"
    );
    assert!(
        !out.contains("\x1b]633;E; echo IGNORED_"),
        "el comando ignorado se envió al historial: {out:?}"
    );
    assert!(
        out.matches("\x1b]133;C").count() >= 2,
        "133;C no se emitió para todos los comandos: {out:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn zsh_hist_ignore_space_still_emits_command_executed() {
    if !Path::new("/usr/bin/zsh").exists() {
        return;
    }
    let root = temp_dir("zsh-ignorespace");
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(".zshrc"), "setopt hist_ignore_space\n").unwrap();
    let out = run_shell_commands(
        "/usr/bin/zsh",
        vec![(
            OsString::from("TERMUST_ORIGINAL_ZDOTDIR"),
            home.as_os_str().to_owned(),
        )],
        &home,
        &root.join("si"),
        &[" echo IGNORED_$((40+2))", "echo VISIBLE_$((40+2))"],
        "VISIBLE_42",
    );
    assert!(
        out.contains("\x1b]633;E;echo VISIBLE_$((40+2))"),
        "falta 633;E del comando visible: {out:?}"
    );
    assert!(
        !out.contains("\x1b]633;E; echo IGNORED_"),
        "el comando ignorado se envió al historial: {out:?}"
    );
    assert!(
        out.matches("\x1b]133;C").count() >= 2,
        "133;C no se emitió para todos los comandos: {out:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn shells_escape_percent_in_osc7_cwd() {
    for shell in ["/usr/bin/bash", "/usr/bin/zsh"] {
        if !Path::new(shell).exists() {
            continue;
        }
        let root = temp_dir(&format!("percent-{}", shell.rsplit('/').next().unwrap()));
        let home = root.join("home");
        let dir = root.join("a%20b");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        let extra = if shell.ends_with("zsh") {
            vec![(
                OsString::from("TERMUST_ORIGINAL_ZDOTDIR"),
                home.as_os_str().to_owned(),
            )]
        } else {
            Vec::new()
        };
        let out = run_shell_at(shell, extra, &home, &root.join("si"), &dir);
        assert!(
            out.contains("a%2520b"),
            "shell {shell}: el '%' no se codificó: {out:?}"
        );
        assert!(
            !out.contains("a%20b%25"),
            "shell {shell}: se agregó un '%25' al final: {out:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn bash_emits_osc7_and_osc133() {
    if !Path::new("/usr/bin/bash").exists() {
        return;
    }
    let root = temp_dir("bash");
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let out = run_shell("/usr/bin/bash", Vec::new(), &home, &root.join("si"));
    assert!(out.contains("TERMUST_IT_42"), "output: {out:?}");
    assert!(out.contains("\x1b]7;file://"), "missing OSC 7: {out:?}");
    assert!(out.contains("\x1b]133;"), "missing OSC 133: {out:?}");
    assert!(
        out.contains("\x1b]133;B"),
        "missing prompt-end mark: {out:?}"
    );
    assert!(
        out.contains("\x1b]633;E;"),
        "missing command payload: {out:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn zsh_emits_osc7_and_osc133_without_recursion() {
    if !Path::new("/usr/bin/zsh").exists() {
        return;
    }
    let root = temp_dir("zsh");
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let out = run_shell(
        "/usr/bin/zsh",
        vec![(
            OsString::from("TERMUST_ORIGINAL_ZDOTDIR"),
            home.as_os_str().to_owned(),
        )],
        &home,
        &root.join("si"),
    );
    assert!(out.contains("TERMUST_IT_42"), "output: {out:?}");
    assert!(out.contains("\x1b]7;file://"), "missing OSC 7: {out:?}");
    assert!(out.contains("\x1b]133;"), "missing OSC 133: {out:?}");
    assert!(
        out.contains("\x1b]133;B"),
        "missing prompt-end mark: {out:?}"
    );
    assert!(
        out.contains("\x1b]633;E;"),
        "missing command payload: {out:?}"
    );
    assert!(out.contains("\x1b]633;V;"), "missing keymap mark: {out:?}");
    assert!(
        !out.contains("recursion limit"),
        "zsh shim recursed: {out:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
