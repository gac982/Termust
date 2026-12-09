//! PTY Unix con un solo hilo IO (`mio`) para todos los paneles.

use mio::unix::SourceFd;
use mio::{Events, Interest, Poll, Token, Waker};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::Arc;
use termust_core::pty::{
    PtyError, PtyEvent, PtyHandle, PtySession, PtySpawner, SpawnSpec, WakeSlot,
};
use termust_core::terminal::Size;

const WAKE_TOKEN: Token = Token(0);
const READ_BUF: usize = 65536;
const EVENT_QUEUE: usize = 64;
/// Tope de bytes en cola hacia el consumidor antes de dejar de leer el PTY.
const MAX_PENDING_OUT: usize = 4 * 1024 * 1024;

enum HubCmd {
    Add {
        id: u64,
        file: File,
        child: Child,
        tx: SyncSender<PtyEvent>,
        wake: WakeSlot,
    },
    Write {
        id: u64,
        bytes: Vec<u8>,
    },
    Resize {
        id: u64,
        size: Size,
    },
    Kill {
        id: u64,
    },
}

struct Entry {
    file: File,
    child: Child,
    tx: SyncSender<PtyEvent>,
    wake: WakeSlot,
    /// Salida leída del PTY que el consumidor todavía no aceptó.
    pending_out: VecDeque<Vec<u8>>,
    pending_bytes: usize,
    /// Escrituras parciales al PTY (fd no bloqueante).
    pending_write: VecDeque<u8>,
    /// READABLE registrado (se apaga bajo backpressure).
    reading: bool,
    /// El fd está registrado en el poll. Tras deregister hay que usar
    /// `register`, no `reregister` (epoll devuelve ENOENT).
    registered: bool,
}

pub struct UnixPtySpawner {
    tx: Sender<HubCmd>,
    waker: Arc<Waker>,
    next: AtomicU64,
}

impl UnixPtySpawner {
    pub fn new() -> Result<Self, PtyError> {
        let poll = Poll::new().map_err(|e| PtyError::Io(e.to_string()))?;
        let waker = Arc::new(
            Waker::new(poll.registry(), WAKE_TOKEN).map_err(|e| PtyError::Io(e.to_string()))?,
        );
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("termust-pty-io".into())
            .spawn(move || hub_loop(poll, rx))
            .map_err(|e| PtyError::Spawn(e.to_string()))?;
        Ok(Self {
            tx,
            waker,
            next: AtomicU64::new(1),
        })
    }
}

impl PtySpawner for UnixPtySpawner {
    fn spawn(&self, spec: SpawnSpec) -> Result<PtyHandle, PtyError> {
        if spec.argv.is_empty() {
            return Err(PtyError::Spawn("empty argv".into()));
        }
        if spec.size.cols == 0 || spec.size.rows == 0 {
            return Err(PtyError::Spawn("invalid size".into()));
        }

        let ws = libc::winsize {
            ws_row: spec.size.rows as u16,
            ws_col: spec.size.cols as u16,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // O_CLOEXEC atómico: un fork concurrente de otra pestaña no puede
        // heredar este master.
        let master = unsafe { libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC) };
        if master < 0 {
            return Err(PtyError::Io(std::io::Error::last_os_error().to_string()));
        }
        let setup = unsafe {
            if libc::grantpt(master) != 0 || libc::unlockpt(master) != 0 {
                Err(std::io::Error::last_os_error())
            } else {
                let mut name = [0 as libc::c_char; 128];
                if libc::ptsname_r(master, name.as_mut_ptr(), name.len()) != 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    let slave = libc::open(
                        name.as_ptr(),
                        libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC,
                    );
                    if slave < 0 {
                        Err(std::io::Error::last_os_error())
                    } else {
                        libc::ioctl(master, libc::TIOCSWINSZ, &ws);
                        let flags = libc::fcntl(master, libc::F_GETFL);
                        if flags >= 0 {
                            libc::fcntl(master, libc::F_SETFL, flags | libc::O_NONBLOCK);
                        }
                        Ok(slave)
                    }
                }
            }
        };
        let slave = match setup {
            Ok(slave) => slave,
            Err(e) => {
                unsafe {
                    libc::close(master);
                }
                return Err(PtyError::Io(e.to_string()));
            }
        };
        let query_fd = unsafe { libc::fcntl(master, libc::F_DUPFD_CLOEXEC, 0) };
        if query_fd >= 0 {
            unsafe {
                let flags = libc::fcntl(query_fd, libc::F_GETFD);
                if flags >= 0 {
                    libc::fcntl(query_fd, libc::F_SETFD, flags | libc::FD_CLOEXEC);
                }
            }
        }
        let master_file = unsafe { File::from_raw_fd(master) };
        let slave_file = unsafe { File::from_raw_fd(slave) };

