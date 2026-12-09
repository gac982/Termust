use std::collections::BTreeMap;
use std::path::Path;
use termust_conformance::repo_root;

fn quoted(value: &str) -> String {
    serde_json::from_str(value.trim())
        .unwrap_or_else(|_| value.trim().trim_matches('"').replace("\\\"", "\""))
}

fn parse_po(path: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|_| panic!("falta {}", path.display()));
    let mut entries = BTreeMap::new();
    let mut msgid: Option<String> = None;
    let mut msgstr: Option<String> = None;
    let mut mode = 0u8;

    fn flush(
        msgid: &mut Option<String>,
        msgstr: &mut Option<String>,
        entries: &mut BTreeMap<String, String>,
    ) {
        if let (Some(id), Some(value)) = (msgid.take(), msgstr.take()) {
            if !id.is_empty() {
                entries.insert(id, value);
            }
        }
    }

    for line in text.lines() {
        if line.starts_with("#~") {
            flush(&mut msgid, &mut msgstr, &mut entries);
            mode = 0;
            continue;
        }
        if let Some(value) = line.strip_prefix("msgid ") {
            flush(&mut msgid, &mut msgstr, &mut entries);
            msgid = Some(quoted(value));
            mode = 1;
        } else if let Some(value) = line.strip_prefix("msgstr ") {
            msgstr = Some(quoted(value));
            mode = 2;
        } else if line.starts_with('"') {
            match mode {
                1 => {
                    if let Some(id) = &mut msgid {
                        id.push_str(&quoted(line));
                    }
                }
                2 => {
                    if let Some(value) = &mut msgstr {
                        value.push_str(&quoted(line));
                    }
                }
                _ => {}
            }
        } else if line.trim().is_empty() {
            flush(&mut msgid, &mut msgstr, &mut entries);
            mode = 0;
        }
    }
    flush(&mut msgid, &mut msgstr, &mut entries);
    entries
}

fn placeholders(text: &str) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            break;
        };
        let key = &after[..end];
        if key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':' | '?'))
        {
            out.insert(key.to_string());
        }
        rest = &after[end + 1..];
    }
    out
}

#[test]
fn i18n_catalog_has_spanish_translations() {
    let root = repo_root();
    let es = parse_po(&root.join("data/i18n/es.po"));
    assert!(es.len() >= 116, "catálogo es demasiado chico: {}", es.len());
    assert_eq!(
        es.get("Preferences").map(String::as_str),
        Some("Preferencias")
    );
    assert_eq!(
        es.get("File panel").map(String::as_str),
        Some("Panel de archivos")
    );
    for (id, value) in &es {
        assert!(!value.is_empty(), "traducción vacía para {id}");
        assert_eq!(
            placeholders(id),
            placeholders(value),
            "placeholders distintos para {id}"
        );
        if id != "Español" {
            assert!(
                !id.chars().any(|c| "áéíóúñÁÉÍÓÚÑ¿¡".contains(c)),
                "msgid con acento español: {id}"
            );
        }
    }
    assert!(
        !root.join("data/i18n/en.po").exists(),
        "en.po ya no debe existir: el inglés es el msgid"
    );
}

#[test]
fn parse_po_handles_multiline_entries() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("termust-po-{}-{stamp}.po", std::process::id()));
    std::fs::write(
        &path,
        "msgid \"Hello \"\n\"world\"\nmsgstr \"Hola \"\n\"mundo\"\n",
    )
    .unwrap();
    let entries = parse_po(&path);
    assert_eq!(
        entries.get("Hello world").map(String::as_str),
        Some("Hola mundo")
    );
    let _ = std::fs::remove_file(path);
}

#[test]
fn gsettings_has_language_key() {
    let root = repo_root();
    let schema =
        std::fs::read_to_string(root.join("data/io.github.gac982.Termust.gschema.xml")).unwrap();
    assert!(schema.contains("<key name=\"language\" type=\"s\">"));
}
