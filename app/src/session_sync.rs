use std::path::PathBuf;
use std::sync::mpsc;

#[derive(Clone)]
pub(crate) struct SessionSaver {
    tx: mpsc::Sender<termust_store::SessionSnapshot>,
}

impl SessionSaver {
    pub(crate) fn start(path: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("termust-session".into())
            .spawn(move || {
                for snapshot in rx {
                    if let Err(e) = termust_store::save_snapshot(&path, &snapshot) {
                        eprintln!("termust: no se pudo guardar la sesión: {e}");
                    }
                }
            });
        Self { tx }
    }

    pub(crate) fn schedule(&self, snapshot: termust_store::SessionSnapshot) {
        let _ = self.tx.send(snapshot);
    }
}
