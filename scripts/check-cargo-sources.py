#!/usr/bin/env python3
"""Verifica que flatpak/cargo-sources.json coincida con Cargo.lock."""
import json
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main() -> int:
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text())
    expected = {
        f"{pkg['name']}-{pkg['version']}": pkg["checksum"]
        for pkg in lock["package"]
        if pkg.get("source", "").startswith("registry+")
    }
    sources = json.loads((ROOT / "flatpak/cargo-sources.json").read_text())
    archives = {
        entry["dest"].rsplit("/", 1)[-1]: entry["sha256"]
        for entry in sources
        if entry.get("type") == "archive"
    }

    missing = sorted(expected.keys() - archives.keys())
    extra = sorted(archives.keys() - expected.keys())
    bad = sorted(
        name for name, checksum in expected.items() if archives.get(name) != checksum
    )
    if missing or extra or bad:
        if missing:
            print("faltan en cargo-sources.json:", *missing, sep="\n  ", file=sys.stderr)
        if extra:
            print("sobran en cargo-sources.json:", *extra, sep="\n  ", file=sys.stderr)
        if bad:
            print("checksums distintos:", *bad, sep="\n  ", file=sys.stderr)
        return 1
    print(f"cargo-sources: {len(expected)} crates sincronizados con Cargo.lock")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
