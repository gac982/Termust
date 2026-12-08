//! Backup local de configuración, sesión y datos de la app.
//!
//! Se guarda fuera del sandbox (`~/.local/share/termust/backups`) para
//! sobrevivir a cambios de app ID, reinstalaciones y `--delete-data`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const KEEP: usize = 5;

pub fn backup_state(home: &Path) {
    let keyfile = gtk4::glib::user_config_dir()
        .join("glib-2.0")
        .join("settings")
        .join("keyfile");
    let session = termust_store::session_path();
    let vault = gtk4::glib::user_data_dir()
        .join("termust")
        .join("vault.sqlite");
    let themes = home.join(".config").join("termust").join("themes");

    if !keyfile.exists() && !session.exists() && !vault.exists() && !themes.exists() {
        return;
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let root = home
        .join(".local")
        .join("share")
        .join("termust")
        .join("backups");
    let dest = root.join(format!("{}-{stamp}", env!("CARGO_PKG_VERSION")));
    use std::os::unix::fs::DirBuilderExt;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true).mode(0o700);
    if builder.create(&dest).is_err() {
        return;
    }
    set_mode(&root, 0o700);
    set_mode(&dest, 0o700);

    if keyfile.exists() {
        let target = dest.join("settings.keyfile");
        let _ = fs::copy(&keyfile, &target);
        set_mode(&target, 0o600);
    }
    if session.exists() {
        let target = dest.join("session.json");
        let _ = fs::copy(&session, &target);
        set_mode(&target, 0o600);
    }
    if vault.exists() {
        checkpoint_vault(&vault);
        let target = dest.join("vault.sqlite");
        let _ = fs::copy(&vault, &target);
        set_mode(&target, 0o600);
        // Copiar también WAL/SHM para que el backup sea consistente.
        for suffix in ["-wal", "-shm"] {
            let sidecar = vault.with_file_name(format!("vault.sqlite{suffix}"));
            if sidecar.exists() {
                let target = dest.join(format!("vault.sqlite{suffix}"));
                let _ = fs::copy(&sidecar, &target);
                set_mode(&target, 0o600);
            }
        }
    }
    if themes.is_dir() {
        copy_dir(&themes, &dest.join("themes"));
    }

    prune(&root);
}

fn checkpoint_vault(path: &Path) {
    // Copiar el WAL sin checkpoint puede dejar un snapshot incoherente.
    if let Ok(connection) = rusqlite::Connection::open(path) {
        let _ = connection.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    }
}

fn set_mode(path: &Path, mode: u32) {
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

fn copy_dir(from: &Path, to: &Path) {
    let Ok(entries) = fs::read_dir(from) else {
        return;
    };
    let _ = fs::create_dir_all(to);
    set_mode(to, 0o700);
    for entry in entries.flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            let _ = fs::copy(&path, &target);
            set_mode(&target, 0o600);
        }
    }
}

fn prune(root: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    // Ordenar por fecha, no por nombre: "1.10.0" < "1.6.1" lexicográficamente.
    let mut dirs: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_dir() {
                return None;
            }
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((modified, path))
        })
        .collect();
    dirs.sort_by_key(|(modified, _)| *modified);
    while dirs.len() > KEEP {
        let (_, oldest) = dirs.remove(0);
        let _ = fs::remove_dir_all(oldest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkpoint_truncates_the_vault_wal() {
        let root = std::env::temp_dir().join(format!(
            "termust-backup-wal-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let db = root.join("vault.sqlite");
        {
            let conn = rusqlite::Connection::open(&db).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode=WAL;
                 CREATE TABLE t (x INTEGER);
                 INSERT INTO t VALUES (1);",
            )
            .unwrap();
        }
        checkpoint_vault(&db);
        let wal = PathBuf::from(format!("{}-wal", db.display()));
        assert!(!wal.exists() || fs::metadata(&wal).unwrap().len() == 0);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn copy_and_prune() {
        let root = std::env::temp_dir().join(format!(
            "termust-backup-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let src = root.join("src");
        fs::create_dir_all(src.join("themes")).unwrap();
        fs::write(src.join("themes/theme.toml"), "x").unwrap();
        let dst = root.join("dst");
        copy_dir(&src, &dst);
        assert!(dst.join("themes/theme.toml").exists());
        let file_mode = fs::metadata(dst.join("themes/theme.toml"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(file_mode, 0o600);
        let dir_mode = fs::metadata(&dst).unwrap().permissions().mode() & 0o777;
        assert_eq!(dir_mode, 0o700);

        let backups = root.join("backups");
        for index in 0..(KEEP + 2) {
            fs::create_dir_all(backups.join(format!("v-{index:02}"))).unwrap();
        }
        prune(&backups);
        assert_eq!(fs::read_dir(&backups).unwrap().count(), KEEP);

        let _ = fs::remove_dir_all(root);
    }
}
