//! Whether two songs are the same song (0.20.4's `Match`): for merging sources, Listen ("is it in my library?") and
//! playlist import. Exact ids first (ISRC, MusicBrainz), then title, artist and length with a score, so a near miss
//! can be shown for checking instead of guessed.

use std::collections::HashMap;

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

use crate::model::Track;

/// Lower case, no accents, "&" as "and", no punctuation, single spaces.
pub fn norm(s: &str) -> String {
    let lower = s.to_lowercase();
    let no_accents: String = lower.nfd().filter(|c| !is_combining_mark(*c)).collect();
    let replaced = no_accents.replace('&', " and ");
    let mut out = String::with_capacity(replaced.len());
    let mut space = false;
    for c in replaced.chars() {
        if c.is_alphanumeric() {
            out.push(c);
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim().to_string()
}

fn strip_brackets(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '(' | '[' => {
                depth += 1;
                out.push(' ');
            }
            ')' | ']' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Cuts at the first whole word "feat", "feat.", "ft", "ft.", "featuring" or "with" (and everything after).
fn strip_feat(s: &str) -> String {
    let lower: Vec<char> = s.chars().collect();
    let words = ["featuring", "feat", "with", "ft"];
    let mut i = 0;
    while i < lower.len() {
        let before_ok = i == 0 || lower.get(i - 1).map(|c| !is_word_char(*c)).unwrap_or(true);
        if before_ok {
            for w in words {
                let wc: Vec<char> = w.chars().collect();
                let end = i + wc.len();
                if end <= lower.len() && lower.get(i..end) == Some(wc.as_slice()) {
                    let after_ok = lower.get(end).map(|c| !is_word_char(*c)).unwrap_or(true);
                    if after_ok {
                        return lower
                            .get(..i)
                            .map(|x| x.iter().collect())
                            .unwrap_or_default();
                    }
                }
            }
        }
        i += 1;
    }
    s.to_string()
}

/// Cuts " - Remastered 2011", " - Radio Edit", " - Live"… and everything after.
fn strip_extra(s: &str) -> String {
    let extras = [
        "remastered",
        "remaster",
        "single version",
        "radio edit",
        "mono",
        "stereo",
        "live",
        "edit",
        "version",
    ];
    let mut from = 0;
    while let Some(p) = s.get(from..).and_then(|t| t.find(" - ")) {
        let at = from + p;
        let rest = s.get(at + 3..).unwrap_or("").trim_start();
        let rest_no_year = {
            let digits: String = rest.chars().take(4).collect();
            if digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit()) {
                rest.get(4..).unwrap_or("").trim_start()
            } else {
                rest
            }
        };
        if extras.iter().any(|e| rest.starts_with(e))
            || (rest_no_year.len() != rest.len() && rest_no_year.starts_with("remaster"))
        {
            return s.get(..at).unwrap_or("").to_string();
        }
        from = at + 3;
    }
    s.to_string()
}

/// The title without "(Remastered 2011)", "- Radio Edit" or "feat. X".
pub fn core_title(s: &str) -> String {
    norm(&strip_feat(&strip_extra(&strip_brackets(
        &s.to_lowercase(),
    ))))
}

/// The main artist: "A feat. B", "A & B", "A, B" → "a".
pub fn main_artist(s: &str) -> String {
    let no_feat = strip_feat(&s.to_lowercase());
    let first = no_feat
        .split([',', ';', '/', '&', '×'])
        .next()
        .unwrap_or("")
        .to_string();
    norm(&first)
}

/// The key two songs share when they're the same song.
pub fn key(artist: &str, title: &str) -> String {
    format!("{}|{}", main_artist(artist), core_title(title))
}

/// Sorting that ignores "The", "A" and case.
pub fn sort_key(s: &str) -> String {
    let n = norm(s);
    let n = n.strip_prefix("the ").unwrap_or(&n).to_string();
    n.strip_prefix("a ").unwrap_or(&n).to_string()
}

/// How sure a match is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// The same song.
    Exact,
    /// Very likely.
    Close,
    /// Worth checking.
    Unsure,
    /// Not found.
    None,
}

/// Something to find (from a playlist file, Listen, or another app).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wanted {
    /// Title.
    pub title: String,
    /// Artist.
    pub artist: String,
    /// Album.
    pub album: String,
    /// Length, ms (0: unknown).
    pub duration_ms: i64,
    /// ISRC.
    pub isrc: String,
    /// MusicBrainz recording id.
    pub mbid: String,
}

