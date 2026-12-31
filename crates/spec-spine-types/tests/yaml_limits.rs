// Spec: specs/259-the-yaml-reader-keeps-its-node-limit/spec.md
//! Spec 259 §3.1: the node limit is this reader's own, not the parser's
//! default.

use spec_spine_types::frontmatter::parse_frontmatter;

/// A front matter of 15 nodes and `items` more: the document, six keys and
/// their values, and the list's key and the list.
fn front_matter(items: usize) -> String {
    format!(
        "---\nid: \"001-a\"\ntitle: \"A\"\nstatus: draft\ncreated: \"2026-10-14\"\n\
         implementation: pending\nsummary: \"a\"\ncode_aliases:\n{}---\n# A\n",
        "  - \"x\"\n".repeat(items)
    )
}

#[test]
fn a_document_has_at_most_250_000_nodes() {
    assert!(parse_frontmatter(&front_matter(250_000 - 15)).is_ok());
    let refused = parse_frontmatter(&front_matter(250_000 - 14))
        .unwrap_err()
        .to_string();
    assert!(refused.contains("250001"), "{refused}");
}
