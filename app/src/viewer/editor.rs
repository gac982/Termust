use super::*;

enum EditorError {
    Missing,
    Invalid(String),
    Spawn(String),
}

impl Viewer {
    pub(super) fn open_in_editor(self: &Rc<Self>) {
        let Some(path) = self
            .document
            .borrow()
            .as_ref()
            .map(|document| document.path.clone())
        else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("termust-editor".into())
            .spawn(move || {
                let result = match termust_host_exec::find_editor() {
                    Some(editor) => {
                        match termust_host_exec::editor_argv(
                            &editor,
                            &path,
                            termust_host_exec::is_flatpak(),
                        ) {
                            Ok(argv) => {
                                let mut command = std::process::Command::new(&argv[0]);
                                command.args(&argv[1..]);
                                command
                                    .spawn()
                                    .map(|_| ())
                                    .map_err(|error| EditorError::Spawn(error.to_string()))
                            }
                            Err(error) => Err(EditorError::Invalid(error.to_string())),
                        }
                    }
                    None => Err(EditorError::Missing),
                };
                let _ = tx.send(result);
            });
        crate::git_async::listen(self.self_weak.clone(), rx, |viewer, result| match result {
            Ok(()) => {}
            Err(EditorError::Missing) => {
                viewer.toast.add_toast(libadwaita::Toast::new(&i18n::tr(
                    "No allowed editor found (code, codium, zed, gnome-text-editor).",
                )));
            }
            Err(EditorError::Invalid(error)) => {
                viewer
                    .toast
                    .add_toast(libadwaita::Toast::new(&i18n::tr_args(
                        "Invalid editor: {error}",
                        &[("error", &error)],
                    )));
            }
            Err(EditorError::Spawn(error)) => {
                viewer
                    .toast
                    .add_toast(libadwaita::Toast::new(&i18n::tr_args(
                        "Could not open the editor: {error}",
                        &[("error", &error)],
                    )));
            }
        });
    }
}