        let mut cmd = Command::new(&spec.argv[0]);
        cmd.args(&spec.argv[1..]);
        if let Some(cwd) = &spec.cwd {
            cmd.current_dir(cwd);
        }
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        cmd.stdin(Stdio::from(
            slave_file
                .try_clone()
                .map_err(|e| PtyError::Io(e.to_string()))?,
        ));
        cmd.stdout(Stdio::from(
            slave_file
                .try_clone()
                .map_err(|e| PtyError::Io(e.to_string()))?,
        ));
        cmd.stderr(Stdio::from(slave_file));

        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::ioctl(0, libc::TIOCSCTTY, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }

        let child = cmd.spawn().map_err(|e| PtyError::Spawn(e.to_string()))?;
        let pid = child.id();
        let (tx, rx) = sync_channel(EVENT_QUEUE);
        let wake = WakeSlot::default();
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.tx
            .send(HubCmd::Add {
                id,
                file: master_file,
                child,
                tx,
                wake: wake.clone(),
            })
            .map_err(|_| PtyError::Io("pty hub stopped".into()))?;
        let _ = self.waker.wake();

        Ok(PtyHandle {
            session: Box::new(UnixPtySession {
                id,
                tx: self.tx.clone(),
                pid,
                query_fd,
                waker: Arc::clone(&self.waker),
            }),
            events: rx,
            wake,
        })
    }
}

struct UnixPtySession {
    id: u64,
    tx: Sender<HubCmd>,
    pid: u32,
    query_fd: i32,
    waker: Arc<Waker>,
}

impl PtySession for UnixPtySession {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        let sent = self
            .tx
            .send(HubCmd::Write {
                id: self.id,
                bytes: bytes.to_vec(),
            })
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "pty hub stopped"));
        let _ = self.waker.wake();
        sent
    }

    fn resize(&mut self, size: Size) -> std::io::Result<()> {
        let sent = self
            .tx
            .send(HubCmd::Resize { id: self.id, size })
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "pty hub stopped"));
        let _ = self.waker.wake();
        sent
    }

    fn kill(&mut self) -> std::io::Result<()> {
        let sent = self
            .tx
            .send(HubCmd::Kill { id: self.id })
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "pty hub stopped"));
        let _ = self.waker.wake();
        sent
    }

    fn pid(&self) -> u32 {
        self.pid
    }

    fn has_foreground_job(&self) -> bool {
        if self.query_fd < 0 {
            return false;
        }
        let fg = unsafe { libc::tcgetpgrp(self.query_fd) };
        fg > 0 && fg != self.pid as i32
    }

    fn foreground_command(&self) -> Option<String> {
        if self.query_fd < 0 {
            return None;
        }
        let pgid = unsafe { libc::tcgetpgrp(self.query_fd) };
        if pgid <= 0 || pgid == self.pid as i32 {
            return None;
        }
        let bytes = std::fs::read(format!("/proc/{pgid}/cmdline")).ok()?;
        if bytes.is_empty() {
            return None;
        }
        let args: Vec<String> = bytes
            .split(|byte| *byte == 0)
            .filter(|part| !part.is_empty())
            .map(|part| String::from_utf8_lossy(part).to_string())
            .collect();
        if args.is_empty() {
            None
        } else {
            Some(args.join(" "))
        }
    }
}

