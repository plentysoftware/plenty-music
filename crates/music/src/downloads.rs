//! Songs kept on the phone (0.20.4's `Downloads`): `files/downloads.json` (each song's file where it already is,
//! under `Android/data/…/files/music/`), `files/downloads_pending.txt` (what's still to come, "m " by hand, "s " smart),
//! and the smart downloads plan (`SmartPlan`).

use std::collections::HashMap;

use crate::json::{self, Obj, Out};
use crate::model::Track;
use crate::plays::{self, Play};

/// One downloaded song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The song's key.
    pub key: String,
    /// The file's full path on the phone.
    pub file: String,
    /// Its size.
    pub size: i64,
    /// Downloaded by hand (stays until removed).
    pub manual: bool,
    /// When.
    pub at: i64,
}

impl Entry {
    /// From JSON.
    pub fn from_json(o: &Obj) -> Entry {
        Entry {
            key: json::s(o, "key"),
            file: json::s(o, "file"),
            size: json::i(o, "size"),
            manual: json::b(o, "manual"),
            at: json::i(o, "at"),
        }
    }
    /// As 0.20.4 writes it.
    pub fn to_json(&self) -> Obj {
        Out::new()
            .s("key", &self.key)
            .s("file", &self.file)
            .i("size", self.size)
            .b("manual", self.manual)
            .i("at", self.at)
            .done()
    }
}

/// Reads `downloads.json` (`exists` says whether a file is still there; gone ones are left out, as 0.20.4).
pub fn read(text: &str, exists: impl Fn(&str) -> bool) -> Vec<Entry> {
    json::list(text)
        .iter()
        .map(Entry::from_json)
        .filter(|e| !e.key.is_empty() && exists(&e.file))
        .collect()
}

/// `downloads.json` as 0.20.4 writes it.
pub fn write(list: &[Entry]) -> String {
    json::list_text(list.iter().map(Entry::to_json))
}

/// Reads `downloads_pending.txt`: (key, by hand), in order.
pub fn pending_from(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for l in text.lines().filter(|l| !l.trim().is_empty()) {
        let key = l.split_once(' ').map(|(_, k)| k).unwrap_or(l).to_string();
        let manual = l.starts_with("m ");
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => e.1 = manual,
            None => out.push((key, manual)),
        }
    }
    out
}

