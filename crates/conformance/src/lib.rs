//! Tests de conformidad del workspace.

use std::path::{Path, PathBuf};

/// Raíz del repo, independiente del directorio desde el que corre `cargo test`.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}