impl Wanted {
    /// Title and artist.
    pub fn new(title: &str, artist: &str) -> Wanted {
        Wanted {
            title: title.into(),
            artist: artist.into(),
            ..Wanted::default()
        }
    }
}

/// A match.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The song (its place in the index's list).
    pub track: Option<usize>,
    /// How sure.
    pub level: Level,
    /// The score.
    pub score: f64,
    /// Why, in words.
    pub why: String,
}

/// The score for a song against what's wanted.
pub fn score(w: &Wanted, t: &Track) -> f64 {
    let title_same = core_title(&w.title) == core_title(&t.title);
    let title_exact = norm(&w.title) == norm(&t.title);
    let aw = main_artist(&w.artist);
    let at = main_artist(if t.artist.is_empty() {
        &t.album_artist
    } else {
        &t.artist
    });
    let artist_same =
        !aw.is_empty() && (aw == at || norm(&t.artist).contains(&aw) || at.contains(&aw));
    let mut s: f64 = 0.0;
    s += if title_exact {
        0.45
    } else if title_same {
        0.38
    } else {
        0.2
    };
    s += if artist_same {
        0.35
    } else if aw.is_empty() {
        0.1
    } else {
        0.0
    };
    if !w.album.is_empty() && norm(&w.album) == norm(&t.album) {
        s += 0.1;
    }
    if w.duration_ms > 0 && t.duration_ms > 0 {
        let diff = (w.duration_ms - t.duration_ms).abs();
        s += if diff <= 3_000 {
            0.1
        } else if diff <= 10_000 {
            0.05
        } else if diff > 30_000 {
            -0.15
        } else {
            0.0
        };
    } else {
        s += 0.05;
    }
    s.clamp(0.0, 1.0)
}

/// The level for a score.
pub fn level_for(score: f64) -> Level {
    if score >= 0.88 {
        Level::Exact
    } else if score >= 0.7 {
        Level::Close
    } else if score >= 0.5 {
        Level::Unsure
    } else {
        Level::None
    }
}

/// "1:02" or "1:02:03".
pub fn mmss(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn explain(w: &Wanted, t: &Track) -> String {
    let mut parts = Vec::new();
    if norm(&w.title) != norm(&t.title) {
        parts.push(t.title.clone());
    }
    if main_artist(&w.artist) != main_artist(&t.artist) {
        parts.push(format!("by {}", t.artist));
    }
    if w.duration_ms > 0 && t.duration_ms > 0 && (w.duration_ms - t.duration_ms).abs() > 3_000 {
        parts.push(format!(
            "{} vs {}",
            mmss(t.duration_ms),
            mmss(w.duration_ms)
        ));
    }
    if parts.is_empty() {
        "Same title, artist and length".into()
    } else {
        parts.join(" · ")
    }
}

/// An index made once, so matching a whole playlist against a big library stays quick.
pub struct Index<'a> {
    tracks: &'a [Track],
    by_isrc: HashMap<String, usize>,
    by_mbid: HashMap<String, usize>,
    by_title: HashMap<String, Vec<usize>>,
}

impl<'a> Index<'a> {
    /// Indexes these songs.
    pub fn new(tracks: &'a [Track]) -> Index<'a> {
        let mut by_isrc = HashMap::new();
        let mut by_mbid = HashMap::new();
        let mut by_title: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, t) in tracks.iter().enumerate() {
            if !t.isrc.is_empty() {
                by_isrc.entry(t.isrc.to_uppercase()).or_insert(i);
            }
            if !t.mbid.is_empty() {
                by_mbid.entry(t.mbid.to_lowercase()).or_insert(i);
            }
            by_title.entry(core_title(&t.title)).or_default().push(i);
        }
        Index {
            tracks,
            by_isrc,
            by_mbid,
            by_title,
        }
    }

