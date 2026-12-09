//! Translations. The interface is written in English, and each language
//! is a JSON file in `assets/lang` mapping English text to its
//! translation:
//!
//! ```json
//! { "File": "Datei", "Save": "Speichern" }
//! ```
//!
//! [`tr`] looks text up in the chosen language, falling back to the
//! English for anything not translated yet, so a language can be added a
//! little at a time.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// A language Pixel Forge can show.
pub struct Language {
    /// Its code, as settings store it: `en`, `de`.
    pub code: &'static str,
    /// Its name, in itself.
    pub name: &'static str,
    source: &'static str,
}

pub const LANGUAGES: [Language; 4] = [
    Language {
        code: "en",
        name: "English",
        source: "{}",
    },
    Language {
        code: "de",
        name: "Deutsch",
        source: include_str!("../assets/lang/de.json"),
    },
    Language {
        code: "es",
        name: "Español",
        source: include_str!("../assets/lang/es.json"),
    },
    Language {
        code: "fr",
        name: "Français",
        source: include_str!("../assets/lang/fr.json"),
    },
];

static TABLES: OnceLock<Vec<HashMap<String, String>>> = OnceLock::new();
static CURRENT: AtomicUsize = AtomicUsize::new(0);

fn tables() -> &'static [HashMap<String, String>] {
    TABLES.get_or_init(|| {
        LANGUAGES
            .iter()
            .map(|l| serde_json::from_str(l.source).unwrap_or_default())
            .collect()
    })
}

/// Show the interface in the language with this code (English if it's
/// not one we have).
pub fn set_language(code: &str) {
    let i = LANGUAGES.iter().position(|l| l.code == code).unwrap_or(0);
    CURRENT.store(i, Ordering::Relaxed);
}

/// `english`, in the current language.
pub fn tr(english: &str) -> &str {
    let i = CURRENT.load(Ordering::Relaxed);
    if i == 0 {
        return english;
    }
    tables()[i]
        .get(english)
        .map(String::as_str)
        .unwrap_or(english)
}

/// How much of the interface a language covers: translated / known.
pub fn coverage(code: &str) -> (usize, usize) {
    let i = LANGUAGES.iter().position(|l| l.code == code).unwrap_or(0);
    let all = tables()
        .iter()
        .skip(1)
        .flat_map(|t| t.keys())
        .collect::<std::collections::HashSet<_>>();
    if i == 0 {
        return (all.len(), all.len());
    }
    (tables()[i].len(), all.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_files_parse_and_cover_the_same_text() {
        for (l, source) in LANGUAGES.iter().map(|l| (l, l.source)) {
            let parsed: Result<HashMap<String, String>, _> = serde_json::from_str(source);
            assert!(parsed.is_ok(), "{} doesn't parse", l.code);
            assert!(
                parsed.unwrap().values().all(|v| !v.trim().is_empty()),
                "{}",
                l.code
            );
        }
        // every translated language has every string
        let (_, all) = coverage("de");
        for l in &LANGUAGES[1..] {
            assert_eq!(
                coverage(l.code),
                (all, all),
                "{} is missing strings",
                l.code
            );
        }
    }

    #[test]
    fn every_translated_string_is_used() {
        // the English keys are text the source shows: a stale key means
        // its English changed and the translation must follow
        let source: String = std::fs::read_dir("src")
            .unwrap()
            .flatten()
            .map(|e| std::fs::read_to_string(e.path()).unwrap_or_default())
            .collect();
        let de: HashMap<String, String> = serde_json::from_str(LANGUAGES[1].source).unwrap();
        let stale: Vec<&String> = de
            .keys()
            .filter(|k| !source.contains(&format!("{k:?}")))
            .collect();
        assert!(
            stale.is_empty(),
            "translated but not in the source: {stale:?}"
        );
    }
}
