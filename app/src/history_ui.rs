use std::cell::RefCell;
use std::rc::Rc;

use crate::history;
use crate::i18n;
use crate::tabs::TabManager;

pub(crate) fn open_history(
    manager: &Rc<RefCell<TabManager>>,
    history: &Rc<history::HistoryController>,
    toast: &libadwaita::ToastOverlay,
) {
    let anchor = {
        let Ok(manager) = manager.try_borrow() else {
            return;
        };
        manager.active_view().map(|view| view.widget().clone())
    };
    let Some(anchor) = anchor else {
        return;
    };
    let panes = manager
        .try_borrow()
        .map(|manager| manager.active_tab_panes().into_iter().collect())
        .unwrap_or_default();
    let manager_insert = manager.clone();
    let toast = toast.clone();
    let insert: Rc<dyn Fn(String)> = Rc::new(move |text| {
        let Ok(manager) = manager_insert.try_borrow() else {
            return;
        };
        let Some(view) = manager.active_view() else {
            return;
        };
        let bracketed = view.bracketed_paste();
        match termust_core::history::insertion_payload(&text, bracketed) {
            Ok(bytes) => {
                view.write_input(&bytes);
                view.grab_focus();
            }
            Err(_) => {
                toast.add_toast(libadwaita::Toast::new(&i18n::tr(
                    "The command is multiline and the shell does not support bracketed paste.",
                )));
            }
        }
    });
    history.open_for(&anchor, insert, panes);
}
