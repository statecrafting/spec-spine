// Spec: specs/235-front-matter-has-one-plain-form/spec.md
//! The plain form of a spec's front matter (spec 235): one way to write each
//! top-level key, so a tool that reads lines and a tool that reads YAML get the
//! same value.
//!
//! The YAML grammar is untouched. This reads the same text a second time, as
//! lines, and says where the two readings could part.

use std::collections::BTreeSet;

/// Where `raw`, the text of a `spec.md`, departs from the plain form (spec 235
/// §3.1), in file order. `status` and `implementation` are the values the
/// engine read, which the plain lines must state.
pub(crate) fn departures(raw: &str, status: &str, implementation: Option<&str>) -> Vec<String> {
    // Spec 001 accepts a BOM, CRLF and CR, and hashes them as LF.
    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = text.split('\n').zip(1usize..);

    let mut found = Vec::new();
    if lines.next().map(|(line, _)| line) != Some("---") {
        found.push("line 1 is not exactly `---`".to_string());
    }

    let mut keys = BTreeSet::new();
    let (mut plain_status, mut plain_implementation) = (None, None);
    let mut closed = false;
    for (line, n) in lines {
        if line == "---" {
            closed = true;
            break;
        }
        // An indented line belongs to the key above it.
        if line.trim().is_empty() || line.starts_with([' ', '#']) || is_list_item(line) {
            continue;
        }
        let Some((key, value)) = plain_key(line) else {
            found.push(format!("line {n} is not `key: value`"));
            continue;
        };
        if !keys.insert(key) {
            found.push(format!("line {n} repeats `{key}`"));
        }
        let slot = match key {
            "status" => &mut plain_status,
            "implementation" => &mut plain_implementation,
            _ => continue,
        };
        // `n/a` is the accepted spelling of `n-a` (spec 014).
        if key == "implementation" && value == "n/a" {
            *slot = Some("n-a");
        } else if is_bare_word(value) {
            *slot = Some(value);
        } else {
            found.push(format!("line {n} does not give `{key}` as one bare word"));
        }
    }
    if !closed {
        found.push("no line is exactly `---` after the front matter".to_string());
    }

    // Only where nothing above explains it: a value the engine read that no
    // plain line states.
    if found.is_empty() {
        for (key, plain, read) in [
            ("status", plain_status, Some(status)),
            ("implementation", plain_implementation, implementation),
        ] {
            if plain != read {
                found.push(format!(
                    "no line at the margin states `{key}` as it is read"
                ));
            }
        }
    }
    found
}

fn is_list_item(line: &str) -> bool {
    line == "-" || line.starts_with("- ")
}

/// `key: value` or `key:` with an unquoted key, as `(key, value)`.
fn plain_key(line: &str) -> Option<(&str, &str)> {
    let (key, rest) = line.split_once(':')?;
    let plain = key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    match rest.strip_prefix(' ') {
        _ if !plain => None,
        Some(value) => Some((key, value)),
        None if rest.is_empty() => Some((key, "")),
        None => None,
    }
}

fn is_bare_word(value: &str) -> bool {
    value.starts_with(|c: char| c.is_ascii_lowercase())
        && value.chars().all(|c| c.is_ascii_lowercase() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::departures;

    fn spec(status: &str) -> String {
        format!(
            "---\nid: \"001-a\"\n{status}\nsummary: >\n  Text: with a colon.\ntags:\n- one\n# note\n\ncustom-Key: 1\n---\n# 001\n"
        )
    }

    #[test]
    fn the_plain_form_has_no_departure() {
        let plain = spec("status: approved\nimplementation: n-a");
        for text in [
            plain.clone(),
            plain.replace('\n', "\r\n"),
            format!("\u{feff}{plain}"),
            plain.replace("n-a", "n/a"),
        ] {
            assert_eq!(departures(&text, "approved", Some("n-a")), [""; 0]);
        }
    }

    #[test]
    fn each_other_form_is_named() {
        for (status, expected) in [
            ("status: \"approved\"", "bare word"),
            ("status: 'approved'", "bare word"),
            ("status:  approved", "bare word"),
            ("status: approved # note", "bare word"),
            ("status: approved ", "bare word"),
            ("status: &a approved", "bare word"),
            ("status: !!str approved", "bare word"),
            ("status: >-\n  approved", "bare word"),
            ("status:\n  approved", "bare word"),
            ("status:\tapproved", "not `key: value`"),
            ("status : approved", "not `key: value`"),
            ("\"status\": approved", "not `key: value`"),
            ("? status\n: approved", "not `key: value`"),
            ("<<: {status: approved}", "not `key: value`"),
            ("status: approved\nstatus: approved", "repeats `status`"),
            ("title: \"x\nstatus: draft\n\"", "not `key: value`"),
            ("owner: o", "no line at the margin states `status`"),
        ] {
            let found = departures(&spec(status), "approved", None);
            assert!(
                found.iter().any(|f| f.contains(expected)),
                "{status:?}: {found:?}"
            );
        }
    }

    #[test]
    fn the_fences_are_exact_and_the_plain_value_is_the_one_read() {
        let plain = spec("status: draft");
        let open = plain.replacen("---\n", "--- \n", 1);
        assert!(departures(&open, "draft", None)[0].contains("line 1"));
        let close = plain.replace("\n---\n", "\n--- \n");
        let found = departures(&close, "draft", None);
        assert!(
            found.iter().any(|f| f.contains("no line is exactly")),
            "{found:?}"
        );
        assert!(departures(&plain, "approved", None)[0].contains("`status` as it is read"));
        assert!(departures(&plain, "draft", Some("pending"))[0].contains("`implementation`"));
    }

    /// A spec started from either template is plain once its fields are filled.
    #[test]
    fn both_templates_are_plain() {
        let ours = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../standards/spec/templates/spec-template.md"),
        )
        .unwrap();
        let scaffold = crate::scaffold_init(&spec_spine_types::Config::default()).unwrap();
        let shipped = scaffold
            .files
            .iter()
            .find(|f| f.rel_path.ends_with("spec-template.md"))
            .unwrap();
        for text in [&ours, &shipped.contents] {
            assert_eq!(departures(text, "draft", Some("pending")), [""; 0]);
        }
    }
}
