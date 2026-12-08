#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_PASTE_IMAGE_TEST").is_some() {
    // PNG 1x1 rojo: simula una captura de GNOME en el portapapeles.
    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
        8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 248, 207,
        192, 0, 0, 3, 1, 1, 0, 201, 254, 146, 239, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96,
        130,
    ];
    let dir = std::env::temp_dir().join(format!("termust-paste-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let fake = dir.join("opencode");
    // El falso opencode lee un byte de su stdin y lo guarda: debe ser ^V.
    let key = dir.join("key");
    let _ = std::fs::write(
        &fake,
        format!(
            "#!/bin/sh\necho started > '{}/started'\nstty raw -echo < /dev/tty\ndd bs=1 count=1 of='{}' < /dev/tty 2>/dev/null\nsleep 2\n",
            dir.display(),
            key.display()
        ),
    );
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755));
    }
    let manager = manager.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(700), move || {
        manager
            .borrow()
            .send_active(format!("cd '{}'\n", dir.display()).as_bytes());
        let manager = manager.clone();
        glib::timeout_add_local_once(Duration::from_millis(600), move || {
            manager.borrow().send_active(b"./opencode\n");
            let manager = manager.clone();
            let app = app.clone();
            glib::timeout_add_local_once(Duration::from_millis(900), move || {
                if std::env::var_os("TERMUST_PASTE_IMAGE_SELF").is_some() {
                    let texture =
                        gdk::Texture::from_bytes(&glib::Bytes::from_static(PNG)).unwrap();
                    if let Some(display) = gdk::Display::default() {
                        display.clipboard().set_texture(&texture);
                    }
                }
                if let Some(view) = manager.borrow().active_view() {
                    view.paste();
                }
                let app = app.clone();
                glib::timeout_add_local_once(Duration::from_millis(900), move || {
                    let got = std::fs::read(&key).unwrap_or_default();
                    let started = dir.join("started").exists();
                    let ok = got == [0x16];
                    eprintln!(
                        "termust-paste-image: started={started} tecla={got:?} esperado=[22] {}",
                        if ok { "ok" } else { "FAIL" }
                    );
                    let _ = std::fs::remove_dir_all(&dir);
                    if !ok {
                        std::process::exit(1);
                    }
                    app.quit();
                });
            });
        });
    });
}
