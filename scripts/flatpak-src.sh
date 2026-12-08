#!/bin/sh
set -eu

ROOT="$(git rev-parse --show-toplevel)"
DEST="$ROOT/flatpak/build-src"

rm -rf "$DEST"
mkdir -p "$DEST"

# Copia solo archivos versionados del worktree actual (permite builds locales
# con cambios sin commitear, pero nunca arrastra archivos no rastreados que
# podrían filtrar secretos). No sigue symlinks.
cd "$ROOT"
python3 - "$ROOT" "$DEST" <<'PY'
import os
import shutil
import subprocess
import sys

root, dest = sys.argv[1], sys.argv[2]
listed = subprocess.check_output(["git", "ls-files", "-z", "--cached"], cwd=root)
for raw in listed.split(b"\0"):
    if not raw:
        continue
    rel = raw.decode("utf-8", "surrogateescape")
    src = os.path.join(root, rel)
    if not os.path.exists(src):
        continue
    out = os.path.join(dest, rel)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    if os.path.islink(src):
        os.symlink(os.readlink(src), out)
    else:
        shutil.copy2(src, out)
PY

count=$(find "$DEST" -type f -o -type l | wc -l)
echo "flatpak build-src: $count archivos en $DEST"
