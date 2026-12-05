//! Puts the document body under its layout's set and show rules.

use crate::layout::{self, Layout};

/// The body in the default design (Paper), in English.
pub fn paper(body: &str) -> String {
    paper_in(body, "en")
}

/// The body in the default design (Paper), in the given document language
/// (`"en"` or `"da"`). The language decides hyphenation and words such as
/// "Figure"/"Figur".
pub fn paper_in(body: &str, lang: &str) -> String {
    document(body, &Layout::default(), lang)
}

/// The body in the given layout and language.
pub fn document(body: &str, layout: &Layout, lang: &str) -> String {
    format!("{}\n{body}", layout::setup(layout, lang))
}
