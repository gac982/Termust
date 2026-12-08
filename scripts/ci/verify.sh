#!/bin/sh
set -eu

ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"

echo "== stage 0: repo hygiene =="
cargo test -p termust-conformance --test repo_hygiene

echo "== stage 1: fmt + clippy =="
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
# Los hooks de test se compilan aparte (fuera del binario de release).
cargo clippy -p termust-app --all-targets --locked --features test-hooks -- -D warnings

echo "== stage 2: architecture =="
cargo test -p termust-conformance --test architecture

echo "== stage 3: app id =="
cargo test -p termust-conformance --test app_id

echo "== stage 4: i18n and metadata =="
python3 scripts/check-i18n.py
msgfmt --check -o /dev/null data/i18n/es.po
desktop-file-validate data/io.github.gac982.Termust.desktop
glib-compile-schemas --strict --dry-run data/
appstreamcli validate --no-net data/io.github.gac982.Termust.metainfo.xml
if grep -Eq '(^|[^[:alnum:]_-])@[a-z_]+|alpha\(' data/termust.css; then
    echo "termust.css usa colores/funciones CSS deprecadas" >&2
    exit 1
fi
if grep -Eq '#[0-9a-fA-F]{6}' data/termust.css; then
    echo "termust.css usa colores fijos; usá variables de libadwaita" >&2
    exit 1
fi
python3 scripts/check-cargo-sources.py

echo "== stage 5: workspace tests =="
cargo test --workspace --locked

echo "verify: OK"
