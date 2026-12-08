use crate::terminal::Size;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

/// Callback que despierta al consumidor cuando el PTY encola un evento.
pub type WakeFn = Arc<dyn Fn() + Send + Sync>;

/// Hueco donde la UI instala su callback después de crear la vista. El hub
/// puede emitir eventos antes de que la vista exista: esos eventos quedan en
/// la cola y la UI los drena al instalarse.
#[derive(Clone, Default)]
pub struct WakeSlot(Arc<Mutex<Option<WakeFn>>>);

impl WakeSlot {
    pub fn set(&self, wake: WakeFn) {
        if let Ok(mut slot) = self.0.lock() {
            *slot = Some(wake);
        }
    }

    pub fn wake(&self) {
        let wake = self.0.lock().ok().and_then(|slot| slot.clone());
        if let Some(wake) = wake {
            wake();
        }
    }
}

#[derive(Clone, Debug)]
pub struct SpawnSpec {
    pub argv: Vec<OsString>,
    pub cwd: Option<PathBuf>,
    pub env: Vec<(OsString, OsString)>,
    pub size: Size,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PtyEvent {
    Output(Vec<u8>),
    Exited(Option<i32>),
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyError {
    Spawn(String),
    Io(String),
}

impl std::fmt::Display for PtyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PtyError::Spawn(e) => write!(f, "spawn failed: {e}"),
            PtyError::Io(e) => write!(f, "io failed: {e}"),
        }
    }
}

impl std::error::Error for PtyError {}

pub trait PtySession: Send {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<()>;
    fn resize(&mut self, size: Size) -> std::io::Result<()>;
    fn kill(&mut self) -> std::io::Result<()>;
    fn pid(&self) -> u32;

    /// ¿Hay un proceso en foreground distinto del shell? (FR-1.4)
    fn has_foreground_job(&self) -> bool {
        false
    }

    /// argv del proceso en foreground, si se puede leer en el host.
    fn foreground_command(&self) -> Option<String> {
        None
    }
}

pub struct PtyHandle {
    pub session: Box<dyn PtySession>,
    pub events: Receiver<PtyEvent>,
    pub wake: WakeSlot,
}

pub trait PtySpawner: Send + Sync {
    fn spawn(&self, spec: SpawnSpec) -> Result<PtyHandle, PtyError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn wake_slot_calls_the_registered_callback() {
        let slot = WakeSlot::default();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        slot.set(Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        }));
        slot.wake();
        slot.wake();
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn wake_slot_without_callback_is_a_noop() {
        WakeSlot::default().wake();
    }
}
