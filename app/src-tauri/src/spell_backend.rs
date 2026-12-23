//! The spell checkers Scrift asks, one per language, always told the
//! document's language directly. The webview's own spell checking guesses the
//! language from the system and the text, which in an English document on a
//! Danish PC can mean Danish.
//!
//! - Windows: the Windows spell checker (ISpellChecker), with the system's
//!   own dictionaries for the languages added in Settings.
//! - macOS: NSSpellChecker with the language given on every call.
//! - Linux: Hunspell dictionaries installed on the system, read with
//!   `spellbook`.
//!
//! On Windows and Linux a speller lives on one worker thread; on macOS on the
//! main thread (see `spell.rs`).

/// System language tags to try for a dictionary, best first. British and
/// American English are two dictionaries (see `spell.rs`).
pub fn candidates(lang: &str) -> &'static [&'static str] {
    match lang {
        "da" => &["da-DK", "da"],
        "en-GB" => &["en-GB"],
        // macOS calls American English "en".
        _ => &["en-US", "en"],
    }
}

/// Words the checker never sees: numbers, acronyms (HR, CI, ICD) and the like.
pub fn worth_checking(word: &str) -> bool {
    let letters = word.chars().filter(|c| c.is_alphabetic()).count();
    if letters == 0 || word.chars().any(|c| c.is_numeric()) {
        return false;
    }
    // ALL CAPS of two or more letters: an acronym.
    !(letters >= 2
        && word
            .chars()
            .filter(|c| c.is_alphabetic())
            .all(|c| c.is_uppercase()))
}

#[cfg(windows)]
pub use windows_impl::Speller;

#[cfg(target_os = "macos")]
pub use mac_impl::Speller;

#[cfg(all(unix, not(target_os = "macos")))]
pub use hunspell_impl::Speller;

#[cfg(windows)]
mod windows_impl {
    use windows::Win32::Globalization::{
        CORRECTIVE_ACTION_NONE, ISpellChecker, ISpellCheckerFactory, ISpellingError,
        SpellCheckerFactory,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, IEnumString,
    };
    use windows::core::{HSTRING, PWSTR};

    pub struct Speller {
        checker: ISpellChecker,
    }

    impl Speller {
        /// The Windows spell checker for this language, if Windows has a
        /// dictionary for it. Call on the speller thread only.
        pub fn new(lang: &str) -> Option<Self> {
            unsafe {
                // Once per thread; a second call is harmless (S_FALSE).
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let factory: ISpellCheckerFactory =
                    CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER).ok()?;
                for tag in super::candidates(lang) {
                    let tag = HSTRING::from(*tag);
                    if factory.IsSupported(&tag).is_ok_and(|b| b.as_bool())
                        && let Ok(checker) = factory.CreateSpellChecker(&tag)
                    {
                        return Some(Self { checker });
                    }
                }
                None
            }
        }

        /// True when the word is spelled right.
        pub fn check(&self, word: &str) -> bool {
            unsafe {
                let Ok(errors) = self.checker.Check(&HSTRING::from(word)) else {
                    return true;
                };
                let mut error: Option<ISpellingError> = None;
                while errors.Next(&mut error).is_ok() {
                    let Some(e) = error.take() else { break };
                    if e.CorrectiveAction()
                        .map(|a| a != CORRECTIVE_ACTION_NONE)
                        .unwrap_or(false)
                    {
                        return false;
                    }
                }
                true
            }
        }

        pub fn suggest(&self, word: &str) -> Vec<String> {
            let mut out = Vec::new();
            unsafe {
                let Ok(list): windows::core::Result<IEnumString> =
                    self.checker.Suggest(&HSTRING::from(word))
                else {
                    return out;
                };
                loop {
                    let mut item = [PWSTR::null()];
                    let mut fetched = 0u32;
                    if list.Next(&mut item, Some(&mut fetched)).is_err() || fetched == 0 {
                        break;
                    }
                    if let Ok(s) = item[0].to_string() {
                        out.push(s);
                    }
                    CoTaskMemFree(Some(item[0].0 as *const _));
                    if out.len() >= 8 {
                        break;
                    }
                }
            }
            out
        }
    }
}

#[cfg(target_os = "macos")]
mod mac_impl {
    use objc2_app_kit::NSSpellChecker;
    use objc2_foundation::{MainThreadMarker, NSRange, NSString};

    pub struct Speller {
        language: objc2::rc::Retained<NSString>,
    }

    fn checker() -> objc2::rc::Retained<NSSpellChecker> {
        // Scrift only uses it on the main thread (see spell.rs).
        debug_assert!(MainThreadMarker::new().is_some());
        NSSpellChecker::sharedSpellChecker()
    }

    impl Speller {
        /// NSSpellChecker for this language, if macOS has it. Main thread only.
        pub fn new(lang: &str) -> Option<Self> {
            let c = checker();
            let available: Vec<String> = c
                .availableLanguages()
                .iter()
                .map(|s| s.to_string())
                .collect();
            for tag in super::candidates(lang) {
                let mac = tag.replace('-', "_");
                if let Some(found) = available.iter().find(|a| **a == mac || **a == *tag) {
                    return Some(Self {
                        language: NSString::from_str(found),
                    });
                }
            }
            None
        }

