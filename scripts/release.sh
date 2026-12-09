#!/bin/sh
set -eu
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"

SIGNED=1
for arg in "$@"; do
    case "$arg" in
        --unsigned) SIGNED=0 ;;
        *)
            echo "uso: $0 [--unsigned]" >&2
            exit 2
            ;;
    esac
done
if [ -n "$(git status --porcelain)" ]; then
    echo "release: el árbol debe estar limpio (git status)" >&2
    exit 1
fi
if [ "$SIGNED" -eq 1 ] && [ -z "${GPG_KEY:-}" ]; then
    echo "release: define GPG_KEY o pasá --unsigned" >&2
    exit 1
fi

VERSION="$(cargo metadata --locked --no-deps --format-version=1 | python3 -c 'import json,sys; d=json.load(sys.stdin); print(next(p["version"] for p in d["packages"] if p["name"] == "termust-app"))')"
APP_ID=io.github.gac982.Termust
DIST="$ROOT/dist"
mkdir -p "$DIST"

python3 scripts/gen-notice.py > NOTICE.tmp
if ! cmp -s NOTICE.tmp NOTICE; then
    rm -f NOTICE.tmp
    echo "release: NOTICE está desactualizado; ejecutá python3 scripts/gen-notice.py > NOTICE y commiteá antes de lanzar" >&2
    exit 1
fi
rm -f NOTICE.tmp

./scripts/flatpak-src.sh
flatpak-builder --user --install --force-clean build-dir flatpak/$APP_ID.yml

python3 scripts/gen-sbom.py > "$DIST/termust-$VERSION.cdx.json.tmp"
mv "$DIST/termust-$VERSION.cdx.json.tmp" "$DIST/termust-$VERSION.cdx.json"

rm -rf "$DIST/repo"
if [ "$SIGNED" -eq 1 ]; then
    flatpak build-export --gpg-sign="$GPG_KEY" "$DIST/repo" build-dir
    flatpak build-update-repo --gpg-sign="$GPG_KEY" "$DIST/repo"
else
    echo "AVISO: build sin firma (--unsigned)" >&2
    flatpak build-export "$DIST/repo" build-dir
    flatpak build-update-repo "$DIST/repo"
fi
flatpak build-bundle "$DIST/repo" "$DIST/termust-$VERSION.flatpak" "$APP_ID"

KEY="data/termust-release-key.asc"
( cd "$DIST" && sha256sum "termust-$VERSION.flatpak" "termust-$VERSION.cdx.json" > SHA256SUMS.tmp )
if [ -f "$KEY" ]; then
    cp "$KEY" "$DIST/termust-release-key.asc"
    ( cd "$DIST" && sha256sum "termust-release-key.asc" >> SHA256SUMS.tmp )
fi
mv "$DIST/SHA256SUMS.tmp" "$DIST/SHA256SUMS"

if flatpak remote-info --user termust-origin "$APP_ID" >/dev/null 2>&1; then
    flatpak install --user -y --reinstall termust-origin "$APP_ID" >/dev/null 2>&1 ||
        echo "AVISO: no se pudo realinear el origen a termust-origin" >&2
fi
flatpak uninstall --user -y "$APP_ID.Debug" "$APP_ID.Locale" >/dev/null 2>&1 || true
flatpak remote-delete --user termust1-origin >/dev/null 2>&1 || true
flatpak remote-delete --user debug-origin >/dev/null 2>&1 || true
echo "release: $DIST/termust-$VERSION.flatpak"