    /// The song itself.
    pub fn track(&self, i: usize) -> Option<&'a Track> {
        self.tracks.get(i)
    }

    /// The best match for what's wanted.
    pub fn find(&self, w: &Wanted) -> Found {
        if !w.isrc.is_empty() {
            if let Some(i) = self.by_isrc.get(&w.isrc.to_uppercase()) {
                return Found {
                    track: Some(*i),
                    level: Level::Exact,
                    score: 1.0,
                    why: "Same ISRC".into(),
                };
            }
        }
        if !w.mbid.is_empty() {
            if let Some(i) = self.by_mbid.get(&w.mbid.to_lowercase()) {
                return Found {
                    track: Some(*i),
                    level: Level::Exact,
                    score: 1.0,
                    why: "Same MusicBrainz ID".into(),
                };
            }
        }
        let title = core_title(&w.title);
        let mut candidates: Vec<usize> = self.by_title.get(&title).cloned().unwrap_or_default();
        if candidates.is_empty() {
            let mut keys: Vec<&String> = self.by_title.keys().collect();
            keys.sort();
            for t in keys {
                let len_ok = (t.chars().count() as i64 - title.chars().count() as i64).abs() <= 12;
                if !t.is_empty()
                    && (t.starts_with(&title) || title.starts_with(t.as_str()))
                    && len_ok
                {
                    if let Some(v) = self.by_title.get(t) {
                        candidates.extend(v);
                    }
                }
                if candidates.len() >= 50 {
                    break;
                }
            }
            candidates.truncate(50);
        }
        let mut best = Found {
            track: None,
            level: Level::None,
            score: 0.0,
            why: "Not found".into(),
        };
        for c in candidates {
            if let Some(t) = self.tracks.get(c) {
                let s = score(w, t);
                if s > best.score {
                    best = Found {
                        track: Some(c),
                        level: level_for(s),
                        score: s,
                        why: explain(w, t),
                    };
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str, title: &str, artist: &str, album: &str, ms: i64, isrc: &str) -> Track {
        Track {
            source_id: "s".into(),
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            duration_ms: ms,
            isrc: isrc.into(),
            ..Track::default()
        }
    }

    fn lib() -> Vec<Track> {
        vec![
            t(
                "1",
                "Bohemian Rhapsody",
                "Queen",
                "A Night at the Opera",
                354_000,
                "",
            ),
            t(
                "2",
                "Bohemian Rhapsody (Live Aid)",
                "Queen",
                "Live",
                300_000,
                "",
            ),
            t(
                "3",
                "Hey Jude - Remastered 2015",
                "The Beatles",
                "1",
                431_000,
                "GBAYE0601690",
            ),
            t(
                "4",
                "Señorita",
                "Shawn Mendes & Camila Cabello",
                "",
                191_000,
                "",
            ),
        ]
    }

    // 0.20.4's MatchTest, as vectors
    #[test]
    fn isrc_wins() {
        let l = lib();
        let r = Index::new(&l).find(&Wanted {
            isrc: "gbaye0601690".into(),
            ..Wanted::new("Something else", "Nobody")
        });
        assert_eq!(r.track, Some(2));
        assert_eq!(r.level, Level::Exact);
    }

    #[test]
    fn exact_title_artist_length() {
        let l = lib();
        let r = Index::new(&l).find(&Wanted {
            album: "A Night at the Opera".into(),
            duration_ms: 355_000,
            ..Wanted::new("Bohemian Rhapsody", "Queen")
        });
        assert_eq!(r.track, Some(0));
        assert_eq!(r.level, Level::Exact);
    }

    #[test]
    fn remaster_is_the_same_song() {
        let l = lib();
        let r = Index::new(&l).find(&Wanted {
            duration_ms: 431_000,
            ..Wanted::new("Hey Jude", "The Beatles")
        });
        assert_eq!(r.track, Some(2));
        assert!(matches!(r.level, Level::Exact | Level::Close));
    }

    #[test]
    fn accents_and_featuring() {
        let l = lib();
        let r = Index::new(&l).find(&Wanted {
            duration_ms: 191_000,
            ..Wanted::new("Senorita", "Shawn Mendes feat. Camila Cabello")
        });
        assert_eq!(r.track, Some(3));
    }

    #[test]
    fn missing_is_none() {
        let l = lib();
        let r = Index::new(&l).find(&Wanted::new("Thunderstruck", "AC/DC"));
        assert_eq!(r.track, None);
        assert_eq!(r.level, Level::None);
    }

    #[test]
    fn wrong_artist_is_not_exact() {
        let l = lib();
        let r = Index::new(&l).find(&Wanted {
            duration_ms: 220_000,
            ..Wanted::new("Bohemian Rhapsody", "Panic! at the Disco")
        });
        assert_ne!(r.level, Level::Exact);
    }

    #[test]
    fn words() {
        assert_eq!(norm("  Señorita & Co.!"), "senorita and co");
        assert_eq!(main_artist("Shawn Mendes feat. Camila"), "shawn mendes");
        assert_eq!(main_artist("A, B"), "a");
        assert_eq!(core_title("Song (Live) - Radio Edit"), "song");
        assert_eq!(core_title("Hey Jude - 2015 Remaster"), "hey jude");
        assert_eq!(sort_key("The Beatles"), "beatles");
        assert_eq!(mmss(62_000), "1:02");
        assert_eq!(mmss(3_723_000), "1:02:03");
    }
}
