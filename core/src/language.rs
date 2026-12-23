//! The language of a part of the document. The document has a language of
//! its own; a paragraph, heading or caption can be marked as being in the
//! other one (`lang` on the block, Review → Language of a part), such as a
//! Danish summary in an English thesis. It decides hyphenation, quotation
//! marks and words such as "Figure"/"Figur".

use serde_json::Value;

/// The language marked on this block itself: `en` or `da`.
pub fn own(node: &Value) -> Option<&'static str> {
    match node["attrs"]["lang"].as_str() {
        Some("da") => Some("da"),
        Some("en") => Some("en"),
        _ => None,
    }
}

/// The language a whole block is in, if it is marked: its own, or for a
/// list, table, quote or text box the one all its text shares.
pub fn of_block(node: &Value) -> Option<&'static str> {
    if let Some(l) = own(node) {
        return Some(l);
    }
    let mut found = None;
    shared(node, &mut found).then_some(found).flatten()
}

/// Whether all marked-up text under `node` is in one marked language, which
/// ends up in `found`. Blocks without text don't count.
fn shared(node: &Value, found: &mut Option<&'static str>) -> bool {
    for child in node["content"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let kind = child["type"].as_str().unwrap_or("");
        if matches!(kind, "rCode" | "rOutput" | "typstBlock" | "latexCode") {
            continue;
        }
        let is_text = matches!(
            kind,
            "paragraph" | "heading" | "title" | "figure" | "tableCaption"
        );
        if !is_text {
            // Inline content directly under `node` means it is a text block
            // without a mark.
            if child["content"].is_array() {
                if !shared(child, found) {
                    return false;
                }
            } else if kind == "text" {
                return false;
            }
            continue;
        }
        if child["content"].as_array().is_none_or(Vec::is_empty) {
            continue;
        }
        match (own(child), *found) {
            (None, _) => return false,
            (Some(l), None) => *found = Some(l),
            (Some(l), Some(f)) if l != f => return false,
            _ => {}
        }
    }
    true
}

/// The BCP 47 tag Word uses.
pub fn word_tag(lang: &str) -> &'static str {
    if lang == "da" { "da-DK" } else { "en-GB" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn para(text: &str, lang: Option<&str>) -> Value {
        json!({"type": "paragraph", "attrs": {"lang": lang}, "content": [{"type": "text", "text": text}]})
    }

    #[test]
    fn a_list_has_the_language_its_items_share() {
        let list = |a: Option<&str>, b: Option<&str>| {
            json!({"type": "bulletList", "content": [
                {"type": "listItem", "content": [para("Et", a)]},
                {"type": "listItem", "content": [para("To", b), {"type": "paragraph"}]},
            ]})
        };
        assert_eq!(of_block(&list(Some("da"), Some("da"))), Some("da"));
        assert_eq!(of_block(&list(Some("da"), None)), None);
        assert_eq!(of_block(&list(Some("da"), Some("en"))), None);
        assert_eq!(of_block(&para("Resumé", Some("da"))), Some("da"));
        assert_eq!(of_block(&para("Summary", None)), None);
        // Only the languages Scrift knows.
        assert_eq!(of_block(&para("x", Some("\"] #evil"))), None);
    }
}
