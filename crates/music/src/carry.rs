//! Carry on elsewhere (0.20.4's `CarryOn`, through Plenty Connect's `/api/v1/music/nowplaying`), lyrics (LRC and
//! LRCLIB), and Share with someone (0.20.4's `MusicShare`).

use serde_json::{json, Value};

use crate::json::{self, Obj};
use crate::listen::{enc, query, SERVICES};
use crate::model::{Account, LyricLine};

/// The server takes at most this many songs.
pub const MAX_ITEMS: usize = 400;
/// Sent at most every 15 seconds.
pub const EVERY_MS: i64 = 15_000;

/// One song in a session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    /// Where it comes from, the same on every device (`server_key`).
    pub server: String,
    /// Its id there.
    pub id: String,
    /// Title.
    pub title: String,
    /// Artist.
    pub artist: String,
    /// Album.
    pub album: String,
    /// Length.
    pub duration_ms: i64,
}

/// What one device is playing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Session {
    /// The device's own random id.
    pub device_id: String,
    /// Its name.
    pub device: String,
    /// The songs around the one playing.
    pub items: Vec<Item>,
    /// Which one is playing.
    pub index: i64,
    /// Where in it.
    pub position_ms: i64,
    /// When this was true.
    pub at: i64,
    /// Where the queue came from.
    pub from: String,
}

impl Session {
    /// As 0.20.4 sends it.
    pub fn to_json(&self) -> Value {
        let items: Vec<Value> = self
            .items
            .iter()
            .map(|i| json!({"server": i.server, "id": i.id, "title": i.title, "artist": i.artist, "album": i.album, "durationMs": i.duration_ms}))
            .collect();
        json!({"deviceId": self.device_id, "device": self.device, "items": items, "index": self.index, "positionMs": self.position_ms, "at": self.at, "from": self.from})
    }
    /// From the server's list.
    pub fn from_json(o: &Obj) -> Session {
        Session {
            device_id: json::s(o, "deviceId"),
            device: json::s(o, "device"),
            items: json::objs(o, "items")
                .map(|i| Item {
                    server: json::s(i, "server"),
                    id: json::s(i, "id"),
                    title: json::s(i, "title"),
                    artist: json::s(i, "artist"),
                    album: json::s(i, "album"),
                    duration_ms: json::i(i, "durationMs"),
                })
                .collect(),
            index: json::i(o, "index"),
            position_ms: json::i(o, "positionMs"),
            at: json::i(o, "at"),
            from: json::s(o, "from"),
        }
    }
}

/// The sessions in `GET /api/v1/music/nowplaying`.
pub fn sessions(v: &Value) -> Vec<Session> {
    v.as_object()
        .map(|o| json::objs(o, "sessions").map(Session::from_json).collect())
        .unwrap_or_default()
}

/// Where a song comes from, the same on every device of the person: the server's address and their user on it.
pub fn server_key(a: Option<&Account>) -> String {
    match a {
        None => "phone".into(),
        Some(a) if a.kind == "local" => "phone".into(),
        Some(a) => format!(
            "{}:{}#{}",
            a.kind,
            a.url.trim().trim_end_matches('/').to_lowercase(),
            if a.user_id.is_empty() {
                a.user.to_lowercase()
            } else {
                a.user_id.to_lowercase()
            }
        ),
    }
}

/// The songs around `index` the server keeps: up to 100 before, and the rest after, never more than 400.
pub fn window(size: usize, index: usize) -> std::ops::Range<usize> {
    if size == 0 {
        return 0..0;
    }
    let i = index.min(size - 1);
    let from = i.saturating_sub(100);
    let to = (from + MAX_ITEMS).min(size);
    from..to
}

