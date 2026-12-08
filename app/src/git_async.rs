//! Recepción de resultados de hilos en el hilo principal de GTK.

use gtk::glib;
use gtk4 as gtk;
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;

type Callback = Box<dyn FnOnce(Box<dyn Any>)>;

thread_local! {
    /// Callbacks que deben ejecutarse en el hilo GTK. El invoke del hilo de
    /// espera solo lleva el id y el valor (Send); el callback con Rc/Weak se
    /// queda en este registro local.
    static CALLBACKS: RefCell<HashMap<u64, Callback>> = RefCell::new(HashMap::new());
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Espera el primer resultado de `rx` en un hilo y lo aplica en el hilo GTK
/// cuando llega. No hay polling ni timers.
pub(crate) fn listen<W: 'static, T: Send + 'static>(
    weak: Weak<W>,
    rx: mpsc::Receiver<T>,
    apply: impl Fn(&Rc<W>, T) + 'static,
) -> u64 {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    CALLBACKS.with(|callbacks| {
        callbacks.borrow_mut().insert(
            id,
            Box::new(move |value: Box<dyn Any>| {
                let Ok(value) = value.downcast::<T>() else {
                    return;
                };
                if let Some(owner) = weak.upgrade() {
                    apply(&owner, *value);
                }
            }),
        );
    });

    let _ = std::thread::Builder::new()
        .name("termust-bg-wait".into())
        .spawn(move || match rx.recv() {
            Ok(value) => {
                glib::MainContext::default().invoke(move || {
                    let callback = CALLBACKS.with(|callbacks| callbacks.borrow_mut().remove(&id));
                    if let Some(callback) = callback {
                        callback(Box::new(value));
                    }
                });
            }
            Err(_) => {
                glib::MainContext::default().invoke(move || {
                    CALLBACKS.with(|callbacks| {
                        callbacks.borrow_mut().remove(&id);
                    });
                });
            }
        });
    id
}

/// Cancela un callback pendiente (por ejemplo, al abrir otro archivo).
pub(crate) fn cancel(id: u64) {
    CALLBACKS.with(|callbacks| {
        callbacks.borrow_mut().remove(&id);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    #[test]
    fn listen_applies_on_the_main_context_without_polling() {
        let context = glib::MainContext::default();
        let owner = Rc::new(Cell::new(None::<i32>));
        let weak = Rc::downgrade(&owner);
        let (tx, rx) = mpsc::channel();
        let _id = listen(weak, rx, |owner, value| owner.set(Some(value)));
        tx.send(42).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while owner.get().is_none() && Instant::now() < deadline {
            context.iteration(true);
        }
        assert_eq!(owner.get(), Some(42));
    }
}
