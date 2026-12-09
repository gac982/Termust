//! Aloja el PTY del shell en el host cuando Termust corre como Flatpak.
//!
//! El PTY del sandbox queda solo como transporte: este helper pone el terminal
//! de entrada en modo raw (para que `Ctrl+C` llegue como byte en vez de generar
//! una señal en el sandbox), crea el PTY real en el host, pone al shell como
//! líder de sesión de ese PTY y retransmite bytes en ambos sentidos. Además
//! copia el tamaño cada 150 ms, porque el `SIGWINCH` del PTY de transporte no
//! llega al host.
//!
//! Se invoca como: `termust-host-pty <shell> [args...]`.

use std::collections::VecDeque;
use std::ffi::CString;
use std::io;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const RELAY_BUFFER: usize = 1024 * 1024;

/// Restaura los atributos del terminal de transporte al salir.
struct TermiosGuard {
    fd: i32,
    original: libc::termios,
    active: bool,
}

impl TermiosGuard {
    fn set_raw(fd: i32) -> Option<Self> {
        unsafe {
            let mut original: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(fd, &mut original) != 0 {
                return None;
            }
            let mut raw = original;
            libc::cfmakeraw(&mut raw);
            if libc::tcsetattr(fd, libc::TCSANOW, &raw) != 0 {
                return None;
            }
            Some(Self {
                fd,
                original,
                active: true,
            })
        }
    }

    fn restore(&mut self) {
        if self.active {
            unsafe {
                libc::tcsetattr(self.fd, libc::TCSANOW, &self.original);
            }
            self.active = false;
        }
    }
}

impl Drop for TermiosGuard {
    fn drop(&mut self) {
        self.restore();
    }
}

fn log_path() -> Option<&'static Path> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| std::env::var_os("TERMUST_HOST_PTY_LOG").map(PathBuf::from))
        .as_deref()
}

/// Solo formatea el mensaje si hay un log configurado.
fn debug_with(path: Option<&Path>, msg: impl FnOnce() -> String) {
    let Some(path) = path else {
        return;
    };
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{}", msg());
    }
}

macro_rules! debug {
    ($($arg:tt)*) => {
        debug_with(log_path(), || format!($($arg)*))
    };
}

fn main() {
    debug!("start");
    let mut raw = std::env::args_os().skip(1);
    let first = raw.next();
    let args: Vec<std::ffi::OsString> = match first {
        Some(arg) if arg == "--" => raw.collect(),
        Some(arg) => std::iter::once(arg).chain(raw).collect(),
        None => Vec::new(),
    };
    let argv: Vec<CString> = args
        .iter()
        .filter_map(|a| CString::new(a.as_bytes()).ok())
        .collect();
    if argv.is_empty() {
        eprintln!("termust-host-pty: falta el comando a ejecutar");
        std::process::exit(2);
    }

    let mut termios = TermiosGuard::set_raw(0);

    let (master, slave) = match open_pty() {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("termust-host-pty: no se pudo abrir el PTY: {e}");
            std::process::exit(1);
        }
    };

    if let Some(ws) = get_winsize(0) {
        set_winsize(master, &ws);
    }

    let mut ptrs: Vec<*const libc::c_char> = argv.iter().map(|a| a.as_ptr()).collect();
    ptrs.push(std::ptr::null());

    debug!("outer_ws={:?}", get_winsize(0));
    let pid = unsafe { libc::fork() };
    debug!("fork pid={pid}");
    if pid < 0 {
        eprintln!("termust-host-pty: fork: {}", io::Error::last_os_error());
        std::process::exit(1);
    }

    if pid == 0 {
        unsafe {
            libc::close(master);
            if libc::setsid() < 0 {
                child_fail("setsid");
            }
            if libc::ioctl(slave, libc::TIOCSCTTY, 0) < 0 {
                child_fail("TIOCSCTTY");
            }
            libc::dup2(slave, 0);
            libc::dup2(slave, 1);
            libc::dup2(slave, 2);
            if slave > 2 {
                libc::close(slave);
            }
            libc::execvp(argv[0].as_ptr(), ptrs.as_ptr());
            child_fail("execvp");
        }
    }

    unsafe {
        libc::close(slave);
    }

    let code = relay(pid, master);
    if let Some(t) = termios.as_mut() {
        t.restore();
    }
    std::process::exit(code);
}