/// A device id the server takes.
pub fn is_device_id(s: &str) -> bool {
    (8..=64).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The phone's name ("Google Pixel 9a" → "Pixel 9a"; "Samsung Galaxy" stays).
pub fn device_name(manufacturer: &str, model: &str) -> String {
    let mut m = manufacturer.to_string();
    if let Some(f) = m.get(..1) {
        m = format!("{}{}", f.to_uppercase(), m.get(1..).unwrap_or(""));
    }
    let joined =
        if model.to_lowercase().starts_with(&m.to_lowercase()) || m.eq_ignore_ascii_case(model) {
            model.to_string()
        } else {
            format!("{m} {model}")
        };
    for brand in ["Google", "Samsung"] {
        let doubled = format!("{brand} {brand}");
        if joined.to_lowercase().starts_with(&doubled.to_lowercase()) {
            return format!("{brand}{}", joined.get(doubled.len()..).unwrap_or(""));
        }
    }
    let lower = joined.to_lowercase();
    if lower.starts_with("google ") {
        return joined.get(7..).unwrap_or(&joined).trim().to_string();
    }
    joined.trim().to_string()
}

// ------------------------------------------------------------------ lyrics

/// Synced lyrics from LRC text ("[01:02.50]Words").
pub fn parse_lrc(s: &str) -> Vec<LyricLine> {
    s.lines()
        .filter_map(|line| {
            let open = line.find('[')?;
            let close = line.get(open..)?.find(']')? + open;
            let stamp = line.get(open + 1..close)?;
            let (mm, rest) = stamp.split_once(':')?;
            let (ss, frac) = match rest.find(['.', ':']) {
                Some(i) => (rest.get(..i)?, rest.get(i + 1..)?),
                None => (rest, ""),
            };
            let m: i64 = mm.parse().ok()?;
            let s: i64 = ss.parse().ok()?;
            if !frac.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let f: i64 = if frac.is_empty() {
                0
            } else {
                format!("{:0<3}", frac.chars().take(3).collect::<String>())
                    .parse()
                    .ok()?
            };
            let mut text = String::new();
            let mut rest_line = line;
            while let (Some(o), Some(c)) = (rest_line.find('['), rest_line.find(']')) {
                if c < o {
                    break;
                }
                text.push_str(rest_line.get(..o).unwrap_or(""));
                rest_line = rest_line.get(c + 1..).unwrap_or("");
            }
            text.push_str(rest_line);
            Some(LyricLine {
                start_ms: Some(m * 60_000 + s * 1000 + f),
                text: text.trim().to_string(),
            })
        })
        .collect()
}

/// LRCLIB's address for a song (the length left out when unknown).
pub fn lrclib_url(title: &str, artist: &str, album: &str, duration_ms: i64) -> String {
    let d = (duration_ms > 0).then(|| (duration_ms / 1000).to_string());
    format!(
        "https://lrclib.net/api/get?{}",
        query(&[
            ("track_name", Some(title.into())),
            ("artist_name", Some(artist.into())),
            ("album_name", Some(album.into())),
            ("duration", d)
        ])
    )
}

/// LRCLIB's answer: synced lines if it has them, else plain ones.
pub fn lrclib_answer(v: &Value) -> Vec<LyricLine> {
    let Some(o) = v.as_object() else {
        return vec![];
    };
    let synced = json::s(o, "syncedLyrics");
    if !synced.trim().is_empty() {
        return parse_lrc(&synced);
    }
    json::s(o, "plainLyrics")
        .lines()
        .map(|l| LyricLine {
            start_ms: None,
            text: l.to_string(),
        })
        .collect()
}

/// The line to light up at a moment.
pub fn line_at(lines: &[LyricLine], ms: i64) -> Option<usize> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.start_ms.map(|s| s <= ms).unwrap_or(false))
        .map(|(i, _)| i)
        .next_back()
}

// ------------------------------------------------------------------ share

/// The page for an item on the server's own website (None where the server has none).
pub fn server_link(a: Option<&Account>, kind: &str, id: &str) -> Option<String> {
    let a = a?;
    if id.trim().is_empty() {
        return None;
    }
    let base = if a.away_url.trim().is_empty() {
        &a.url
    } else {
        &a.away_url
    };
    let base = base.trim().trim_end_matches('/');
    if !(base.starts_with("https://") || base.starts_with("http://")) {
        return None;
    }
    let e = enc(id);
    match (a.kind.as_str(), kind) {
        ("jellyfin", _) => Some(format!("{base}/web/#/details?id={e}")),
        ("emby", _) => Some(format!("{base}/web/index.html#!/item?id={e}")),
        ("subsonic", "album") => Some(format!("{base}/app/#/album/{e}/show")),
        ("subsonic", "playlist") => Some(format!("{base}/app/#/playlist/{e}/show")),
        _ => None,
    }
}

/// A search on the first service the person shows links to: (its name, the address).
pub fn service_link(on: &[String], q: &str) -> Option<(String, String)> {
    if q.trim().is_empty() {
        return None;
    }
    SERVICES
        .iter()
        .find(|(id, _, _)| on.iter().any(|o| o == id))
        .map(|(_, name, search)| (name.to_string(), format!("{search}{}", enc(q))))
}

