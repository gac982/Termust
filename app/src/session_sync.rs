use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

type Ack = mpsc::SyncSender<()>;

#[derive(Clone)]
pub(crate) struct SessionSaver {
    tx: mpsc::Sender<(termust_store::SessionSnapshot, Option<Ack>)>,
}

impl SessionSaver {
    pub(crate) fn start(path: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel::<(termust_store::SessionSnapshot, Option<Ack>)>();
        let _ = std::thread::Builder::new()
            .name("termust-session".into())
            .spawn(move || {
                for (snapshot, ack) in rx {
                    if let Err(e) = termust_store::save_snapshot(&path, &snapshot) {
                        eprintln!("termust: no se pudo guardar la sesión: {e}");
                    }
                    if let Some(ack) = ack {
                        let _ = ack.send(());
                    }
                }
            });
        Self { tx }
    }

    pub(crate) fn schedule(&self, snapshot: termust_store::SessionSnapshot) {
        let _ = self.tx.send((snapshot, None));
    }

    /// Guarda el snapshot final y espera a que el hilo lo escriba. Se usa al
    /// cerrar la ventana para que no compita con un guardado periódico viejo.
    pub(crate) fn flush(&self, snapshot: termust_store::SessionSnapshot) {
        let (ack_tx, ack_rx) = mpsc::sync_channel(1);
        if self.tx.send((snapshot, Some(ack_tx))).is_err() {
            return;
        }
        let _ = ack_rx.recv_timeout(Duration::from_secs(2));
    }
}
