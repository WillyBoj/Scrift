//! Grammar and style checking. The editor sends the paragraphs that changed
//! and gets back, for each, the problems found in it with suggested fixes.
//!
//! Two checkers, both on this computer:
//!
//! - **Scrift's own** (English and Danish), in `scrift_core::grammar`. It
//!   needs no setup and is the default.
//! - **LanguageTool**, when the user chooses it in Review → Grammar
//!   settings: a LanguageTool server running on this computer. Only
//!   addresses on this computer are accepted, so the text never goes online.
//!
//! Spelling is left to the spell checker (`spell.rs`), so neither checker
//! reports misspelled words here.
//!
//! Offsets are in UTF-16 code units, as JavaScript counts them.

use scrift_core::grammar::Issue;
use scrift_core::proofing::consistency::{self, Paragraph};
use scrift_core::proofing::english::English;
use serde::Deserialize;

/// Problems in each of `texts` (paragraphs), in the document's language
/// ("en" or "da"; `english` is "gb", "us" or "" for either). `server` is a LanguageTool server's address; without
/// one, Scrift's own checker is used.
#[tauri::command]
pub async fn grammar_check(
    language: String,
    english: String,
    texts: Vec<String>,
    server: Option<String>,
) -> Result<Vec<Vec<Issue>>, String> {
    tauri::async_runtime::spawn_blocking(move || match server.filter(|s| !s.trim().is_empty()) {
        Some(url) => languagetool(&url, &language, &english, &texts),
        None => Ok(texts
            .iter()
            .map(|t| scrift_core::grammar::check(&language, t))
            .collect()),
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A paragraph for the checks across the document.
#[derive(Deserialize)]
pub struct DocParagraph {
    language: String,
    text: String,
}

/// Things written in two ways in the same document, in each paragraph.
/// Always Scrift's own checker: LanguageTool sees one text at a time.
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

// ---- LanguageTool ----

#[derive(Deserialize)]
struct LtAnswer {
    matches: Vec<LtMatch>,
}

#[derive(Deserialize)]
struct LtMatch {
    message: String,
    offset: usize,
    length: usize,
    #[serde(default)]
    replacements: Vec<LtReplacement>,
    rule: LtRule,
}

#[derive(Deserialize)]
struct LtReplacement {
    value: String,
}

#[derive(Deserialize)]
struct LtRule {
    id: String,
    #[serde(default, rename = "issueType")]
    issue_type: String,
}

/// The paragraphs are sent together, a blank line between them, in as few
/// requests as a size limit allows.
const BATCH_BYTES: usize = 15_000;

fn languagetool(
    server: &str,
    language: &str,
    english: &str,
    texts: &[String],
) -> Result<Vec<Vec<Issue>>, String> {
    let url = check_url(server)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .user_agent("Scrift")
        // Stay on this computer: never follow a redirect elsewhere.
        .max_redirects(0)
        .build()
        .into();
    let lang = match (language, English::from_setting(english)) {
        ("da", _) => "da-DK",
        (_, English::British) => "en-GB",
        (_, English::American) => "en-US",
        // English without a variant: LanguageTool then has no opinion on
        // British or American spelling.
        _ => "en",
    };
    let mut out: Vec<Vec<Issue>> = vec![Vec::new(); texts.len()];
    for batch in batches(texts) {
        // The joined text, and where each paragraph starts in it (UTF-16).
        let mut text = String::new();
        let mut starts = Vec::new();
        let mut at = 0;
        for &i in &batch {
            if !text.is_empty() {
                text.push_str("\n\n");
                at += 2;
            }
            starts.push((i, at, at + texts[i].encode_utf16().count()));
            text.push_str(&texts[i]);
            at = starts.last().unwrap().2;
        }
        if text.trim().is_empty() {
            continue;
        }
        let body = agent
            .post(&url)
            .send_form([("text", text.as_str()), ("language", lang)])
            .map_err(|e| lt_error(&e, server))?
            .body_mut()
            .read_to_string()
            .map_err(|e| lt_error(&e, server))?;
        let answer: LtAnswer = serde_json::from_str(&body)
            .map_err(|_| "LanguageTool gave an answer Scrift could not read".to_string())?;
        collect(answer, &starts, &mut out);
    }
    Ok(out)
}

/// Sorts LanguageTool's matches for a joined text into its paragraphs.
/// `starts`: (paragraph index, start, end) in the joined text.
fn collect(answer: LtAnswer, starts: &[(usize, usize, usize)], out: &mut [Vec<Issue>]) {
    for m in answer.matches {
        if m.rule.issue_type == "misspelling" || m.length == 0 {
            continue;
        }
        let (from, to) = (m.offset, m.offset + m.length);
        let Some(&(i, start, _)) = starts.iter().find(|(_, s, e)| from >= *s && to <= *e) else {
            continue;
        };
        out[i].push(Issue {
            from: from - start,
            to: to - start,
            message: m.message,
            kind: match m.rule.issue_type.as_str() {
                "style" | "register" | "locale-violation" | "typographical" | "whitespace" => {
                    "style"
                }
                _ => "grammar",
            },
            suggestions: m
                .replacements
                .into_iter()
                .take(5)
                .map(|r| r.value)
                .collect(),
            rule: format!("lt:{}", m.rule.id),
        });
    }
}

/// Groups paragraph indexes so each request stays under the size limit. A
/// paragraph longer than the limit on its own is not checked.
fn batches(texts: &[String]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut size = 0;
    for (i, t) in texts.iter().enumerate() {
        if t.len() > BATCH_BYTES || t.trim().is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(last) if size + t.len() + 2 <= BATCH_BYTES => {
                last.push(i);
                size += t.len() + 2;
            }
            _ => {
                out.push(vec![i]);
                size = t.len();
            }
        }
    }
    out
}

/// The check address for a server on this computer: "http://localhost:8081"
/// → "http://localhost:8081/v2/check". Other computers are refused, so the
/// text is never sent over the internet.
fn check_url(server: &str) -> Result<String, String> {
    let s = server.trim().trim_end_matches('/');
    let rest = s
        .strip_prefix("http://")
        .or_else(|| s.strip_prefix("https://"))
        .ok_or("The LanguageTool address must start with http://")?;
    let host = rest.split('/').next().unwrap_or("");
    let host = match host.rsplit_once(':') {
        Some((h, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        _ => host,
    };
    if !matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
        return Err("LanguageTool must run on this computer (localhost)".into());
    }
    Ok(if s.ends_with("/v2/check") {
        s.to_string()
    } else if s.ends_with("/v2") {
        format!("{s}/check")
    } else {
        format!("{s}/v2/check")
    })
}

fn lt_error(e: &ureq::Error, server: &str) -> String {
    match e {
        ureq::Error::StatusCode(429) => {
            "LanguageTool is busy (too many checks this minute). Scrift tries again shortly.".into()
        }
        ureq::Error::StatusCode(413) => "The text was too long for LanguageTool.".into(),
        ureq::Error::StatusCode(code) => format!("LanguageTool answered with error {code}."),
        _ => format!("Could not reach LanguageTool at {}.", server.trim()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_addresses() {
        assert_eq!(
            check_url("http://localhost:8081").unwrap(),
            "http://localhost:8081/v2/check"
        );
        assert_eq!(
            check_url("http://127.0.0.1:8081/").unwrap(),
            "http://127.0.0.1:8081/v2/check"
        );
        assert_eq!(
            check_url("http://[::1]:8081/v2").unwrap(),
            "http://[::1]:8081/v2/check"
        );
        assert!(check_url("localhost:8081").is_err());
        // Nothing goes online.
        assert!(check_url("https://api.languagetool.org").is_err());
        assert!(check_url("http://localhost.evil.com:8081").is_err());
        assert!(check_url("http://evil.com/localhost").is_err());
    }

    #[test]
    fn languagetool_answers() {
        // Two paragraphs sent as "Jeg har en hus.\n\nHan gik hjem , og sov."
        let json = r#"{"matches":[
          {"message":"Forkert køn","offset":8,"length":6,"replacements":[{"value":"et hus"}],
           "rule":{"id":"DA_GENUS","issueType":"grammar"}},
          {"message":"Stavefejl","offset":4,"length":3,"replacements":[{"value":"hat"}],
           "rule":{"id":"HUNSPELL_RULE","issueType":"misspelling"}},
          {"message":"Mellemrum før komma","offset":29,"length":2,"replacements":[{"value":","}],
           "rule":{"id":"COMMA_WHITESPACE","issueType":"whitespace"}}]}"#;
        let answer: LtAnswer = serde_json::from_str(json).unwrap();
        let mut out = vec![Vec::new(), Vec::new()];
        collect(answer, &[(0, 0, 15), (1, 17, 39)], &mut out);
        assert_eq!(out[0].len(), 1);
        assert_eq!(
            (out[0][0].from, out[0][0].to, out[0][0].kind),
            (8, 14, "grammar")
        );
        assert_eq!(out[0][0].suggestions, ["et hus"]);
        assert_eq!(
            (out[1][0].from, out[1][0].to, out[1][0].kind),
            (12, 14, "style")
        );
    }

    #[test]
    fn batches_stay_under_the_limit() {
        let texts: Vec<String> = vec![
            "a".repeat(9000),
            "b".repeat(9000),
            "".into(),
            "c".repeat(20_000),
            "d".into(),
        ];
        assert_eq!(batches(&texts), vec![vec![0], vec![1, 4]]);
    }
}
