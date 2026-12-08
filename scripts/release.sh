#!/bin/sh
set -eu
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
VERSION="$(cargo metadata --locked --no-deps --format-version=1 | python3 -c 'import json,sys; d=json.load(sys.stdin); print(next(p["version"] for p in d["packages"] if p["name"] == "termust-app"))')"
APP_ID=io.github.gac982.Termust
DIST="$ROOT/dist"
mkdir -p "$DIST"

./scripts/flatpak-src.sh
flatpak-builder --user --install --force-clean build-dir flatpak/$APP_ID.yml

python3 scripts/gen-sbom.py > "$DIST/termust-$VERSION.cdx.json"
python3 scripts/gen-notice.py > NOTICE

rm -rf "$DIST/repo"
if [ -n "${GPG_KEY:-}" ]; then
    flatpak build-export --gpg-sign="$GPG_KEY" "$DIST/repo" build-dir
    flatpak build-update-repo --gpg-sign="$GPG_KEY" "$DIST/repo"
else
    echo "AVISO: GPG_KEY no definido; el repo queda sin firmar" >&2
    flatpak build-export "$DIST/repo" build-dir
    flatpak build-update-repo "$DIST/repo"
fi
flatpak build-bundle "$DIST/repo" "$DIST/termust-$VERSION.flatpak" "$APP_ID"
( cd "$DIST" && sha256sum "termust-$VERSION.flatpak" "termust-$VERSION.cdx.json" > SHA256SUMS )
if flatpak remote-info --user termust-origin "$APP_ID" >/dev/null 2>&1; then
    flatpak install --user -y --reinstall termust-origin "$APP_ID" >/dev/null 2>&1 ||
        echo "AVISO: no se pudo realinear el origen a termust-origin" >&2
fi
flatpak uninstall --user -y "$APP_ID.Debug" "$APP_ID.Locale" >/dev/null 2>&1 || true
flatpak remote-delete --user termust1-origin >/dev/null 2>&1 || true
flatpak remote-delete --user debug-origin >/dev/null 2>&1 || true
echo "release: $DIST/termust-$VERSION.flatpak"
