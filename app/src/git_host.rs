//! Runner de git que ejecuta el binario del host (Flatpak) o el local.

use std::path::Path;
use termust_git_local::{run_limited_command, GitError, GitRunner, LimitedOutput};

use crate::i18n;

pub(crate) struct HostGitRunner;

impl GitRunner for HostGitRunner {
    fn run(
        &self,
        cwd: &Path,
        args: &[std::ffi::OsString],
    ) -> Result<std::process::Output, GitError> {
        termust_host_exec::host_command("git", args, Some(cwd))
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .map_err(|error| {
                GitError::Io(i18n::tr_args(
                    "could not run git: {error}",
                    &[("error", &error.to_string())],
                ))
            })
    }

    fn run_limited(
        &self,
        cwd: &Path,
        args: &[std::ffi::OsString],
        max_bytes: usize,
    ) -> Result<LimitedOutput, GitError> {
        let mut command = termust_host_exec::host_command("git", args, Some(cwd));
        command.env("GIT_TERMINAL_PROMPT", "0");
        run_limited_command(command, max_bytes).map_err(|error| {
            GitError::Io(i18n::tr_args(
                "could not run git: {error}",
                &[("error", &error.to_string())],
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::path::Path;
    use termust_git_local::GitRunner;

    #[test]
    fn host_runner_runs_git() {
        let runner = HostGitRunner;
        let args = [OsString::from("--version")];
        let output = runner.run(Path::new("."), &args).expect("git disponible");
        assert!(output.status.success());
    }

    #[test]
    fn host_runner_limits_git_output() {
        let runner = HostGitRunner;
        let args = [OsString::from("--version")];
        let output = runner
            .run_limited(Path::new("."), &args, 1024)
            .expect("git disponible");
        assert!(output.status.success());
        assert!(!output.truncated);
        assert!(output.stdout.starts_with(b"git version"));
    }
}