/// The words that go: the name, who it's by, and the links.
pub fn share_message(
    title: &str,
    by: &str,
    server: Option<(String, String)>,
    service: Option<(String, String)>,
) -> String {
    let mut v = vec![if by.trim().is_empty() {
        title.to_string()
    } else {
        format!("{title} · {by}")
    }];
    if let Some((n, u)) = server {
        v.push(format!("On {n}: {u}"));
    }
    if let Some((n, u)) = service {
        v.push(format!("Find it on {n}: {u}"));
    }
    v.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_server_same_key() {
        let a = Account {
            kind: "jellyfin".into(),
            url: "http://192.168.1.10:8096/".into(),
            user_id: "ABC".into(),
            ..Account::default()
        };
        let b = Account {
            kind: "jellyfin".into(),
            url: "http://192.168.1.10:8096".into(),
            user_id: "abc".into(),
            ..Account::default()
        };
        assert_eq!(server_key(Some(&a)), server_key(Some(&b)));
        let c = Account {
            user_id: "emily".into(),
            ..a.clone()
        };
        assert_ne!(server_key(Some(&a)), server_key(Some(&c)));
        assert_eq!(server_key(Some(&Account::local())), "phone");
        assert_eq!(server_key(None), "phone");
    }

    #[test]
    fn at_most_400() {
        assert_eq!(window(2000, 50), 0..400);
        assert_eq!(window(2000, 500), 400..800);
        assert_eq!(window(2000, 1999), 1899..2000);
        assert_eq!(window(3, 7), 0..3);
        assert!(window(0, 0).is_empty());
        assert!(is_device_id("0f8fad5b-d9cb-469f-a165-70867728950e"));
        assert!(
            !is_device_id("short")
                && !is_device_id("has spaces in it")
                && !is_device_id(&"x".repeat(65))
        );
    }

    #[test]
    fn session_round_trip() {
        let s = Session {
            device_id: "dev12345".into(),
            device: "Pixel 9a".into(),
            items: vec![Item {
                server: "phone".into(),
                id: "1".into(),
                ..Item::default()
            }],
            index: 0,
            position_ms: 5,
            at: 9,
            from: "Album".into(),
        };
        let back = sessions(&json!({"sessions": [s.to_json()]}));
        assert_eq!(back, vec![s]);
        assert_eq!(device_name("Google", "Pixel 9a"), "Pixel 9a");
    }

    #[test]
    fn lrc() {
        let l = parse_lrc("[00:12.50]Hello\n[01:02]World\nno time");
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].start_ms, Some(12_500));
        assert_eq!(l[1].start_ms, Some(62_000));
        assert_eq!(l[1].text, "World");
        assert_eq!(line_at(&l, 30_000), Some(0));
        assert_eq!(line_at(&l, 1), None);
        assert!(
            lrclib_url("A b", "C", "", 0).ends_with("track_name=A%20b&artist_name=C&album_name=")
        );
    }

    #[test]
    fn share_links() {
        let jf = Account {
            kind: "jellyfin".into(),
            url: "http://192.168.1.10:8096".into(),
            away_url: "https://music.example.com/".into(),
            ..Account::default()
        };
        assert_eq!(
            server_link(Some(&jf), "song", "abc").unwrap(),
            "https://music.example.com/web/#/details?id=abc"
        );
        let nd = Account {
            kind: "subsonic".into(),
            url: "https://nd.example.com".into(),
            ..Account::default()
        };
        assert_eq!(
            server_link(Some(&nd), "album", "al 1").unwrap(),
            "https://nd.example.com/app/#/album/al%201/show"
        );
        assert!(server_link(Some(&nd), "song", "x").is_none());
        let smb = Account {
            kind: "smb".into(),
            url: "nas.local".into(),
            ..Account::default()
        };
        assert!(server_link(Some(&smb), "album", "x").is_none());
        let text = share_message(
            "Song",
            "Band",
            Some(("Home".into(), "https://h/x".into())),
            service_link(&["spotify".into()], "Song Band"),
        );
        assert!(text.starts_with("Song · Band\nOn Home: https://h/x\nFind it on Spotify: https://open.spotify.com/search/"));
        assert!(service_link(&[], "Song").is_none());
    }
}
