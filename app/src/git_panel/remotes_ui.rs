use super::*;

impl GitPanel {
    pub(super) fn show_remotes(self: &Rc<Self>) {
        let Some(repo) = self.repo.borrow().clone() else {
            self.show_error(&i18n::tr("No repository"));
            return;
        };
        let dialog = libadwaita::Dialog::new();
        dialog.set_title(&i18n::tr("Remotes"));
        let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
        content.set_margin_top(12);
        content.set_margin_bottom(12);
        content.set_margin_start(12);
        content.set_margin_end(12);
        content.set_size_request(460, -1);

        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        for remote in self.remotes.borrow().iter() {
            let row = gtk::ListBoxRow::new();
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let text = gtk::Box::new(gtk::Orientation::Vertical, 0);
            text.set_hexpand(true);
            let name = gtk::Label::new(Some(&remote.name));
            name.set_xalign(0.0);
            name.add_css_class("heading");
            let url = gtk::Label::new(Some(if remote.push_url.is_empty() {
                &remote.fetch_url
            } else {
                &remote.push_url
            }));
            url.set_xalign(0.0);
            url.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            url.add_css_class("dim-label");
            url.add_css_class("caption");
            text.append(&name);
            text.append(&url);
            line.append(&text);
            let remove = gtk::Button::from_icon_name("user-trash-symbolic");
            remove.add_css_class("flat");
            remove.set_tooltip_text(Some(&i18n::tr("Remove remote")));
            let repo_root = repo.root.clone();
            let name_value = remote.name.clone();
            let weak = self.self_weak.clone();
            let dialog_clone = dialog.clone();
            remove.connect_clicked(move |_| {
                let repo_root = repo_root.clone();
                let name_value = name_value.clone();
                let weak = weak.clone();
                let dialog = dialog_clone.clone();
                let (tx, rx) = mpsc::channel();
                let _ = std::thread::Builder::new()
                    .name("termust-remote-remove".into())
                    .spawn(move || {
                        let _ = tx.send(crate::remotes::remove_remote(&repo_root, &name_value));
                    });
                listen(weak, rx, move |panel, result| match result {
                    Ok(()) => {
                        dialog.close();
                        panel.refresh();
                    }
                    Err(error) => {
                        panel.toast.add_toast(libadwaita::Toast::new(&error));
                    }
                });
            });
            line.append(&remove);
            row.set_child(Some(&line));
            list.append(&row);
        }
        if self.remotes.borrow().is_empty() {
            let label = gtk::Label::new(Some(&i18n::tr("No remotes")));
            label.add_css_class("dim-label");
            list.append(&label);
        }
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_height(100)
            .max_content_height(220)
            .child(&list)
            .build();
        content.append(&scroller);

        let name = gtk::Entry::new();
        name.set_placeholder_text(Some(&i18n::tr("Name (origin)")));
        let url = gtk::Entry::new();
        url.set_placeholder_text(Some(&i18n::tr(
            "https://host/repo.git or git@host:repo.git",
        )));
        url.set_hexpand(true);
        let add = gtk::Button::with_label(&i18n::tr("Add"));
        add.add_css_class("suggested-action");
        let form = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        form.append(&name);
        form.append(&url);
        form.append(&add);
        content.append(&form);
        {
            let repo_root = repo.root.clone();
            let weak = self.self_weak.clone();
            let dialog_clone = dialog.clone();
            let name = name.clone();
            let url = url.clone();
            let toast = self.toast.clone();
            add.connect_clicked(move |_| {
                let name_value = name.text().trim().to_string();
                let url_value = url.text().trim().to_string();
                let repo_root = repo_root.clone();
                let weak = weak.clone();
                let dialog = dialog_clone.clone();
                let toast = toast.clone();
                let (tx, rx) = mpsc::channel();
                let _ = std::thread::Builder::new()
                    .name("termust-remote-add".into())
                    .spawn(move || {
                        let _ = tx.send(crate::remotes::add_remote(
                            &repo_root,
                            &name_value,
                            &url_value,
                        ));
                    });
                listen(weak, rx, move |panel, result| match result {
                    Ok(()) => {
                        dialog.close();
                        panel.refresh();
                    }
                    Err(error) => {
                        toast.add_toast(libadwaita::Toast::new(&error));
                    }
                });
            });
        }
        dialog.set_child(Some(&content));
        dialog.present(Some(&self.root));
    }
}
