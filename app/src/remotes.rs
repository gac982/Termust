//! Integración de remotes y push: keyring, vault y git del host.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use termust_git_remote::{
    map_push_error, parse_remotes, push_args, push_env, remote_add_args, remote_remove_args,
    PushFailure, PushRequest, Remote, Transport,
};
use termust_vault::{MasterKey, Secret, Vault, VaultError};

use crate::i18n;

pub fn vault_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("TERMUST_VAULT_PATH") {
        return Ok(PathBuf::from(path));
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .ok_or_else(|| i18n::tr("HOME is not set"))?;
    Ok(base.join("termust/vault.sqlite"))
}

/// Clave maestra: `TERMUST_VAULT_KEY` (tests/desarrollo), o el Secret Service
/// del host vía `secret-tool` (se crea la clave la primera vez).
pub fn master_key() -> Result<MasterKey, String> {
    if let Ok(hex) = std::env::var("TERMUST_VAULT_KEY") {
        let hex = zeroize::Zeroizing::new(hex);
        return MasterKey::from_hex(&hex).map_err(|error| error.to_string());
    }
    let mut lookup = secret_tool(
        &["lookup", "service", "termust", "account", "vault-master"],
        None,
    )?;
    let stdout = zeroize::Zeroizing::new(std::mem::take(&mut lookup.stdout));
    let stderr = String::from_utf8_lossy(&lookup.stderr);
    // `secret-tool` sale con 1, sin stdout ni stderr, cuando no hay clave.
    // Cualquier otro fallo (keyring bloqueado, sin D-Bus, valor corrupto) NO
    // debe regenerar la clave: eso dejaría el vault existente ilegible.
    let missing = lookup.status.code() == Some(1) && stderr.trim().is_empty() && stdout.is_empty();
    if !lookup.status.success() && !missing {
        return Err(i18n::tr(
            "Could not read the vault key from the keyring; not regenerating it",
        ));
    }
    if !missing {
        let value = zeroize::Zeroizing::new(String::from_utf8_lossy(&stdout).trim().to_string());
        if value.len() != 64 {
            return Err(i18n::tr(
                "Could not read the vault key from the keyring; not regenerating it",
            ));
        }
        return MasterKey::from_hex(&value).map_err(|error| error.to_string());
    }
    let key = MasterKey::generate().map_err(|error| error.to_string())?;
    let hex = zeroize::Zeroizing::new(key.to_hex());
    let stored = secret_tool(
        &[
            "store",
            "--label=Termust vault master",
            "service",
            "termust",
            "account",
            "vault-master",
        ],
        Some(hex.as_bytes()),
    )?;
    if !stored.status.success() {
        return Err(i18n::tr("Could not store the new vault key in the keyring"));
    }
    Ok(key)
}

fn secret_tool(args: &[&str], stdin: Option<&[u8]>) -> Result<Output, String> {
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut command = termust_host_exec::host_command("secret-tool", &args, None);
    if stdin.is_some() {
        command.stdin(Stdio::piped());
    }
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| {
        i18n::tr_args(
            "Could not access the keyring: {error}",
            &[("error", &error.to_string())],
        )
    })?;
    if let Some(bytes) = stdin {
        if let Some(mut input) = child.stdin.take() {
            input.write_all(bytes).map_err(|error| {
                i18n::tr_args(
                    "Could not save the key: {error}",
                    &[("error", &error.to_string())],
                )
            })?;
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|error| i18n::tr_args("keyring: {error}", &[("error", &error.to_string())]))?;
    Ok(output)
}

pub fn open_vault() -> Result<Vault, String> {
    let key = master_key()?;
    Vault::open(&vault_path()?, key).map_err(|error| error.to_string())
}

