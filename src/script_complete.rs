//! Suggestions while typing a script: after `sprite.` its properties and
//! functions, after `params.` the script's params, otherwise the global
//! functions and Rhai's keywords. The words come from the reference
//! ([`crate::script_editor::API`]), so the two can't disagree.

use std::sync::OnceLock;

use crate::script_editor::{tokens, Tok, API};

#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    /// What the list shows, e.g. `get(x, y)`.
    pub label: String,
    /// The name it completes, e.g. `get`.
    pub name: String,
    /// What replaces the typed word, e.g. `get(`.
    pub insert: String,
    pub about: String,
    /// A `sprite.` property or function.
    pub member: bool,
}

/// What to suggest, and where the word being typed starts (in chars).
#[derive(Clone, Debug, PartialEq)]
pub struct Suggest {
    pub start: usize,
    pub items: Vec<Completion>,
    pub selected: usize,
}

const KEYWORDS: [&str; 13] = [
    "let", "const", "for", "in", "if", "else", "while", "loop", "fn", "return", "break",
    "continue", "true",
];

/// Split at commas outside brackets: `a(x, y), b` → `a(x, y)`, `b`.
fn parts(sig: &str) -> Vec<&str> {
    let (mut depth, mut from, mut out) = (0, 0, Vec::new());
    for (i, c) in sig.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(sig[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(sig[from..].trim());
    out
}

/// Everything there is to suggest.
pub fn vocabulary() -> &'static [Completion] {
    static WORDS: OnceLock<Vec<Completion>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let mut out: Vec<Completion> = Vec::new();
        for (group, sig, _, about) in API {
            if matches!(*group, "Rhai" | "Header") {
                continue;
            }
            for part in parts(sig) {
                let (member, rest) = match part.strip_prefix("sprite.") {
                    Some(r) => (true, r),
                    None => (false, part),
                };
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if name.is_empty() || rest.starts_with("params") {
                    continue;
                }
                let call = rest[name.len()..].starts_with('(');
                let c = Completion {
                    label: rest.to_string(),
                    insert: if call {
                        format!("{name}(")
                    } else {
                        name.clone()
                    },
                    name,
                    about: about.to_string(),
                    member,
                };
                if !out
                    .iter()
                    .any(|o| o.label == c.label && o.member == c.member)
                {
                    out.push(c);
                }
            }
        }
        for name in ["sprite", "params"] {
            out.push(Completion {
                label: name.into(),
                name: name.into(),
                insert: name.into(),
                about: if name == "sprite" {
                    "The sprite being edited".into()
                } else {
                    "The script's params".into()
                },
                member: false,
            });
        }
        for k in KEYWORDS {
            out.push(Completion {
                label: k.into(),
                name: k.into(),
                insert: k.into(),
                about: "Rhai".into(),
                member: false,
            });
        }
        out
    })
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// What to suggest with the text cursor at `cursor` (in chars), given
/// the script's param names; none inside comments and strings, or when
/// there's nothing useful to say.
pub fn suggest(text: &str, cursor: usize, params: &[String]) -> Option<Suggest> {
    let at = text
        .char_indices()
        .nth(cursor)
        .map_or(text.len(), |(i, _)| i);
    let before = &text[..at];
    if at > 0 {
        let inside = tokens(text)
            .into_iter()
            .find(|(r, _)| r.start < at && at <= r.end)
            .map(|(_, t)| t);
        if matches!(inside, Some(Tok::Comment | Tok::Header | Tok::Str)) {
            return None;
        }
    }
    let word_len = before.chars().rev().take_while(|c| is_word(*c)).count();
    let word_start = before.len()
        - before
            .chars()
            .rev()
            .take(word_len)
            .map(char::len_utf8)
            .sum::<usize>();
    let word = &before[word_start..];
    if word.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let owner = before[..word_start].strip_suffix('.').map(|b| {
        let n = b.chars().rev().take_while(|c| is_word(*c)).count();
        &b[b.len() - n..]
    });
    let lower = word.to_lowercase();
    let fits = |name: &str| name.to_lowercase().starts_with(&lower) && name != word;
    let items: Vec<Completion> = match owner {
        Some("sprite") => vocabulary()
            .iter()
            .filter(|c| c.member && fits(&c.name))
            .cloned()
            .collect(),
        Some("params") => params
            .iter()
            .filter(|p| fits(p))
            .map(|p| Completion {
                label: p.clone(),
                name: p.clone(),
                insert: p.clone(),
                about: "A param".into(),
                member: false,
            })
            .collect(),
        Some(_) => return None,
        None if word.chars().count() < 2 => return None,
        None => vocabulary()
            .iter()
            .filter(|c| !c.member && fits(&c.name))
            .cloned()
            .collect(),
    };
    let items: Vec<Completion> = items.into_iter().take(60).collect();
    (!items.is_empty()).then(|| Suggest {
        start: cursor - word.chars().count(),
        items,
        selected: 0,
    })
}

/// `text` with the word at `s.start..cursor` replaced by item `i`, and
/// where the cursor goes (in chars).
pub fn accept(text: &str, cursor: usize, s: &Suggest, i: usize) -> (String, usize) {
    let item = &s.items[i.min(s.items.len() - 1)];
    let byte = |c: usize| text.char_indices().nth(c).map_or(text.len(), |(b, _)| b);
    let (from, to) = (byte(s.start), byte(cursor));
    let out = format!("{}{}{}", &text[..from], item.insert, &text[to..]);
    (out, s.start + item.insert.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        suggest(text, text.chars().count(), &["size".into(), "ink".into()])
            .map(|s| s.items.into_iter().map(|c| c.label).collect())
            .unwrap_or_default()
    }

    #[test]
    fn sprite_members_after_the_dot() {
        let all = names("let a = sprite.");
        assert!(all.contains(&"width".to_string()));
        assert!(
            all.contains(&"fill_rect(x, y, w, h, colour)".to_string()),
            "{all:?}"
        );
        assert_eq!(names("sprite.fill_r"), ["fill_rect(x, y, w, h, colour)"]);
        assert!(names("sprite.get").iter().all(|l| l.starts_with("get")));
        assert!(
            !names("sprite.").contains(&"rgb(r, g, b)".to_string()),
            "globals aren't members"
        );
    }

    #[test]
    fn params_globals_and_keywords() {
        assert_eq!(names("params.i"), ["ink"]);
        assert_eq!(names("let c = rg"), ["rgb(r, g, b)", "rgba(r, g, b, a)"]);
        assert!(names("x = r").is_empty(), "one letter isn't enough");
        assert!(names("whi").contains(&"while".to_string()));
        assert!(names("sprite.width").is_empty(), "already typed in full");
        assert!(names("other.wi").is_empty(), "unknown objects");
    }

    #[test]
    fn not_in_comments_or_strings() {
        assert!(names("// sprite.").is_empty());
        assert!(names("print(\"sprite.").is_empty());
        assert!(names("let n = 12").is_empty());
    }

    #[test]
    fn accepting_replaces_the_word() {
        let text = "let é = sprite.fi + 1";
        let cursor = "let é = sprite.fi".chars().count();
        let s = suggest(text, cursor, &[]).unwrap();
        let i = s.items.iter().position(|c| c.name == "fill_rect").unwrap();
        let (out, at) = accept(text, cursor, &s, i);
        assert_eq!(out, "let é = sprite.fill_rect( + 1");
        assert_eq!(at, "let é = sprite.fill_rect(".chars().count());
    }
}