unsafe fn child_fail(what: &str) -> ! {
    // Después de fork() no se puede asignar memoria ni usar format!.
    let prefix = b"termust-host-pty: ";
    let suffix = b" failed\n";
    libc::write(2, prefix.as_ptr().cast(), prefix.len());
    libc::write(2, what.as_ptr().cast(), what.len());
    libc::write(2, suffix.as_ptr().cast(), suffix.len());
    libc::_exit(127);
}

fn open_pty() -> io::Result<(i32, i32)> {
    unsafe {
        let master = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
        if master < 0 {
            return Err(io::Error::last_os_error());
        }
        if libc::grantpt(master) != 0 || libc::unlockpt(master) != 0 {
            let err = io::Error::last_os_error();
            libc::close(master);
            return Err(err);
        }
        let mut name = [0 as libc::c_char; 128];
        if libc::ptsname_r(master, name.as_mut_ptr(), name.len()) != 0 {
            let err = io::Error::last_os_error();
            libc::close(master);
            return Err(err);
        }
        let slave = libc::open(
            name.as_ptr(),
            libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC,
        );
        if slave < 0 {
            let err = io::Error::last_os_error();
            libc::close(master);
            return Err(err);
        }
        set_cloexec(master);
        set_cloexec(slave);
        Ok((master, slave))
    }
}

fn set_cloexec(fd: i32) {
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFD);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC);
        }
    }
}

fn get_winsize(fd: i32) -> Option<libc::winsize> {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_row > 0 && ws.ws_col > 0 {
            Some(ws)
        } else {
            None
        }
    }
}

fn set_winsize(fd: i32, ws: &libc::winsize) {
    unsafe {
        libc::ioctl(fd, libc::TIOCSWINSZ, ws);
    }
}

fn set_nonblocking(fd: i32) {
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
}

fn flush_fd(fd: i32, queue: &mut VecDeque<u8>) {
    while !queue.is_empty() {
        let data = queue.make_contiguous();
        let len = unsafe { libc::write(fd, data.as_ptr().cast(), data.len()) };
        if len > 0 {
            queue.drain(..len as usize);
            continue;
        }
        if len == 0 {
            break;
        }
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::Interrupted {
            continue;
        }
        break;
    }
}

fn flush_fd_timeout(fd: i32, queue: &mut VecDeque<u8>, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while !queue.is_empty() && Instant::now() < deadline {
        flush_fd(fd, queue);
        if queue.is_empty() {
            break;
        }
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLOUT,
            revents: 0,
        };
        unsafe {
            libc::poll(&mut pfd, 1, 50);
        }
    }
}

