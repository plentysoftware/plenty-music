//! Music's words (`words/en.json`): every word the engine and the app give a person that isn't Plenty Core's.
//! 0.20.4 kept its words in its Kotlin; they're carried here word for word, with the handover's new ones.

use std::collections::HashMap;
use std::sync::OnceLock;

fn read(text: &str) -> HashMap<String, String> {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.get("words").and_then(|w| w.as_object()).cloned())
        .map(|o| {
            o.into_iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn table() -> &'static HashMap<String, String> {
    static T: OnceLock<HashMap<String, String>> = OnceLock::new();
    T.get_or_init(|| read(include_str!("../words/en.json")))
}

/// Whether there's a word for `key`.
pub fn has(key: &str) -> bool {
    table().contains_key(key)
}

/// A word by its key. A missing key gives the key itself (a mistake a test catches, never a crash).
pub fn w(key: &str) -> String {
    table().get(key).cloned().unwrap_or_else(|| key.to_string())
}

/// A word with its blanks filled: `%1$s`, `%2$d`… by number, then plain `%s` and `%d` in turn.
pub fn fill(key: &str, args: &[&str]) -> String {
    fill_text(&w(key), args)
}

/// [`fill`] for text already looked up.
pub fn fill_text(text: &str, args: &[&str]) -> String {
    let mut s = text.to_string();
    let mut numbered = false;
    for (i, a) in args.iter().enumerate() {
        for f in ["s", "d"] {
            let mark = format!("%{}${f}", i + 1);
            if s.contains(&mark) {
                numbered = true;
                s = s.replace(&mark, a);
            }
        }
    }
    if numbered {
        return s;
    }
    let mut out = String::with_capacity(s.len());
    let mut next = args.iter();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' && matches!(chars.peek(), Some('s') | Some('d')) {
            chars.next();
            out.push_str(next.next().copied().unwrap_or(""));
        } else {
            out.push(c);
        }
    }
    out
}

/// A counted word: `key#one` for 1, else `key#other`, with the number filled in.
pub fn count(key: &str, n: i64) -> String {
    let k = if n == 1 {
        format!("{key}#one")
    } else {
        format!("{key}#other")
    };
    fill(&k, &[&n.to_string()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_fill_and_count() {
        assert_eq!(w("app_name"), "Plenty Music");
        assert_eq!(count("mu_songs_n", 1), "1 song");
        assert_eq!(count("mu_songs_n", 24), "24 songs");
        assert_eq!(
            fill("mu_sleep_stops_in", &["25 min"]),
            "Sleep timer: stops in 25 min"
        );
        assert_eq!(w("nope_never"), "nope_never");
    }

    #[test]
    fn every_word_is_plain() {
        for (k, v) in table() {
            assert!(!v.trim().is_empty(), "{k}");
            assert!(!v.to_lowercase().contains("users"), "{k}: say people");
        }
    }
}