impl Drop for UnixPtySession {
    fn drop(&mut self) {
        let _ = self.tx.send(HubCmd::Kill { id: self.id });
        let _ = self.waker.wake();
        if self.query_fd >= 0 {
            unsafe {
                libc::close(self.query_fd);
            }
        }
    }
}

fn hub_loop(mut poll: Poll, rx: Receiver<HubCmd>) {
    let mut events = Events::with_capacity(1024);
    let mut entries: HashMap<usize, Entry> = HashMap::new();

    loop {
        let pending = entries.values().any(|entry| !entry.pending_out.is_empty());
        let timeout = if pending {
            std::time::Duration::from_millis(20)
        } else {
            std::time::Duration::from_millis(500)
        };
        if let Err(e) = poll.poll(&mut events, Some(timeout)) {
            if e.kind() != std::io::ErrorKind::Interrupted {
                eprintln!("termust-pty: poll error: {e}");
                return;
            }
        }

        let mut disconnected = false;
        loop {
            match rx.try_recv() {
                Ok(cmd) => {
                    if !handle_cmd(&mut poll, &mut entries, cmd) {
                        return;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }

        for ev in &events {
            if ev.token() == WAKE_TOKEN {
                continue;
            }
            let token = ev.token().0;
            if !entries.contains_key(&token) {
                continue;
            }
            if ev.is_readable() || ev.is_read_closed() || ev.is_error() {
                read_entry(&mut poll, &mut entries, token);
            }
            if ev.is_writable() {
                flush_write(&mut poll, &mut entries, token);
            }
        }

        let tokens: Vec<usize> = entries.keys().copied().collect();
        for token in tokens {
            drain_out(&mut poll, &mut entries, token);
        }
        reap_exited(&mut poll, &mut entries);

        if disconnected {
            // El spawner y sus handles se soltaron: terminar los PTY y el hilo.
            let ids: Vec<usize> = entries.keys().copied().collect();
            for id in ids {
                close_entry(&mut poll, &mut entries, id, true, None);
            }
            return;
        }
    }
}

fn reap_exited(poll: &mut Poll, entries: &mut HashMap<usize, Entry>) {
    let mut done = Vec::new();
    for (id, entry) in entries.iter_mut() {
        match entry.child.try_wait() {
            Ok(Some(status)) => done.push((*id, status.code())),
            Ok(None) => {}
            Err(_) => done.push((*id, None)),
        }
    }
    for (id, code) in done {
        close_entry(poll, entries, id, false, Some(code));
    }
}

/// Ajusta READABLE/WRITABLE según el estado del panel.
fn set_interest(poll: &mut Poll, entry: &mut Entry, token: usize) {
    let write = !entry.pending_write.is_empty();
    let fd = entry.file.as_raw_fd();
    let mut source = SourceFd(&fd);
    if !entry.reading && !write {
        if entry.registered {
            let _ = poll.registry().deregister(&mut source);
            entry.registered = false;
        }
        return;
    }
    let interest = match (entry.reading, write) {
        (true, false) => Interest::READABLE,
        (false, true) => Interest::WRITABLE,
        (true, true) => Interest::READABLE | Interest::WRITABLE,
        (false, false) => unreachable!(),
    };
    let result = if entry.registered {
        poll.registry()
            .reregister(&mut source, Token(token), interest)
    } else {
        poll.registry()
            .register(&mut source, Token(token), interest)
    };
    match result {
        Ok(()) => entry.registered = true,
        Err(error) if entry.registered => {
            // Si el fd ya no estaba registrado (p. ej. tras un deregister),
            // reregister devuelve ENOENT. Reintentar register evita dejar el
            // PTY congelado para siempre.
            match poll
                .registry()
                .register(&mut source, Token(token), interest)
            {
                Ok(()) => entry.registered = true,
                Err(retry) => {
                    eprintln!("termust-pty: set_interest failed: {error}; retry: {retry}")
                }
            }
        }
        Err(error) => eprintln!("termust-pty: set_interest failed: {error}"),
    }
}

/// Vacía la cola de escritura sin bloquear el hub.
fn flush_write(poll: &mut Poll, entries: &mut HashMap<usize, Entry>, token: usize) {
    let Some(entry) = entries.get_mut(&token) else {
        return;
    };
    while !entry.pending_write.is_empty() {
        let written = {
            let (front, _) = entry.pending_write.as_slices();
            entry.file.write(front)
        };
        match written {
            Ok(0) => break,
            Ok(n) => {
                entry.pending_write.drain(..n);
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::Interrupted =>
            {
                break;
            }
            Err(e) => {
                entry.pending_write.clear();
                let _ = entry.tx.try_send(PtyEvent::Error(e.to_string()));
                entry.wake.wake();
                break;
            }
        }
    }
    set_interest(poll, entry, token);
}

/// Reintenta entregar salida al consumidor y reanuda la lectura si drenó.
fn drain_out(poll: &mut Poll, entries: &mut HashMap<usize, Entry>, token: usize) {
    let (reopen, disconnected) = {
        let Some(entry) = entries.get_mut(&token) else {
            return;
        };
        let mut disconnected = false;
        let mut sent = false;
        while let Some(chunk) = entry.pending_out.pop_front() {
            let len = chunk.len();
            match entry.tx.try_send(PtyEvent::Output(chunk)) {
                Ok(()) => {
                    entry.pending_bytes = entry.pending_bytes.saturating_sub(len);
                    sent = true;
                }
                Err(std::sync::mpsc::TrySendError::Full(PtyEvent::Output(chunk))) => {
                    entry.pending_out.push_front(chunk);
                    break;
                }
                Err(std::sync::mpsc::TrySendError::Full(_)) => break,
                Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if sent {
            entry.wake.wake();
        }
        let reopen = !entry.reading && entry.pending_bytes < MAX_PENDING_OUT / 2;
        if reopen {
            entry.reading = true;
            set_interest(poll, entry, token);
        }
        (reopen, disconnected)
    };
    if reopen {
        read_entry(poll, entries, token);
    }
    if disconnected {
        close_entry(poll, entries, token, true, None);
    }
}

/// Envía un evento sin bloquear el hilo del hub. Si la cola está llena, un
/// hilo corto espera a que el consumidor drene; el hub sigue atendiendo el
/// resto de los PTY.
fn send_event(tx: &SyncSender<PtyEvent>, wake: &WakeSlot, event: PtyEvent) {
    match tx.try_send(event) {
        Ok(()) => wake.wake(),
        Err(std::sync::mpsc::TrySendError::Full(event)) => {
            let tx = tx.clone();
            let wake = wake.clone();
            let _ = std::thread::Builder::new()
                .name("termust-pty-event".into())
                .spawn(move || {
                    let _ = tx.send(event);
                    wake.wake();
                });
        }
        Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {}
    }
}

/// Devuelve false si el hub debe terminar.
fn handle_cmd(poll: &mut Poll, entries: &mut HashMap<usize, Entry>, cmd: HubCmd) -> bool {
    match cmd {
        HubCmd::Add {
            id,
            file,
            child,
            tx,
            wake,
        } => {
            let token = Token(id as usize);
            let fd = file.as_raw_fd();
            let mut source = SourceFd(&fd);
            if poll
                .registry()
                .register(&mut source, token, Interest::READABLE)
                .is_ok()
            {
                entries.insert(
                    id as usize,
                    Entry {
                        file,
                        child,
                        tx,
                        wake,
                        pending_out: VecDeque::new(),
                        pending_bytes: 0,
                        pending_write: VecDeque::new(),
                        reading: true,
                        registered: true,
                    },
                );
                // Drain output/EOF that may have arrived before registration.
                read_entry(poll, entries, id as usize);
            } else {
                let _ = tx.send(PtyEvent::Error("register failed".into()));
                wake.wake();
            }
        }
        HubCmd::Write { id, bytes } => {
            let token = id as usize;
            if let Some(e) = entries.get_mut(&token) {
                e.pending_write.extend(bytes);
            }
            flush_write(poll, entries, token);
        }
        HubCmd::Resize { id, size } => {
            if let Some(e) = entries.get(&(id as usize)) {
                set_winsize(e.file.as_raw_fd(), size);
            }
        }
        HubCmd::Kill { id } => {
            close_entry(poll, entries, id as usize, true, None);
        }
    }
    true
}

fn read_entry(poll: &mut Poll, entries: &mut HashMap<usize, Entry>, token: usize) {
    let mut buf = [0u8; READ_BUF];
    let mut chunks: Vec<Vec<u8>> = Vec::new();
    let mut close: Option<bool> = None;
    let mut error: Option<String> = None;

    {
        let Some(entry) = entries.get_mut(&token) else {
            return;
        };
        if !entry.reading {
            return;
        }
        // Drain until WouldBlock: mio es edge-triggered y un EOF puede venir
        // en el mismo evento que los datos; si no se drena, se pierde el HUP.
        for _ in 0..16 {
            match entry.file.read(&mut buf) {
                Ok(0) => {
                    close = Some(false);
                    break;
                }
                Ok(n) => chunks.push(buf[..n].to_vec()),
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::Interrupted =>
                {
                    break;
                }
                Err(e) if e.raw_os_error() == Some(libc::EIO) => {
                    close = Some(false);
                    break;
                }
                Err(e) => {
                    error = Some(e.to_string());
                    close = Some(true);
                    break;
                }
            }
        }
    }

    let mut sent = false;
    for chunk in chunks {
        let Some(entry) = entries.get_mut(&token) else {
            break;
        };
        // Si ya hay salida pendiente, encolar detrás para no reordenar el
        // stream. Nunca descartar los chunks ya leídos del PTY.
        if !entry.pending_out.is_empty() {
            entry.pending_bytes += chunk.len();
            entry.pending_out.push_back(chunk);
            continue;
        }
        match entry.tx.try_send(PtyEvent::Output(chunk)) {
            Ok(()) => {
                sent = true;
            }
            Err(std::sync::mpsc::TrySendError::Full(PtyEvent::Output(chunk))) => {
                entry.pending_bytes += chunk.len();
                entry.pending_out.push_back(chunk);
                // Consumidor lento: dejar de leer este PTY (backpressure).
                entry.reading = false;
            }
            Err(std::sync::mpsc::TrySendError::Full(_)) => {
                entry.reading = false;
            }
            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                close = Some(true);
                break;
            }
        }
    }

    if let Some(entry) = entries.get_mut(&token) {
        if sent {
            entry.wake.wake();
        }
        if entry.pending_bytes >= MAX_PENDING_OUT {
            entry.reading = false;
        }
        set_interest(poll, entry, token);
    }
    if let Some(msg) = error {
        if let Some(e) = entries.get(&token) {
            send_event(&e.tx, &e.wake, PtyEvent::Error(msg));
        }
    }

    if let Some(kill) = close {
        close_entry(poll, entries, token, kill, None);
    }
}

fn close_entry(
    poll: &mut Poll,
    entries: &mut HashMap<usize, Entry>,
    token: usize,
    kill: bool,
    known: Option<Option<i32>>,
) {
    let Some(mut entry) = entries.remove(&token) else {
        return;
    };
    let fd = entry.file.as_raw_fd();
    let mut source = SourceFd(&fd);
    let _ = poll.registry().deregister(&mut source);
    if kill {
        let _ = entry.child.kill();
    }
    // Drenar la salida que quedó en el buffer del PTY antes de cerrar el fd.
    // Se agrega a pending_out para conservar el orden: lo que ya está en la
    // cola del consumidor salió antes que esto.
    let mut buf = [0u8; READ_BUF];
    loop {
        match entry.file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => entry.pending_out.push_back(buf[..n].to_vec()),
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::Interrupted =>
            {
                break;
            }
            Err(_) => break,
        }
    }
    match known {
        Some(code) => {
            if entry.pending_out.is_empty() {
                send_event(&entry.tx, &entry.wake, PtyEvent::Exited(code));
            } else {
                // La cola puede estar llena; entregar en un hilo corto para
                // no bloquear el hub y no perder los bytes pendientes.
                let pending = entry.pending_out;
                let tx = entry.tx.clone();
                let wake = entry.wake.clone();
                let _ = std::thread::Builder::new()
                    .name("termust-pty-flush".into())
                    .spawn(move || {
                        for chunk in pending {
                            if tx.send(PtyEvent::Output(chunk)).is_err() {
                                return;
                            }
                        }
                        let _ = tx.send(PtyEvent::Exited(code));
                        wake.wake();
                    });
            }
        }
        None => {
            // No bloquear el hub esperando al hijo: se cosecha en un hilo
            // corto y el consumidor recibe la salida pendiente y Exited.
            let mut child = entry.child;
            let pending = entry.pending_out;
            let tx = entry.tx.clone();
            let wake = entry.wake.clone();
            let _ = std::thread::Builder::new()
                .name("termust-pty-reap".into())
                .spawn(move || {
                    let code = child.wait().ok().and_then(|status| status.code());
                    for chunk in pending {
                        if tx.send(PtyEvent::Output(chunk)).is_err() {
                            return;
                        }
                    }
                    let _ = tx.send(PtyEvent::Exited(code));
                    wake.wake();
                });
        }
    }
}

fn set_winsize(fd: RawFd, size: Size) {
    let ws = libc::winsize {
        ws_row: size.rows as u16,
        ws_col: size.cols as u16,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    unsafe {
        libc::ioctl(fd, libc::TIOCSWINSZ, &ws);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::time::{Duration, Instant};

    /// Los tests de backpressure inundan la CPU/PTY; serializarlos evita
    /// timeouts espurios cuando el resto de los tests corre en paralelo.
    static HEAVY_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn spec(argv: &[&str]) -> SpawnSpec {
        SpawnSpec {
            argv: argv.iter().map(OsString::from).collect(),
            cwd: None,
            env: Vec::new(),
            size: Size::new(80, 24),
        }
    }

    fn collect(handle: &mut PtyHandle, until_exit: bool) -> (String, Option<i32>) {
        let mut out = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match handle.events.recv_timeout(left) {
                Ok(PtyEvent::Output(bytes)) => out.extend_from_slice(&bytes),
                Ok(PtyEvent::Exited(code)) => return (String::from_utf8_lossy(&out).into(), code),
                Ok(PtyEvent::Error(e)) => panic!("pty error: {e}"),
                Err(_) => panic!("timeout waiting for pty; exit_only={until_exit}"),
            }
        }
    }

    #[test]
    fn output_wakes_the_registered_consumer() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner
            .spawn(spec(&["/bin/sh", "-c", "printf hola"]))
            .unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        handle.wake.set(Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        }));
        let (out, code) = collect(&mut handle, true);
        assert!(out.contains("hola"), "output: {out:?}");
        assert_eq!(code, Some(0));
        assert!(
            calls.load(Ordering::Relaxed) > 0,
            "el hub no despertó al consumidor"
        );
    }

    #[test]
    fn echo_output_and_exit_code() {
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner.spawn(spec(&["/bin/echo", "hello"])).unwrap();
        let (out, code) = collect(&mut handle, true);
        assert!(out.contains("hello"), "output: {out:?}");
        assert_eq!(code, Some(0));
    }

    #[test]
    fn write_reaches_child() {
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner.spawn(spec(&["/bin/cat"])).unwrap();
        handle.session.write(b"ping\n").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut out = Vec::new();
        while Instant::now() < deadline {
            match handle.events.recv_timeout(Duration::from_millis(200)) {
                Ok(PtyEvent::Output(b)) => {
                    out.extend_from_slice(&b);
                    if String::from_utf8_lossy(&out).contains("ping") {
                        break;
                    }
                }
                Ok(_) => {}
                Err(_) => {}
            }
        }
        assert!(String::from_utf8_lossy(&out).contains("ping"));
        handle.session.kill().unwrap();
    }

    #[test]
    fn large_paste_is_not_truncated() {
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner
            .spawn(spec(&["/bin/sh", "-c", "stty raw -echo; cat"]))
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let payload = vec![b'x'; 256 * 1024];
        handle.session.write(&payload).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut out = Vec::new();
        while out.len() < payload.len() && Instant::now() < deadline {
            match handle.events.recv_timeout(Duration::from_millis(200)) {
                Ok(PtyEvent::Output(bytes)) => out.extend_from_slice(&bytes),
                Ok(PtyEvent::Error(e)) => panic!("pty error: {e}"),
                Ok(_) => {}
                Err(_) => {}
            }
        }
        assert_eq!(
            out.len(),
            payload.len(),
            "paste truncado: {} de {} bytes",
            out.len(),
            payload.len()
        );
        assert!(out.iter().all(|byte| *byte == b'x'));
        let _ = handle.session.kill();
    }

    #[test]
    fn a_stalled_consumer_does_not_freeze_other_ptys() {
        let _guard = HEAVY_TEST_LOCK
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let spawner = UnixPtySpawner::new().unwrap();
        let mut noisy = spawner.spawn(spec(&["/bin/sh", "-c", "yes"])).unwrap();
        // El receptor de `noisy` no se lee: su cola se llena a propósito.
        let mut quiet = spawner
            .spawn(spec(&["/bin/sh", "-c", "stty raw -echo; cat"]))
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        quiet.session.write(b"ping\n").unwrap();
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut out = Vec::new();
        while Instant::now() < deadline {
            match quiet.events.recv_timeout(Duration::from_millis(150)) {
                Ok(PtyEvent::Output(bytes)) => {
                    out.extend_from_slice(&bytes);
                    if out.windows(4).any(|window| window == b"ping") {
                        break;
                    }
                }
                Ok(PtyEvent::Error(e)) => panic!("pty error: {e}"),
                Ok(_) => {}
                Err(_) => {}
            }
        }
        let _ = noisy.session.kill();
        let _ = quiet.session.kill();
        assert!(
            out.windows(4).any(|window| window == b"ping"),
            "el PTY tranquilo quedó congelado por el flood; out={:?}",
            String::from_utf8_lossy(&out)
        );
    }

    #[test]
    fn backpressure_recovers_and_preserves_bytes() {
        let _guard = HEAVY_TEST_LOCK
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner
            .spawn(spec(&[
                "/bin/sh",
                "-c",
                "python3 -c 'import sys; sys.stdout.buffer.write(b\"A\"*4200000); sys.stdout.buffer.write(b\"\\nEND-MARK\\n\")'",
            ]))
            .unwrap();
        // No leer durante 400 ms: se llena la cola de 4 MiB y el hub deja de
        // leer el PTY. Al drenar debe reregistrarse y entregar el resto.
        std::thread::sleep(Duration::from_millis(400));
        let deadline = Instant::now() + Duration::from_secs(60);
        let mut out = Vec::new();
        while Instant::now() < deadline {
            match handle.events.recv_timeout(Duration::from_millis(200)) {
                Ok(PtyEvent::Output(bytes)) => {
                    out.extend_from_slice(&bytes);
                    if out.windows(8).any(|window| window == b"END-MARK") {
                        break;
                    }
                }
                Ok(PtyEvent::Error(e)) => panic!("pty error: {e}"),
                Ok(_) => {}
                Err(_) => {}
            }
        }
        assert!(
            out.windows(8).any(|window| window == b"END-MARK"),
            "el PTY no se recuperó tras backpressure ({} bytes)",
            out.len()
        );
        let marker = out
            .windows(8)
            .position(|window| window == b"END-MARK")
            .expect("END-MARK");
        let a_count = out[..marker].iter().filter(|byte| **byte == b'A').count();
        assert_eq!(
            a_count, 4_200_000,
            "se perdieron o duplicaron bytes: {a_count}"
        );
        let _ = handle.session.kill();
    }

    #[test]
    fn ctrl_c_interrupts_foreground_process() {
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner
            .spawn(spec(&[
                "/bin/sh",
                "-c",
                "trap 'echo GOTINT; exit 0' INT; sleep 30",
            ]))
            .unwrap();
        std::thread::sleep(Duration::from_millis(400));
        handle.session.write(&[3]).unwrap();
        let (out, code) = collect(&mut handle, true);
        assert!(out.contains("GOTINT"), "out={out:?} code={code:?}");
    }

    #[test]
    fn exit_code_propagates() {
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner.spawn(spec(&["/bin/sh", "-c", "exit 7"])).unwrap();
        let (_, code) = collect(&mut handle, true);
        assert_eq!(code, Some(7));
    }

    fn count_ptmx() -> usize {
        std::fs::read_dir("/proc/self/fd")
            .map(|dir| {
                dir.flatten()
                    .filter(|e| {
                        std::fs::read_link(e.path())
                            .map(|p| p.to_string_lossy().contains("ptmx"))
                            .unwrap_or(false)
                    })
                    .count()
            })
            .unwrap_or(0)
    }

    #[test]
    fn child_does_not_inherit_the_master_fd() {
        // El proceso de test puede traer ptmx heredados del entorno; lo que
        // importa es que el master de ESTE spawner no se sume a esa base.
        let baseline = count_ptmx();
        let dir = std::env::temp_dir().join(format!("termust-fds-{}", std::process::id()));
        let file = dir.join("fds.txt");
        let _ = std::fs::create_dir_all(&dir);
        let script = format!("ls -l /proc/self/fd > {} 2>&1", file.display());
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner.spawn(spec(&["/bin/sh", "-c", &script])).unwrap();
        let _ = collect(&mut handle, true);
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        let child = text.matches("ptmx").count();
        assert!(
            child <= baseline,
            "el hijo heredó el master (baseline {baseline}, hijo {child}):\n{text}"
        );
    }

    #[test]
    fn resize_is_accepted() {
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner.spawn(spec(&["/bin/cat"])).unwrap();
        handle.session.resize(Size::new(100, 30)).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        handle.session.kill().unwrap();
    }

    #[test]
    fn detects_foreground_job() {
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner
            .spawn(spec(&["/bin/bash", "--noprofile", "--norc", "-i"]))
            .unwrap();
        std::thread::sleep(Duration::from_millis(400));
        assert!(!handle.session.has_foreground_job());
        handle.session.write(b"sleep 5\n").unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline && !handle.session.has_foreground_job() {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(handle.session.has_foreground_job(), "no detectó sleep");
        handle.session.write(&[3]).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline && handle.session.has_foreground_job() {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(
            !handle.session.has_foreground_job(),
            "Ctrl+C no volvió al shell"
        );
        handle.session.kill().unwrap();
    }

    #[test]
    fn kill_reaps_child() {
        let spawner = UnixPtySpawner::new().unwrap();
        let mut handle = spawner.spawn(spec(&["/bin/cat"])).unwrap();
        handle.session.kill().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match handle.events.recv_timeout(left) {
                Ok(PtyEvent::Exited(_)) => break,
                Ok(_) => {}
                Err(_) => panic!("child was not reaped"),
            }
        }
    }
}