fn relay(pid: libc::pid_t, master: i32) -> i32 {
    // Ningún fd puede bloquear al helper: el sandbox puede dejar de leer o
    // escribir y el relay debe seguir atendiendo el otro sentido.
    set_nonblocking(0);
    set_nonblocking(1);
    set_nonblocking(master);
    let mut buf = [0u8; 65536];
    let mut to_master: VecDeque<u8> = VecDeque::new();
    let mut to_stdout: VecDeque<u8> = VecDeque::new();
    let mut last_ws = get_winsize(0);
    let mut status: i32 = 0;
    let mut reaped = false;
    let mut stdin_open = true;
    let mut master_open = true;

    loop {
        let waited = unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
        if waited == pid {
            reaped = true;
            break;
        }
        if waited < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ECHILD) {
            reaped = true;
            break;
        }

        let stdin_events = if stdin_open && to_master.len() < RELAY_BUFFER {
            libc::POLLIN
        } else {
            0
        };
        let master_events = (if master_open && to_stdout.len() < RELAY_BUFFER {
            libc::POLLIN
        } else {
            0
        }) | (if to_master.is_empty() {
            0
        } else {
            libc::POLLOUT
        });
        let stdout_events = if to_stdout.is_empty() {
            0
        } else {
            libc::POLLOUT
        };
        let mut fds = [
            libc::pollfd {
                fd: 0,
                events: stdin_events,
                revents: 0,
            },
            libc::pollfd {
                fd: master,
                events: master_events,
                revents: 0,
            },
            libc::pollfd {
                fd: 1,
                events: stdout_events,
                revents: 0,
            },
        ];
        let n = unsafe { libc::poll(fds.as_mut_ptr(), 3, 150) };
        debug!(
            "poll n={n} in={} master={} out={}",
            fds[0].revents, fds[1].revents, fds[2].revents
        );
        if n < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            break;
        }

        if fds[0].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 {
            loop {
                let len = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
                debug!("stdin read len={len}");
                if len > 0 {
                    to_master.extend(&buf[..len as usize]);
                    if to_master.len() >= RELAY_BUFFER {
                        break;
                    }
                    continue;
                }
                if len == 0 {
                    stdin_open = false;
                    break;
                }
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                if error.kind() == io::ErrorKind::WouldBlock {
                    break;
                }
                stdin_open = false;
                break;
            }
            flush_fd(master, &mut to_master);
            if !stdin_open {
                break;
            }
        }

        if fds[1].revents & libc::POLLOUT != 0 {
            flush_fd(master, &mut to_master);
        }

        if fds[1].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            loop {
                let len = unsafe { libc::read(master, buf.as_mut_ptr().cast(), buf.len()) };
                if len > 0 {
                    to_stdout.extend(&buf[..len as usize]);
                    if to_stdout.len() >= RELAY_BUFFER {
                        break;
                    }
                    continue;
                }
                if len == 0 {
                    master_open = false;
                    break;
                }
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                if error.kind() == io::ErrorKind::WouldBlock {
                    break;
                }
                master_open = false;
                break;
            }
            flush_fd(1, &mut to_stdout);
            if !master_open {
                break;
            }
        }

        if fds[2].revents & libc::POLLOUT != 0 {
            flush_fd(1, &mut to_stdout);
        }
        if fds[2].revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 {
            break;
        }

        if let Some(ws) = get_winsize(0) {
            let changed = last_ws
                .as_ref()
                .map(|last| last.ws_row != ws.ws_row || last.ws_col != ws.ws_col)
                .unwrap_or(true);
            if changed {
                set_winsize(master, &ws);
                last_ws = Some(ws);
            }
        }
    }

    drain_nonblocking(master, &mut to_stdout);
    // Cerrar el master primero: el kernel manda SIGHUP al foreground pgrp
    // (btop, sleep, etc.) aunque no sea hijo directo del shell.
    unsafe {
        libc::close(master);
    }
    flush_fd_timeout(1, &mut to_stdout, Duration::from_millis(500));
    if !reaped {
        stop_child(pid, &mut status);
    }
    exit_code(status)
}

/// Termina el shell con una espera acotada: HUP al grupo, luego TERM y KILL.
fn stop_child(pid: libc::pid_t, status: &mut libc::c_int) {
    unsafe {
        libc::kill(-pid, libc::SIGHUP);
        libc::kill(pid, libc::SIGHUP);
    }
    if wait_bounded(pid, status, Duration::from_millis(1200)) {
        return;
    }
    unsafe {
        libc::kill(-pid, libc::SIGTERM);
        libc::kill(pid, libc::SIGTERM);
    }
    if wait_bounded(pid, status, Duration::from_millis(600)) {
        return;
    }
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
        libc::kill(pid, libc::SIGKILL);
        libc::waitpid(pid, status, 0);
    }
}

fn wait_bounded(pid: libc::pid_t, status: &mut libc::c_int, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        let result = unsafe { libc::waitpid(pid, status, libc::WNOHANG) };
        if result == pid || result < 0 {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn drain_nonblocking(master: i32, to_stdout: &mut VecDeque<u8>) {
    let mut buf = [0u8; 8192];
    loop {
        let len = unsafe { libc::read(master, buf.as_mut_ptr().cast(), buf.len()) };
        if len > 0 {
            to_stdout.extend(&buf[..len as usize]);
            continue;
        }
        if len < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
        }
        break;
    }
}

fn exit_code(status: i32) -> i32 {
    if libc::WIFEXITED(status) {
        libc::WEXITSTATUS(status)
    } else if libc::WIFSIGNALED(status) {
        128 + libc::WTERMSIG(status)
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_does_not_build_the_message_without_a_log() {
        debug_with(None, || panic!("no debe formatearse"));
    }

    #[test]
    fn debug_appends_the_message_when_a_log_is_configured() {
        let path = std::env::temp_dir().join(format!(
            "termust-host-pty-log-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        debug_with(Some(&path), || "hola".to_string());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "hola\n");
        let _ = std::fs::remove_file(path);
    }
}