pub fn load_credentials(origin: &str) -> Result<Option<(String, Secret)>, String> {
    let vault = open_vault()?;
    match vault.get(origin) {
        Ok(credential) => Ok(Some((credential.username, credential.secret))),
        Err(VaultError::Missing) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub fn save_credentials(origin: &str, username: &str, secret: &[u8]) -> Result<(), String> {
    let mut vault = open_vault()?;
    vault
        .put(origin, username, secret)
        .map_err(|error| error.to_string())
}

pub fn list_remotes(cwd: &Path) -> Result<Vec<Remote>, String> {
    let output = run_git(cwd, &["remote", "-v"])?;
    Ok(parse_remotes(&String::from_utf8_lossy(&output.stdout)))
}

pub fn add_remote(cwd: &Path, name: &str, url: &str) -> Result<(), String> {
    let args = remote_add_args(name, url).map_err(|error| error.to_string())?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    run_git(cwd, &args)?;
    Ok(())
}

pub fn remove_remote(cwd: &Path, name: &str) -> Result<(), String> {
    let args = remote_remove_args(name).map_err(|error| error.to_string())?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    run_git(cwd, &args)?;
    Ok(())
}

fn run_git(cwd: &Path, args: &[&str]) -> Result<Output, String> {
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let env = [(OsString::from("GIT_TERMINAL_PROMPT"), OsString::from("0"))];
    let output = termust_host_exec::host_command_with_env("git", &args, Some(cwd), &env)
        .output()
        .map_err(|error| {
            i18n::tr_args(
                "could not run git: {error}",
                &[("error", &error.to_string())],
            )
        })?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(output)
}

/// Push de una rama. Devuelve un mensaje de éxito o un error accionable.
pub fn push(
    cwd: &Path,
    remote: &str,
    refspec: &str,
    transport: Transport,
    credentials: Option<(String, Secret)>,
) -> Result<String, String> {
    let request = PushRequest {
        remote: remote.to_string(),
        refspec: refspec.to_string(),
        set_upstream: true,
    };
    let args = push_args(&request, transport).map_err(|error| error.to_string())?;
    let args: Vec<OsString> = args.into_iter().map(OsString::from).collect();

    if transport == Transport::Ssh {
        let env = push_env(Transport::Ssh, None, None, None);
        let output = termust_host_exec::host_command_with_env("git", &args, Some(cwd), &env)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| {
                i18n::tr_args(
                    "could not run git: {error}",
                    &[("error", &error.to_string())],
                )
            })?;
        return finish_push(output);
    }

    let Some((username, secret)) = credentials else {
        return Err(i18n::tr("Missing HTTPS credentials for this origin"));
    };
    let password = zeroize::Zeroizing::new(
        secret
            .as_str()
            .map_err(|error| error.to_string())?
            .to_string(),
    );

    let (script, guard) = askpass_files()?;
    let env = push_env(
        Transport::Https,
        Some(&script),
        Some(&guard.user),
        Some(&guard.pass),
    );
    let child = match termust_host_exec::host_command_with_env("git", &args, Some(cwd), &env)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            return Err(i18n::tr_args(
                "could not run git: {error}",
                &[("error", &error.to_string())],
            ));
        }
    };
    let done = Arc::new(AtomicBool::new(false));
    let user_writer = guard.user.clone();
    let pass_writer = guard.pass.clone();
    let writer_done = done.clone();
    let writer = std::thread::spawn(move || {
        write_fifo(&user_writer, username.as_bytes(), &writer_done)?;
        write_fifo(&pass_writer, password.as_bytes(), &writer_done)
    });
    let output = match child.wait_with_output() {
        Ok(output) => output,
        Err(error) => {
            done.store(true, Ordering::Release);
            let _ = writer.join();
            return Err(i18n::tr_args(
                "git push: {error}",
                &[("error", &error.to_string())],
            ));
        }
    };
    done.store(true, Ordering::Release);
    let fifo_result = writer.join().unwrap_or(Err(i18n::tr("askpass failed")));
    // El error real de git (rechazo, auth, host key) es el accionable; el
    // del FIFO es secundario. Si git terminó bien, no hay nada que reportar.
    let push_result = finish_push(output);
    match push_result {
        Ok(message) => {
            let _ = fifo_result;
            Ok(message)
        }
        Err(error) => {
            let _ = fifo_result;
            Err(error)
        }
    }
}

fn finish_push(output: Output) -> Result<String, String> {
    if output.status.success() {
        return Ok(i18n::tr("Push completed"));
    }
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let failure = map_push_error(&stderr);
    if failure == PushFailure::Other(String::new()) {
        return Err(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }
    Err(failure.message())
}

fn state_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .ok_or_else(|| i18n::tr("HOME is not set"))?;
    let dir = base.join("termust/git");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;
    Ok(dir)
}

const ASKPASS: &str = r#"#!/bin/sh
case "$1" in
  *sername*) cat "$TERMUST_ASKPASS_USER_FIFO" ;;
  *) cat "$TERMUST_ASKPASS_PASS_FIFO" ;;
esac
"#;

struct FifoGuard {
    user: PathBuf,
    pass: PathBuf,
}

impl Drop for FifoGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.user);
        let _ = std::fs::remove_file(&self.pass);
    }
}

fn askpass_files() -> Result<(PathBuf, FifoGuard), String> {
    askpass_files_in(&state_dir()?)
}

