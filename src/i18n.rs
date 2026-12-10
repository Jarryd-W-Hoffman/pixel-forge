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
//! little at a time. [`trf`] does the same for text with values in it,
//! named in braces, which a translation may put in any order:
//!
//! ```json
//! { "Saved {file}": "{file} gespeichert" }
//! ```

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

/// [`tr`] for text with values: `trf("Saved {file}", &[("file", &path)])`.
pub fn trf(english: &str, values: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = tr(english).to_string();
    for (name, value) in values {
        out = out.replace(&format!("{{{name}}}"), &value.to_string());
    }
    out
}

/// One of two texts, for `n` of something: `one` for 1, else `many`.
/// Both may use `{n}`, and `values` like [`trf`]'s.
pub fn plural(
    n: usize,
    one: &str,
    many: &str,
    values: &[(&str, &dyn std::fmt::Display)],
) -> String {
    let mut all: Vec<(&str, &dyn std::fmt::Display)> = vec![("n", &n)];
    all.extend_from_slice(values);
    trf(if n == 1 { one } else { many }, &all)
}

/// The `{name}`s in a text.
#[cfg(test)]
fn placeholders(text: &str) -> Vec<&str> {
    let mut found: Vec<&str> = text
        .split('{')
        .skip(1)
        .filter_map(|p| p.split_once('}').map(|(n, _)| n))
        .collect();
    found.sort_unstable();
    found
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
    fn translations_keep_the_values() {
        let s = trf("{a} and {b}", &[("a", &1), ("b", &"x")]);
        assert_eq!(s, "1 and x", "untranslated text still fills in");
        assert_eq!(plural(1, "{n} cat", "{n} cats", &[]), "1 cat");
        assert_eq!(plural(3, "{n} cat", "{n} cats", &[]), "3 cats");
        for l in &LANGUAGES[1..] {
            for (en, tr) in &tables()[LANGUAGES.iter().position(|x| x.code == l.code).unwrap()] {
                assert_eq!(
                    placeholders(en),
                    placeholders(tr),
                    "{}: {en:?} → {tr:?}",
                    l.code
                );
            }
        }
    }

    /// Text the source asks to translate (`tr("…")`, `trf("…"`) has a
    /// translation in every language.
    #[test]
    fn every_wrapped_string_is_translated() {
        let de: HashMap<String, String> = serde_json::from_str(LANGUAGES[1].source).unwrap();
        let known: std::collections::HashSet<String> =
            de.keys().map(|k| format!("{k:?}")).collect();
        let mut missing = Vec::new();
        for e in std::fs::read_dir("src").unwrap().flatten() {
            let text = std::fs::read_to_string(e.path())
                .unwrap_or_default()
                .replace("\r\n", "\n");
            // not the tests' own text
            let text = text
                .split("#[cfg(test)]\nmod tests")
                .next()
                .unwrap_or_default();
            let code: String = text
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .flat_map(|l| [l, "\n"])
                .collect();
            // tr("…") and trf("…": the first text; plural(n, "…", "…" and
            // tr(match …) and tr(if …): every text inside
            for call in ["tr(", "trf(", "plural("] {
                for (at, _) in code.match_indices(call) {
                    let before = code[..at].chars().next_back();
                    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue; // push_str(" and the like
                    }
                    let open = at + call.len() - 1;
                    let args = &code[open..open + closing(&code[open..])];
                    let inner = args[1..].trim_start();
                    let branches = inner.starts_with("match") || inner.starts_with("if ");
                    let first_only = call != "plural(" && !branches;
                    if call != "plural(" && first_only && !inner.starts_with('"') {
                        continue; // tr(some_variable)
                    }
                    for (k, lit) in literals(args).into_iter().enumerate() {
                        if (first_only && k > 0) || (call == "plural(" && k > 1) {
                            break;
                        }
                        // a string continued over lines with a trailing backslash
                        let lit = lit
                            .split("\\\n")
                            .enumerate()
                            .map(|(i, part)| if i == 0 { part } else { part.trim_start() })
                            .collect::<String>();
                        if !known.contains(&lit) {
                            missing.push(lit);
                        }
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "{} not translated: {missing:?}",
            missing.len()
        );
    }

    /// Where the bracket opening `s` closes (strings skipped).
    fn closing(s: &str) -> usize {
        let (mut depth, mut in_str, mut esc) = (0, false, false);
        for (i, c) in s.char_indices() {
            if in_str {
                match (esc, c) {
                    (true, _) => esc = false,
                    (_, '\\') => esc = true,
                    (_, '"') => in_str = false,
                    _ => {}
                }
                continue;
            }
            match c {
                '"' => in_str = true,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return i + 1;
                    }
                }
                _ => {}
            }
        }
        s.len()
    }

    /// The string literals in `s`, quotes and escapes as written.
    fn literals(s: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut chars = s.chars().peekable();
        let mut prev = ' ';
        while let Some(c) = chars.next() {
            // not char literals like '"'
            if c == '"' && prev != '\'' {
                let mut lit = String::from("\"");
                while let Some(c) = chars.next() {
                    lit.push(c);
                    if c == '\\' {
                        lit.extend(chars.next());
                    } else if c == '"' {
                        break;
                    }
                }
                out.push(lit);
            }
            prev = c;
        }
        out
    }

    #[test]
    fn every_translated_string_is_used() {
        // the English keys are text the source shows: a stale key means
        // its English changed and the translation must follow
        let source: String = std::fs::read_dir("src")
            .unwrap()
            .flatten()
            .map(|e| {
                std::fs::read_to_string(e.path())
                    .unwrap_or_default()
                    .replace("\r\n", "\n")
            })
            .collect();
        // join strings continued over lines with a trailing backslash
        let source = source
            .split("\\\n")
            .enumerate()
            .map(|(i, part)| if i == 0 { part } else { part.trim_start() })
            .collect::<String>();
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