/// `downloads_pending.txt` as 0.20.4 writes it.
pub fn pending_text(list: &[(String, bool)]) -> String {
    list.iter()
        .map(|(k, m)| format!("{}{k}", if *m { "m " } else { "s " }))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The file name a song downloads to (its key made safe, the last 120 characters).
pub fn safe_name(key: &str) -> String {
    let s: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let n = s.chars().count();
    s.chars().skip(n.saturating_sub(120)).collect()
}

/// About how big a song will be at the Downloads quality ("original" or kbps).
pub fn estimate_bytes(t: &Track, quality: &str, known: Option<i64>) -> i64 {
    if let Some(k) = known {
        return k;
    }
    let kbps = quality
        .parse::<i64>()
        .ok()
        .unwrap_or(if t.bitrate > 0 { t.bitrate } else { 900 });
    let secs = if t.duration_ms > 0 {
        t.duration_ms / 1000
    } else {
        240
    };
    kbps * 1000 / 8 * secs
}

/// Which wanted songs fit the limit ("25" songs, or "2g"), counting songs downloaded by hand against a size limit.
pub fn choose(
    wanted: &[(String, i64)],
    limit: &str,
    manual_bytes: i64,
    known: &HashMap<String, i64>,
) -> Vec<String> {
    let song_limit: Option<usize> = limit.parse().ok();
    let byte_limit = match limit.strip_suffix('g') {
        Some(g) => g.parse::<i64>().unwrap_or(2) * 1_000_000_000 - manual_bytes,
        None => i64::MAX,
    };
    let mut out: Vec<String> = Vec::new();
    let mut bytes = 0i64;
    for (key, est) in wanted {
        if out.contains(key) {
            continue;
        }
        if let Some(n) = song_limit {
            if out.len() >= n {
                break;
            }
        }
        let size = known.get(key).copied().unwrap_or(*est);
        if bytes.saturating_add(size) > byte_limit {
            continue;
        }
        out.push(key.clone());
        bytes += size;
    }
    out
}

/// Smart downloads' rules, from the settings.
#[derive(Debug, Clone, Default)]
pub struct SmartRules {
    /// Liked songs, newest first.
    pub liked: bool,
    /// Most played in the last 30 days.
    pub most: bool,
    /// New in the last 2 weeks.
    pub new: bool,
}

/// The songs smart downloads wants, in order: chosen playlists' songs first, then liked (newest first), most played
/// (this phone's plays in the last 30 days, then the server's counts), then new.
pub fn smart_wanted(
    all: &[Track],
    playlist_songs: Vec<Track>,
    rules: &SmartRules,
    log: &[Play],
    now: i64,
) -> Vec<Track> {
    let all: Vec<&Track> = all.iter().filter(|t| t.source_id != "local").collect();
    let mut wanted: Vec<Track> = playlist_songs;
    if rules.liked {
        let mut v: Vec<&Track> = all.iter().copied().filter(|t| t.liked).collect();
        v.sort_by_key(|t| std::cmp::Reverse(t.added));
        wanted.extend(v.into_iter().cloned());
    }
    if rules.most {
        let by_key: HashMap<String, &Track> = all.iter().map(|t| (t.key(), *t)).collect();
        for (p, _) in plays::top(log, now - 30 * 86_400_000, 300) {
            if let Some(t) = by_key.get(&p.key) {
                wanted.push((*t).clone());
            }
        }
        let mut v: Vec<&Track> = all.iter().copied().filter(|t| t.play_count > 0).collect();
        v.sort_by_key(|t| std::cmp::Reverse(t.play_count));
        wanted.extend(v.into_iter().take(200).cloned());
    }
    if rules.new {
        let mut v: Vec<&Track> = all
            .iter()
            .copied()
            .filter(|t| t.added > now - 14 * 86_400_000)
            .collect();
        v.sort_by_key(|t| std::cmp::Reverse(t.added));
        wanted.extend(v.into_iter().cloned());
    }
    wanted
}

/// "1.2 GB", "148 MB".
pub fn size_words(bytes: i64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{} MB", (bytes as f64 / 1e6).round() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 0.20.4's SmartPlanTest
    #[test]
    fn song_limit() {
        let wanted: Vec<(String, i64)> = (1..=10).map(|i| (format!("k{i}"), 5_000_000)).collect();
        assert_eq!(
            choose(&wanted, "3", 0, &HashMap::new()),
            vec!["k1", "k2", "k3"]
        );
    }

    #[test]
    fn byte_limit_counts_manual_downloads() {
        let wanted: Vec<(String, i64)> = (1..=10).map(|i| (format!("k{i}"), 300_000_000)).collect();
        assert_eq!(
            choose(&wanted, "1g", 500_000_000, &HashMap::new()),
            vec!["k1"]
        );
    }

    #[test]
    fn no_repeats_and_skips_too_big() {
        let w = vec![
            ("a".to_string(), 1),
            ("a".to_string(), 1),
            ("b".to_string(), 1),
        ];
        assert_eq!(choose(&w, "25", 0, &HashMap::new()), vec!["a", "b"]);
        let w = vec![
            ("big".to_string(), 2_000_000_000),
            ("small".to_string(), 10),
        ];
        assert_eq!(choose(&w, "1g", 0, &HashMap::new()), vec!["small"]);
    }

    #[test]
    fn files_round_trip() {
        let text = r#"[{"key":"a|1","file":"/storage/emulated/0/Android/data/org.plentysoftware.music/files/music/a_1","size":4000000,"manual":true,"at":1700000000000}]"#;
        let list = read(text, |_| true);
        assert_eq!(write(&list), text);
        assert!(read(text, |_| false).is_empty());
        let p = pending_from("m a|1\ns b|2\n\n");
        assert_eq!(
            p,
            vec![("a|1".to_string(), true), ("b|2".to_string(), false)]
        );
        assert_eq!(pending_text(&p), "m a|1\ns b|2");
        assert_eq!(safe_name("a|1 x/y"), "a_1_x_y");
    }

    #[test]
    fn estimates() {
        let t = Track {
            duration_ms: 200_000,
            bitrate: 320,
            ..Track::default()
        };
        assert_eq!(estimate_bytes(&t, "original", None), 320 * 1000 / 8 * 200);
        assert_eq!(estimate_bytes(&t, "128", None), 128 * 1000 / 8 * 200);
        assert_eq!(size_words(1_200_000_000), "1.2 GB");
    }
}
