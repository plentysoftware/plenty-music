//! The play log (`files/plays.jsonl`, one line per play, kept on this phone) and the listening story worked out from
//! it (0.20.4's `PlayLog`).

use crate::json::{self, Obj, Out};
use crate::matching;
use crate::model::Track;

/// A play counts after this long.
pub const COUNTS_AFTER_MS: i64 = 10_000;

/// One play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Play {
    /// The song's key.
    pub key: String,
    /// Title.
    pub title: String,
    /// Artist.
    pub artist: String,
    /// Album.
    pub album: String,
    /// When (ms).
    pub at: i64,
    /// How long it was heard.
    pub ms: i64,
    /// Cover.
    pub cover: Option<String>,
    /// Source.
    pub source_id: String,
}

impl Play {
    /// A play of a song, heard for `ms`, at `at`; None when it's a skip (under 10 seconds).
    pub fn of(t: &Track, ms: i64, at: i64) -> Option<Play> {
        (ms >= COUNTS_AFTER_MS).then(|| Play {
            key: t.key(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            at,
            ms,
            cover: t.cover.clone(),
            source_id: t.source_id.clone(),
        })
    }
    /// From JSON.
    pub fn from_json(o: &Obj) -> Play {
        Play {
            key: json::s(o, "key"),
            title: json::s(o, "title"),
            artist: json::s(o, "artist"),
            album: json::s(o, "album"),
            at: json::i(o, "at"),
            ms: json::i(o, "ms"),
            cover: json::opt_s(o, "cover"),
            source_id: json::s(o, "sourceId"),
        }
    }
    /// As 0.20.4 writes it.
    pub fn to_json(&self) -> Obj {
        Out::new()
            .s("key", &self.key)
            .s("title", &self.title)
            .s("artist", &self.artist)
            .s("album", &self.album)
            .i("at", self.at)
            .i("ms", self.ms)
            .opt_s("cover", &self.cover)
            .s("sourceId", &self.source_id)
            .done()
    }
    /// One line of `plays.jsonl` (with its newline).
    pub fn line(&self) -> String {
        format!(
            "{}\n",
            json::text(&serde_json::Value::Object(self.to_json()))
        )
    }
}

/// Reads `plays.jsonl` (lines that aren't plays are left out, as 0.20.4).
pub fn read(text: &str) -> Vec<Play> {
    text.lines()
        .filter_map(json::parse)
        .filter_map(|v| v.as_object().map(Play::from_json))
        .collect()
}

/// The whole log as 0.20.4 writes it on import (each line, then a newline).
pub fn write(plays: &[Play]) -> String {
    plays.iter().map(Play::line).collect()
}

/// Most played songs since `since`: (the last play of each, how many), most first.
pub fn top(plays: &[Play], since: i64, limit: usize) -> Vec<(Play, usize)> {
    let mut groups: Vec<(String, Play, usize)> = Vec::new();
    for p in plays.iter().filter(|p| p.at >= since) {
        match groups.iter_mut().find(|(k, _, _)| *k == p.key) {
            Some((_, last, n)) => {
                *last = p.clone();
                *n += 1;
            }
            None => groups.push((p.key.clone(), p.clone(), 1)),
        }
    }
    // stable, as Kotlin's sortedByDescending
    groups.sort_by_key(|g| std::cmp::Reverse(g.2));
    groups
        .into_iter()
        .take(limit)
        .map(|(_, p, n)| (p, n))
        .collect()
}

/// Your listening story for a period.
#[derive(Debug, Clone, PartialEq)]
pub struct Story {
    /// Hours of music.
    pub hours: f64,
    /// Plays.
    pub plays: usize,
    /// Different songs.
    pub songs: usize,
    /// The top artist ("" when none).
    pub top_artist: String,
    /// Their plays.
    pub top_artist_plays: usize,
    /// The busiest hour (0 to 23).
    pub busiest_hour: usize,
    /// Plays in each hour of the day.
    pub hourly: [usize; 24],
    /// The top 10 songs.
    pub top: Vec<(Play, usize)>,
}

/// The story since `since`; `hour_of` gives a moment's hour on the phone.
pub fn story(plays: &[Play], since: i64, hour_of: impl Fn(i64) -> usize) -> Story {
    let list: Vec<&Play> = plays.iter().filter(|p| p.at >= since).collect();
    let mut hourly = [0usize; 24];
    for p in &list {
        if let Some(h) = hourly.get_mut(hour_of(p.at) % 24) {
            *h += 1;
        }
    }
    let mut artists: Vec<(String, Vec<&Play>)> = Vec::new();
    for p in list.iter().filter(|p| !p.artist.trim().is_empty()) {
        let k = matching::main_artist(&p.artist);
        match artists.iter_mut().find(|(a, _)| *a == k) {
            Some((_, v)) => v.push(p),
            None => artists.push((k, vec![p])),
        }
    }
    let best = artists
        .iter()
        .fold(None::<&(String, Vec<&Play>)>, |b, x| match b {
            Some(y) if y.1.len() >= x.1.len() => Some(y),
            _ => Some(x),
        });
    let top_artist = best
        .and_then(|(_, v)| v.first())
        .map(|p| {
            p.artist
                .split([',', '&'])
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .unwrap_or_default();
    let mut songs: Vec<&str> = list.iter().map(|p| p.key.as_str()).collect();
    songs.sort_unstable();
    songs.dedup();
    let busiest = hourly
        .iter()
        .enumerate()
        .fold(
            (0usize, 0usize),
            |(bi, bv), (i, v)| if *v > bv { (i, *v) } else { (bi, bv) },
        )
        .0;
    Story {
        hours: list.iter().map(|p| p.ms).sum::<i64>() as f64 / 3_600_000.0,
        plays: list.len(),
        songs: songs.len(),
        top_artist,
        top_artist_plays: best.map(|(_, v)| v.len()).unwrap_or(0),
        busiest_hour: busiest,
        hourly,
        top: top(plays, since, 10),
    }
}

/// Recently played songs' keys, newest first, each once.
pub fn recent_keys(plays: &[Play], since: i64, limit: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in plays.iter().rev().filter(|p| p.at >= since) {
        if !out.contains(&p.key) {
            out.push(p.key.clone());
        }
        if out.len() >= limit {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = r#"{"key":"a|1","title":"Song","artist":"Mira Vale & Co","album":"Night","at":1700000000000,"ms":215000,"cover":"al","sourceId":"a"}"#;

    #[test]
    fn line_round_trip() {
        let p = read(&format!("{LINE}\nnot json\n"));
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].line(), format!("{LINE}\n"));
    }

    #[test]
    fn skips_dont_count() {
        let t = Track {
            source_id: "a".into(),
            id: "1".into(),
            ..Track::default()
        };
        assert!(Play::of(&t, 9_999, 0).is_none());
        let p = Play::of(&t, 10_000, 5).unwrap();
        assert_eq!(p.to_json().get("cover"), None);
    }

    #[test]
    fn the_story() {
        let mut plays = read(LINE);
        let mut second = plays[0].clone();
        second.at += 1;
        plays.push(second);
        let s = story(&plays, 0, |_| 21);
        assert_eq!(s.plays, 2);
        assert_eq!(s.songs, 1);
        assert_eq!(s.top_artist, "Mira Vale");
        assert_eq!(s.busiest_hour, 21);
        assert_eq!(s.top[0].1, 2);
        assert_eq!(recent_keys(&plays, 0, 5), vec!["a|1".to_string()]);
    }
}
