use super::*;

impl GitPanel {
    pub(super) fn push_now(self: &Rc<Self>) {
        let Some(repo) = self.repo.borrow().clone() else {
            self.show_error(&i18n::tr("No repository"));
            return;
        };
        let (branch, detached) = self
            .status
            .borrow()
            .as_ref()
            .map(|status| (status.branch.head.clone(), status.branch.detached))
            .unwrap_or_default();
        if branch.is_empty() || detached {
            self.show_error(&i18n::tr("There is no current branch to push"));
            return;
        }
        let remotes = self.remotes.borrow().clone();
        let Some(remote) = remotes
            .iter()
            .find(|remote| remote.name == "origin")
            .or_else(|| remotes.first())
            .cloned()
        else {
            self.show_error(&i18n::tr("No remotes configured"));
            return;
        };
        let url = if remote.push_url.is_empty() {
            remote.fetch_url.clone()
        } else {
            remote.push_url.clone()
        };
        let spec = match parse_remote_url(&url) {
            Ok(spec) => spec,
            Err(error) => {
                self.show_error(&error.to_string());
                return;
            }
        };
        if spec.transport == Transport::Https {
            let origin = spec.origin.clone();
            let origin_for_load = origin.clone();
            let repo_root = repo.root.clone();
            let remote_name = remote.name.clone();
            let (tx, rx) = mpsc::channel();
            let _ = std::thread::Builder::new()
                .name("termust-vault-load".into())
                .spawn(move || {
                    let _ = tx.send(crate::remotes::load_credentials(&origin_for_load));
                });
            listen(
                self.self_weak.clone(),
                rx,
                move |panel, result| match result {
                    Ok(Some(credentials)) => panel.start_push(
                        repo_root.clone(),
                        remote_name.clone(),
                        branch.clone(),
                        Transport::Https,
                        Some(credentials),
                    ),
                    Ok(None) => {
                        panel.ask_https(
                            origin.clone(),
                            repo_root.clone(),
                            remote_name.clone(),
                            branch.clone(),
                        );
                    }
                    Err(error) => panel.show_error(&error),
                },
            );
        } else {
            self.start_push(repo.root, remote.name, branch, spec.transport, None);
        }
    }

    fn ask_https(
        self: &Rc<Self>,
        origin: String,
        repo_root: PathBuf,
        remote: String,
        branch: String,
    ) {
        let username = gtk::Entry::new();
        username.set_placeholder_text(Some(&i18n::tr("Username")));
        let password = gtk::PasswordEntry::new();
        password.set_placeholder_text(Some(&i18n::tr("Token or password")));
        password.set_show_peek_icon(true);
        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 6);
        box_.append(&username);
        box_.append(&password);
        let dialog = libadwaita::AlertDialog::builder()
            .title(i18n::tr("HTTPS credentials"))
            .body(i18n::tr_args(
                "They will be stored encrypted in the vault for {origin}.",
                &[("origin", &origin)],
            ))
            .extra_child(&box_)
            .build();
        dialog.add_response("cancel", &i18n::tr("Cancel"));
        dialog.add_response("save", &i18n::tr("Save and push"));
        dialog.set_response_appearance("save", libadwaita::ResponseAppearance::Suggested);
        let weak = self.self_weak.clone();
        let toast = self.toast.clone();
        dialog.connect_response(None, move |_, response| {
            if response != "save" {
                return;
            }
            let Some(panel) = weak.upgrade() else {
                return;
            };
            let user = username.text().to_string();
            let pass = zeroize::Zeroizing::new(password.text().to_string());
            if user.trim().is_empty() || pass.is_empty() {
                toast.add_toast(libadwaita::Toast::new(&i18n::tr(
                    "Username and token are required",
                )));
                return;
            }
            let origin_for_save = origin.clone();
            let user_for_save = user.clone();
            let secret_bytes = zeroize::Zeroizing::new(pass.as_bytes().to_vec());
            let (tx, rx) = mpsc::channel();
            let _ = std::thread::Builder::new()
                .name("termust-vault-save".into())
                .spawn(move || {
                    let _ = tx.send(crate::remotes::save_credentials(
                        &origin_for_save,
                        &user_for_save,
                        secret_bytes.as_slice(),
                    ));
                });
            let repo_root = repo_root.clone();
            let remote = remote.clone();
            let branch = branch.clone();
            let user = user.clone();
            let pass = pass.clone();
            listen(
                Rc::downgrade(&panel),
                rx,
                move |panel, result| match result {
                    Ok(()) => panel.start_push(
                        repo_root.clone(),
                        remote.clone(),
                        branch.clone(),
                        Transport::Https,
                        Some((
                            user.clone(),
                            termust_vault::Secret::new(pass.as_bytes().to_vec()),
                        )),
                    ),
                    Err(error) => panel.show_error(&error),
                },
            );
        });
        dialog.present(Some(&self.root));
    }

    fn start_push(
        self: &Rc<Self>,
        repo_root: PathBuf,
        remote: String,
        branch: String,
        transport: Transport,
        credentials: Option<(String, termust_vault::Secret)>,
    ) {
        if self.busy.get() {
            return;
        }
        self.set_busy(true);
        self.push_button.set_sensitive(false);
        self.last_push.replace(None);
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("termust-git-push".into())
            .spawn(move || {
                let _ = tx.send(crate::remotes::push(
                    &repo_root,
                    &remote,
                    &branch,
                    transport,
                    credentials,
                ));
            });
        listen(self.self_weak.clone(), rx, |panel, result| {
            panel.set_busy(false);
            panel.push_button.set_sensitive(true);
            match &result {
                Ok(message) => {
                    panel.toast.add_toast(libadwaita::Toast::new(message));
                    panel.refresh();
                }
                Err(error) => panel.show_error(error),
            }
            panel.last_push.replace(Some(result));
        });
    }

    pub fn push_now_for_test(self: &Rc<Self>) {
        self.push_now();
    }

    pub fn push_result(&self) -> Option<Result<String, String>> {
        self.last_push.borrow().clone()
    }
}
