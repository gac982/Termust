#!/usr/bin/env python3
"""Verifica que los msgid usados por tr()/tr_args()/ntr() estén en es.po."""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PO = ROOT / "data/i18n/es.po"
SOURCES = [ROOT / "app/src"] + sorted((ROOT / "crates").glob("*/src"))
CALL = re.compile(
    r'(?<![A-Za-z0-9_])(?:i18n::|termust_i18n::)?(?:tr|tr_args|ntr)\(\s*"((?:[^"\\]|\\.)*)"',
    re.S,
)
PLACEHOLDER = re.compile(r"\{([a-zA-Z0-9_:?]+)\}")
ACCENTS = "áéíóúñÁÉÍÓÚÑ¿¡"


def decode_rust(raw: str) -> str:
    """Decodifica los escapes de un literal Rust (incluye continuación de línea)."""
    out: list[str] = []
    index = 0
    simple = {"n": "\n", "r": "\r", "t": "\t", "0": "\0", '"': '"', "\\": "\\"}
    while index < len(raw):
        char = raw[index]
        if char != "\\":
            out.append(char)
            index += 1
            continue
        index += 1
        if index >= len(raw):
            break
        char = raw[index]
        if char in simple:
            out.append(simple[char])
            index += 1
        elif char == "\n":
            index += 1
            while index < len(raw) and raw[index].isspace():
                index += 1
        elif char == "x" and index + 2 < len(raw):
            out.append(chr(int(raw[index + 1 : index + 3], 16)))
            index += 3
        elif char == "u" and index + 1 < len(raw) and raw[index + 1] == "{":
            end = raw.find("}", index + 2)
            if end == -1:
                raise ValueError("escape \\u{} sin cerrar")
            out.append(chr(int(raw[index + 2 : end], 16)))
            index = end + 1
        else:
            out.append(char)
            index += 1
    return "".join(out)


def quoted(line: str, prefix: str) -> str:
    """Extrae y desescapa el valor de una línea msgid/msgstr."""
    raw = line[len(prefix) :].strip()
    try:
        return json.loads(raw)
    except json.JSONDecodeError as error:
        raise ValueError(f"línea PO inválida: {line!r}: {error}") from error


def parse_po(path: Path) -> tuple[dict[str, str], set[str], set[str]]:
    """Devuelve traducciones, msgids vacíos/fuzzy y msgids obsoletos.

    Una entrada PO puede ocupar varias líneas: msgid "..." seguido de líneas
    de continuación, y msgstr "..." con sus propias continuaciones. Se cierra
    al llegar a una línea vacía o al siguiente msgid.
    """
    translations: dict[str, str] = {}
    invalid: set[str] = set()
    fuzzy = False
    mode: str | None = None
    current_id: str | None = None
    current_str: str | None = None

    def flush() -> None:
        nonlocal fuzzy, mode, current_id, current_str
        if current_id is not None and current_str is not None:
            if current_id and (not current_str or fuzzy):
                invalid.add(current_id)
            translations[current_id] = current_str
        fuzzy = False
        mode = None
        current_id = None
        current_str = None

    for line in path.read_text().splitlines():
        if line.startswith("#~"):
            flush()
            continue
        if line.startswith("#,") and "fuzzy" in line:
            fuzzy = True
        elif line.startswith("msgid "):
            flush()
            current_id = quoted(line, "msgid ")
            mode = "id"
        elif line.startswith("msgstr "):
            current_str = quoted(line, "msgstr ")
            mode = "str"
        elif line.startswith('"') and mode == "id" and current_id is not None:
            current_id += quoted(line, "")
        elif line.startswith('"') and mode == "str" and current_str is not None:
            current_str += quoted(line, "")
        elif not line.strip():
            flush()
    flush()
    return translations, invalid, set()


def placeholders(text: str) -> set[str]:
    return set(PLACEHOLDER.findall(text))


def main() -> int:
    try:
        translations, invalid, _ = parse_po(PO)
    except (OSError, ValueError) as error:
        print(f"i18n: no se pudo leer {PO}: {error}", file=sys.stderr)
        return 1

    used: dict[str, list[str]] = {}
    for root in SOURCES:
        for path in root.rglob("*.rs"):
            text = path.read_text()
            for match in CALL.finditer(text):
                try:
                    msgid = decode_rust(match.group(1))
                except (ValueError, UnicodeError) as error:
                    print(
                        f"i18n: escape inválido en {path}: {error}",
                        file=sys.stderr,
                    )
                    return 1
                used.setdefault(msgid, []).append(str(path.relative_to(ROOT)))

            # Cadenas que se traducen desde una tabla o un match dinámico.
            if path.name == "shortcuts.rs":
                for match in re.finditer(r'=>\s*"((?:[^"\\]|\\.)*)"', text):
                    used.setdefault(decode_rust(match.group(1)), []).append(
                        str(path.relative_to(ROOT))
                    )
                for match in re.finditer(r'const SECTIONS[^=]*=\s*&\[([^\]]+)\]', text, re.S):
                    for item in re.finditer(r'"((?:[^"\\]|\\.)*)"', match.group(1)):
                        used.setdefault(decode_rust(item.group(1)), []).append(
                            str(path.relative_to(ROOT))
                        )

    missing = sorted(set(used) - translations.keys())
    errors = False
    if missing:
        errors = True
        print("Faltan traducciones en data/i18n/es.po:", file=sys.stderr)
        for msgid in missing:
            print(f"  {msgid!r}  ({', '.join(used[msgid][:3])})", file=sys.stderr)

    bad_accents = sorted(
        msgid
        for msgid in translations
        if msgid != "Español" and any(ch in ACCENTS for ch in msgid)
    )
    if bad_accents:
        errors = True
        print("msgid con acentos españoles:", file=sys.stderr)
        for msgid in bad_accents:
            print(f"  {msgid!r}", file=sys.stderr)

    if invalid:
        errors = True
        print("msgid sin traducción o marcados fuzzy:", file=sys.stderr)
        for msgid in sorted(invalid):
            print(f"  {msgid!r}", file=sys.stderr)

    mismatched = sorted(
        msgid
        for msgid, msgstr in translations.items()
        if msgid and placeholders(msgid) != placeholders(msgstr)
    )
    if mismatched:
        errors = True
        print("placeholders distintos entre msgid y msgstr:", file=sys.stderr)
        for msgid in mismatched:
            print(f"  {msgid!r}", file=sys.stderr)

    orphans = sorted(set(translations) - set(used) - {""})
    if orphans:
        print(
            f"i18n: aviso: {len(orphans)} msgids sin uso estático "
            "(pueden venir de tablas dinámicas)",
            file=sys.stderr,
        )

    if errors:
        return 1
    print(f"i18n: {len(used)} msgids usados, todos presentes en es.po")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
