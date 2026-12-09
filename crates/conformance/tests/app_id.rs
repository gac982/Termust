use termust_conformance::repo_root;

const APP_ID: &str = "io.github.gac982.Termust";

#[test]
fn app_id_is_consistent_everywhere() {
    let root = repo_root();

    let core = std::fs::read_to_string(root.join("crates/core/src/lib.rs")).expect("core lib.rs");
    assert!(
        core.contains(&format!("pub const APP_ID: &str = \"{APP_ID}\";")),
        "termust-core must define APP_ID = {APP_ID}"
    );

    for rel in [
        "data/io.github.gac982.Termust.desktop",
        "data/io.github.gac982.Termust.metainfo.xml",
        "data/io.github.gac982.Termust.gschema.xml",
        "flatpak/io.github.gac982.Termust.yml",
    ] {
        let text =
            std::fs::read_to_string(root.join(rel)).unwrap_or_else(|_| panic!("missing {rel}"));
        assert!(text.contains(APP_ID), "{rel} must contain {APP_ID}");
    }
}

#[test]
fn legacy_app_id_is_absent() {
    let root = repo_root();
    let out = std::process::Command::new("git")
        .args([
            "grep",
            "-n",
            "io.github.termust.Termost",
            "--",
            "app",
            "crates",
            "data",
            "flatpak",
            ".github",
            "scripts",
            ":(exclude)crates/conformance/tests/app_id.rs",
        ])
        .current_dir(&root)
        .output()
        .expect("git grep");
    assert!(
        out.stdout.is_empty(),
        "quedó el app ID viejo:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn desktop_file_launches_termust() {
    let root = repo_root();
    let desktop =
        std::fs::read_to_string(root.join("data/io.github.gac982.Termust.desktop")).unwrap();
    assert!(desktop.lines().any(|l| l == "Exec=termust"));
    assert!(desktop
        .lines()
        .any(|l| l == "Icon=io.github.gac982.Termust"));
    assert!(desktop.lines().any(|l| l == "Terminal=false"));
}

#[test]
fn manifest_uses_gnome_51_and_installs_binary() {
    let root = repo_root();
    let manifest =
        std::fs::read_to_string(root.join("flatpak/io.github.gac982.Termust.yml")).unwrap();
    assert!(manifest.contains("runtime-version: \"51\""));
    assert!(manifest.contains("command: termust"));
    assert!(manifest.contains("target/release/termust"));
    assert!(manifest.contains("--filesystem=/tmp"));
}