fn askpass_files_in(dir: &Path) -> Result<(PathBuf, FifoGuard), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;

    let script = dir.join("askpass.sh");
    if std::fs::read_to_string(&script).ok().as_deref() != Some(ASKPASS) {
        let id = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let tmp = dir.join(format!("askpass-{id}.tmp"));
        std::fs::write(&tmp, ASKPASS).map_err(|error| error.to_string())?;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o700))
            .map_err(|error| error.to_string())?;
        std::fs::rename(&tmp, &script).map_err(|error| error.to_string())?;
    }

    let id = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let guard = FifoGuard {
        user: dir.join(format!("user-{id}.fifo")),
        pass: dir.join(format!("pass-{id}.fifo")),
    };
    make_fifo(&guard.user)?;
    make_fifo(&guard.pass)?;
    Ok((script, guard))
}

fn make_fifo(path: &Path) -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let c_path = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|_| i18n::tr("invalid FIFO path"))?;
    // SAFETY: c_path es un CString válido y vive durante la llamada.
    let result = unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) };
    if result != 0 {
        return Err(i18n::tr_args(
            "could not create the FIFO: {error}",
            &[("error", &std::io::Error::last_os_error().to_string())],
        ));
    }
    Ok(())
}

fn write_fifo(path: &Path, data: &[u8], done: &AtomicBool) -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let c_path = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|_| i18n::tr("invalid FIFO path"))?;
    let mut fd = -1;
    for _ in 0..500 {
        if done.load(Ordering::Acquire) {
            return Ok(());
        }
        // SAFETY: c_path es válido; O_NONBLOCK evita bloquear si git aún no
        // abrió el FIFO para lectura.
        fd = unsafe {
            libc::open(
                c_path.as_ptr(),
                libc::O_WRONLY | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if fd >= 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if fd < 0 {
        return Err(i18n::tr("git did not request credentials in time"));
    }
    let mut written = 0;
    while written < data.len() {
        if done.load(Ordering::Acquire) {
            // SAFETY: fd es válido y no se usa después.
            unsafe { libc::close(fd) };
            return Ok(());
        }
        // SAFETY: fd es válido y data/written están dentro del buffer.
        let result =
            unsafe { libc::write(fd, data[written..].as_ptr().cast(), data.len() - written) };
        if result > 0 {
            written += result as usize;
            continue;
        }
        let error = std::io::Error::last_os_error();
        if matches!(error.raw_os_error(), Some(libc::EINTR | libc::EAGAIN)) {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        // SAFETY: fd se cierra abajo; un fallo de escritura termina el loop.
        unsafe { libc::close(fd) };
        return Err(i18n::tr("could not write the credential to the FIFO"));
    }
    // SAFETY: fd fue abierto arriba y no se usa después.
    unsafe { libc::close(fd) };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_push_rejects_non_utf8_secret_before_spawning_git() {
        let secret = Secret::new(vec![0xff, 0xfe]);
        let result = push(
            Path::new("."),
            "origin",
            "main",
            Transport::Https,
            Some(("user".into(), secret)),
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("UTF-8"));
    }

    #[test]
    fn askpass_fifos_deliver_without_secret_in_argv() {
        let dir = std::env::temp_dir().join(format!(
            "termust-askpass-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let (script, guard) = askpass_files_in(&dir).expect("askpass");
        let user_writer = guard.user.clone();
        let pass_writer = guard.pass.clone();
        let done = Arc::new(AtomicBool::new(false));
        let writer_done = done.clone();
        let writer = std::thread::spawn(move || {
            write_fifo(&user_writer, b"alice", &writer_done).unwrap();
            write_fifo(&pass_writer, b"TOKEN-SECRETO", &writer_done).unwrap();
        });
        let user_fifo_2 = guard.user.clone();
        let pass_fifo_2 = guard.pass.clone();
        let script_2 = script.clone();
        let password = std::thread::spawn(move || {
            std::process::Command::new("sh")
                .arg(&script_2)
                .arg("Password for 'https://example.com': ")
                .env("TERMUST_ASKPASS_USER_FIFO", &user_fifo_2)
                .env("TERMUST_ASKPASS_PASS_FIFO", &pass_fifo_2)
                .output()
                .expect("askpass password")
        });
        let output = std::process::Command::new("sh")
            .arg(&script)
            .arg("Username for 'https://example.com': ")
            .env("TERMUST_ASKPASS_USER_FIFO", &guard.user)
            .env("TERMUST_ASKPASS_PASS_FIFO", &guard.pass)
            .output()
            .expect("askpass user");
        let password = password.join().unwrap();
        writer.join().unwrap();
        assert!(output.status.success());
        assert!(password.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "alice");
        assert_eq!(
            String::from_utf8_lossy(&password.stdout).trim(),
            "TOKEN-SECRETO"
        );
        // El secreto llega a git por stdout del helper, nunca por argv/env.
        assert!(!script.to_string_lossy().contains("TOKEN-SECRETO"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