        pub fn check(&self, word: &str) -> bool {
            let c = checker();
            let s = NSString::from_str(word);
            let mut count: isize = 0;
            let range = unsafe {
                c.checkSpellingOfString_startingAt_language_wrap_inSpellDocumentWithTag_wordCount(
                    &s,
                    0,
                    Some(&self.language),
                    false,
                    0,
                    &mut count,
                )
            };
            range.length == 0
        }

        pub fn suggest(&self, word: &str) -> Vec<String> {
            let c = checker();
            let s = NSString::from_str(word);
            let range = NSRange::new(0, s.length());
            c.guessesForWordRange_inString_language_inSpellDocumentWithTag(
                range,
                &s,
                Some(&self.language),
                0,
            )
            .map(|list| list.iter().take(8).map(|g| g.to_string()).collect())
            .unwrap_or_default()
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod hunspell_impl {
    use std::path::PathBuf;

    pub struct Speller {
        dict: spellbook::Dictionary,
    }

    /// Where Linux distributions put Hunspell dictionaries.
    fn dirs() -> Vec<PathBuf> {
        let mut d: Vec<PathBuf> = [
            "/usr/share/hunspell",
            "/usr/share/myspell",
            "/usr/share/myspell/dicts",
            "/usr/local/share/hunspell",
            "/app/share/hunspell",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        if let Some(home) = std::env::var_os("HOME") {
            d.push(PathBuf::from(home).join(".local/share/hunspell"));
        }
        d
    }

    /// Reads a dictionary. Hunspell itself skips lines it cannot read (the
    /// Danish dictionary has `"A/S"`, a slash in a word); spellbook refuses
    /// the whole file, so such lines are left out first.
    pub(super) fn load(aff: &str, mut dic: String) -> Option<spellbook::Dictionary> {
        let numeric = aff
            .lines()
            .any(|l| l.split_whitespace().collect::<Vec<_>>() == ["FLAG", "num"]);
        if numeric {
            dic = dic
                .lines()
                .enumerate()
                .filter(|(i, line)| {
                    let word = line.split(['\t', ' ']).next().unwrap_or("");
                    *i == 0
                        || word.rsplit_once('/').is_none_or(|(_, flags)| {
                            flags.chars().all(|c| c.is_ascii_digit() || c == ',')
                        })
                })
                .map(|(_, l)| l)
                .collect::<Vec<_>>()
                .join("\n");
        }
        // Anything else spellbook still cannot read: leave that line out too (a few tries).
        let mut lines: Vec<&str> = dic.lines().collect();
        for _ in 0..20 {
            match spellbook::Dictionary::new(aff, &lines.join("\n")) {
                Ok(d) => return Some(d),
                Err(e) => match e.line_number {
                    Some(n) if n >= 2 && n <= lines.len() => {
                        lines.remove(n - 1);
                    }
                    _ => return None,
                },
            }
        }
        None
    }

    impl Speller {
        /// The installed Hunspell dictionary for this language (e.g.
        /// /usr/share/hunspell/en_US.dic), if there is one.
        pub fn new(lang: &str) -> Option<Self> {
            for tag in super::candidates(lang) {
                let name = tag.replace('-', "_");
                for dir in dirs() {
                    let (aff, dic) = (
                        dir.join(format!("{name}.aff")),
                        dir.join(format!("{name}.dic")),
                    );
                    let (Ok(aff), Ok(dic)) = (std::fs::read(&aff), std::fs::read(&dic)) else {
                        continue;
                    };
                    // Older dictionaries are in Latin-1 rather than UTF-8.
                    let text = |b: Vec<u8>| {
                        String::from_utf8(b)
                            .unwrap_or_else(|e| e.into_bytes().iter().map(|&c| c as char).collect())
                    };
                    if let Some(dict) = load(&text(aff), text(dic)) {
                        return Some(Self { dict });
                    }
                }
            }
            None
        }

        pub fn check(&self, word: &str) -> bool {
            self.dict.check(word)
        }

        pub fn suggest(&self, word: &str) -> Vec<String> {
            let mut out = Vec::new();
            self.dict.suggest(word, &mut out);
            out.truncate(8);
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_numbers_and_acronyms() {
        assert!(worth_checking("cohort"));
        assert!(worth_checking("Danish"));
        assert!(worth_checking("a"));
        assert!(!worth_checking("HR"));
        assert!(!worth_checking("ICD10"));
        assert!(!worth_checking("2026"));
    }

    #[test]
    fn languages_map_to_system_tags() {
        assert_eq!(candidates("da")[0], "da-DK");
        assert_eq!(candidates("en-US")[0], "en-US");
        assert_eq!(candidates("en-GB"), ["en-GB"]);
    }
}
