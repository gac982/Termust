#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_VAULT_TEST").is_some() {
    let mut failed = false;
    let mut check = |label: &str, ok: bool| {
        eprintln!(
            "termust-vault-test: {label} {}",
            if ok { "ok" } else { "FAIL" }
        );
        failed |= !ok;
    };
    match remotes::save_credentials("https://example.com", "alice", b"TOKEN-E2E-42") {
        Ok(()) => check("guardar credencial", true),
        Err(error) => {
            eprintln!("termust-vault-test: {error}");
            check("guardar credencial", false);
        }
    }
    match remotes::load_credentials("https://example.com") {
        Ok(Some((user, secret))) => check(
            "leer credencial",
            user == "alice" && secret.as_str().ok() == Some("TOKEN-E2E-42"),
        ),
        _ => check("leer credencial", false),
    }
    check(
        "origen ajeno no recibe la credencial",
        matches!(
            remotes::load_credentials("https://example.com.evil.tld"),
            Ok(None)
        ),
    );
    if let Ok(path) = remotes::vault_path() {
        let bytes = std::fs::read(&path).unwrap_or_default();
        check(
            "sin texto plano en el archivo",
            !bytes
                .windows(b"TOKEN-E2E-42".len())
                .any(|window| window == b"TOKEN-E2E-42"),
        );
    } else {
        check("ruta del vault", false);
    }
    eprintln!("termust-vault-test: {}", if failed { "FAIL" } else { "ok" });
    if failed {
        std::process::exit(1);
    }
    app.quit();
    return window;
}
