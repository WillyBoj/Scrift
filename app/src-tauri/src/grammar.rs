//! Grammar and style checking. The editor sends the paragraphs that changed
//! and gets back, for each, the problems found in it with suggested fixes.
//!
//! The checker is Scrift's own (English and Danish), in
//! `scrift_core::grammar`. It runs on this computer; the text never goes
//! online. Spelling is left to the spell checker (`spell.rs`).
//!
//! Offsets are in UTF-16 code units, as JavaScript counts them.

use scrift_core::grammar::Issue;
use scrift_core::proofing::consistency::{self, Paragraph};
use scrift_core::proofing::english::English;
use serde::Deserialize;

/// Problems in each of `texts` (paragraphs), in the document's language
/// ("en" or "da").
#[tauri::command]
pub async fn grammar_check(
    language: String,
    texts: Vec<String>,
) -> Result<Vec<Vec<Issue>>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        texts
            .iter()
            .map(|t| scrift_core::grammar::check(&language, t))
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// A paragraph for the checks across the document.
#[derive(Deserialize)]
pub struct DocParagraph {
    language: String,
    text: String,
}

/// Things written in two ways in the same document, in each paragraph.
#[tauri::command]
pub async fn consistency_check(
    paragraphs: Vec<DocParagraph>,
    english: String,
) -> Result<Vec<Vec<Issue>>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paragraphs: Vec<Paragraph> = paragraphs
            .into_iter()
            .map(|p| Paragraph {
                language: p.language,
                text: p.text,
            })
            .collect();
        consistency::check(&paragraphs, English::from_setting(&english))
    })
    .await
    .map_err(|e| e.to_string())
}
