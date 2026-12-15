//! Playlist files in and out (0.20.4's `PlaylistFiles`): Spotify (Exportify and TuneMyMusic CSVs, its own data
//! download), Apple Music (library XML, or a playlist exported as text), M3U, XSPF, JSPF and plain CSV; out as M3U,
//! CSV, JSPF and (new) XSPF. Imports are at most 64 MB.

use quick_xml::events::Event;
use quick_xml::Reader;
use serde_json::{json, Value};

use crate::formats::split_name;
use crate::json;
use crate::matching::Wanted;
use crate::model::Track;

/// The biggest file Import a playlist takes.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;

/// A playlist read from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    /// Its name.
    pub name: String,
    /// The songs to find.
    pub songs: Vec<Wanted>,
}

/// Why a file couldn't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// Bigger than 64 MB.
    TooBig,
    /// XML entities (never expanded).
    Entities,
}

/// Reads a playlist file (empty when nothing in it is a song).
pub fn parse(bytes: &[u8], file_name: Option<&str>) -> Result<Vec<Parsed>, Refused> {
    if bytes.len() > MAX_BYTES {
        return Err(Refused::TooBig);
    }
    let text = decode(bytes);
    let name = file_name
        .map(|f| f.rsplit('/').next().unwrap_or(f))
        .map(|f| f.rsplit_once('.').map(|(s, _)| s).unwrap_or(f).to_string())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "Imported playlist".into());
    let trimmed = text.trim_start_matches(['\u{feff}', ' ', '\n', '\r', '\t']);
    let lower_name = file_name.unwrap_or("").to_lowercase();
    let out = if trimmed.starts_with('{') || trimmed.starts_with('[') {
        from_json(trimmed, &name)
    } else if trimmed.starts_with('<') {
        if trimmed.to_ascii_lowercase().contains("<!entity") {
            return Err(Refused::Entities);
        }
        from_xml(trimmed, &name)
    } else if trimmed.starts_with("#EXTM3U")
        || lower_name.ends_with(".m3u")
        || lower_name.ends_with(".m3u8")
    {
        vec![m3u(trimmed, &name)]
    } else if trimmed
        .lines()
        .next()
        .map(|l| l.contains('\t'))
        .unwrap_or(false)
    {
        vec![apple_text(trimmed, &name)]
    } else {
        vec![csv(trimmed, &name)]
    };
    Ok(out.into_iter().filter(|p| !p.songs.is_empty()).collect())
}

fn decode(b: &[u8]) -> String {
    let utf16 = |le: bool| {
        let units: Vec<u16> = b
            .get(2..)
            .unwrap_or(&[])
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                let (x, y) = (
                    c.first().copied().unwrap_or(0),
                    c.get(1).copied().unwrap_or(0),
                );
                if le {
                    u16::from_le_bytes([x, y])
                } else {
                    u16::from_be_bytes([x, y])
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match b {
        [0xFF, 0xFE, ..] => utf16(true),
        [0xFE, 0xFF, ..] => utf16(false),
        _ => String::from_utf8_lossy(b).into_owned(),
    }
}

/// CSV rows (quotes, doubled quotes, line ends inside quotes); blank rows left out.
pub fn csv_rows(text: &str, sep: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted && c == '"' && chars.peek() == Some(&'"') {
            cell.push('"');
            chars.next();
        } else if c == '"' {
            quoted = !quoted;
        } else if !quoted && c == sep {
            row.push(std::mem::take(&mut cell));
        } else if !quoted && (c == '\n' || c == '\r') {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut cell));
            if row.iter().any(|x| !x.trim().is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else {
            cell.push(c);
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        if row.iter().any(|x| !x.trim().is_empty()) {
            rows.push(row);
        }
    }
    rows
}

fn col(header: &[String], names: &[&str]) -> Option<usize> {
    let h: Vec<String> = header.iter().map(|x| x.trim().to_lowercase()).collect();
    names
        .iter()
        .find_map(|n| h.iter().position(|x| x == n))
        .or_else(|| {
            names
                .iter()
                .find_map(|n| h.iter().position(|x| x.contains(n)))
        })
}

fn clock_ms(s: &str) -> i64 {
    let p: Vec<i64> = s.split(':').filter_map(|x| x.trim().parse().ok()).collect();
    match p.as_slice() {
        [m, s] => (m * 60 + s) * 1000,
        [h, m, s] => (h * 3600 + m * 60 + s) * 1000,
        _ => 0,
    }
}

fn cell(r: &[String], i: Option<usize>) -> String {
    i.and_then(|i| r.get(i))
        .map(|x| x.trim().to_string())
        .unwrap_or_default()
}

/// CSV (Exportify, TuneMyMusic, Soundiiz, anything with title and artist columns).
pub fn csv(text: &str, name: &str) -> Parsed {
    let first = text.lines().next().unwrap_or("");
    let sep = if first.matches(';').count() > first.matches(',').count() {
        ';'
    } else {
        ','
    };
    let rows = csv_rows(text, sep);
    let Some(head) = rows.first() else {
        return Parsed {
            name: name.into(),
            songs: vec![],
        };
    };
    let t = col(head, &["track name", "title", "track", "song", "name"]);
    let a = col(
        head,
        &[
            "artist name(s)",
            "artist name",
            "artists",
            "artist",
            "creator",
        ],
    );
    let al = col(head, &["album name", "album"]);
    let d = col(
        head,
        &["duration (ms)", "duration_ms", "duration", "length"],
    );
    let isrc = col(head, &["isrc"]);
    let pl = col(head, &["playlist name", "playlist"]);
    let has_header = t.is_some();
    let (ti, ai) = if has_header {
        (t, a)
    } else {
        (Some(0), Some(1))
    };
    let body = if has_header {
        rows.get(1..).unwrap_or(&[])
    } else {
        &rows[..]
    };
    let songs = body
        .iter()
        .filter_map(|r| {
            let title = cell(r, ti);
            if title.is_empty() {
                return None;
            }
            let dur = cell(r, d);
            Some(Wanted {
                title,
                artist: cell(r, ai).replace(';', ", "),
                album: cell(r, al),
                duration_ms: dur.parse().unwrap_or_else(|_| clock_ms(&dur)),
                isrc: cell(r, isrc),
                mbid: String::new(),
            })
        })
        .collect();
    let list_name = pl
        .and_then(|_| rows.get(1).map(|r| cell(r, pl)))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| name.to_string());
    Parsed {
        name: list_name,
        songs,
    }
}

/// Apple Music's "Export playlist" text (tab separated).
pub fn apple_text(text: &str, name: &str) -> Parsed {
    let rows = csv_rows(text, '\t');
    let Some(head) = rows.first() else {
        return Parsed {
            name: name.into(),
            songs: vec![],
        };
    };
    let (t, a, al, d) = (
        col(head, &["name"]),
        col(head, &["artist"]),
        col(head, &["album"]),
        col(head, &["time"]),
    );
    let songs = rows
        .get(1..)
        .unwrap_or(&[])
        .iter()
        .filter_map(|r| {
            let title = cell(r, t);
            (!title.is_empty()).then(|| Wanted {
                title,
                artist: cell(r, a),
                album: cell(r, al),
                duration_ms: cell(r, d).parse::<i64>().unwrap_or(0) * 1000,
                ..Wanted::default()
            })
        })
        .collect();
    Parsed {
        name: name.into(),
        songs,
    }
}

/// M3U (with or without `#EXTINF`).
pub fn m3u(text: &str, name: &str) -> Parsed {
    let mut pending: Option<(i64, String)> = None;
    let mut list_name = name.to_string();
    let mut songs = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(n) = line.strip_prefix("#PLAYLIST:") {
            list_name = n.trim().to_string();
        } else if let Some(body) = line.strip_prefix("#EXTINF:") {
            let secs = body
                .split(',')
                .next()
                .unwrap_or("")
                .split(' ')
                .next()
                .unwrap_or("")
                .parse()
                .unwrap_or(0);
            pending = Some((
                secs,
                body.split_once(',')
                    .map(|(_, i)| i.to_string())
                    .unwrap_or_default(),
            ));
        } else if line.is_empty() || line.starts_with('#') {
        } else {
            let (secs, info) = pending.take().unwrap_or((0, String::new()));
            let (artist, title) = match info.split_once(" - ") {
                Some((a, t)) => (a.to_string(), t.to_string()),
                None => {
                    let path = line.replace('\\', "/");
                    let parts: Vec<&str> = path.split('/').collect();
                    let file = parts.last().copied().unwrap_or("");
                    let stem = file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file);
                    let artist = if parts.len() >= 3 {
                        parts.get(parts.len() - 3).copied().unwrap_or("")
                    } else {
                        ""
                    };
                    (artist.to_string(), split_name(stem).1)
                }
            };
            songs.push(Wanted {
                title: title.trim().into(),
                artist: artist.trim().into(),
                duration_ms: secs * 1000,
                ..Wanted::default()
            });
        }
    }
    Parsed {
        name: list_name,
        songs,
    }
}

/// A small tree of XML, enough for XSPF and Apple's plist.
#[derive(Debug, Default, Clone)]
struct Node {
    name: String,
    text: String,
    kids: Vec<Node>,
}

impl Node {
    fn kid(&self, name: &str) -> Option<&Node> {
        self.kids.iter().find(|k| k.name == name)
    }
    fn all(&self, name: &str, out: &mut Vec<Node>) {
        for k in &self.kids {
            if k.name == name {
                out.push(k.clone());
            }
            k.all(name, out);
        }
    }
    fn deep_text(&self, name: &str) -> String {
        let mut v = Vec::new();
        self.all(name, &mut v);
        v.first()
            .map(|n| n.text.trim().to_string())
            .unwrap_or_default()
    }
}

fn tree(xml: &str) -> Option<Node> {
    let mut r = Reader::from_str(xml);
    let mut stack: Vec<Node> = vec![Node::default()];
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => stack.push(Node {
                name: String::from_utf8_lossy(e.local_name().as_ref()).into_owned(),
                ..Node::default()
            }),
            Ok(Event::Empty(e)) => {
                let n = Node {
                    name: String::from_utf8_lossy(e.local_name().as_ref()).into_owned(),
                    ..Node::default()
                };
                stack.last_mut()?.kids.push(n);
            }
            Ok(Event::Text(t)) => {
                let s = t.unescape().ok()?.into_owned();
                stack.last_mut()?.text.push_str(&s);
            }
            Ok(Event::CData(t)) => {
                let s = String::from_utf8_lossy(&t).into_owned();
                stack.last_mut()?.text.push_str(&s);
            }
            Ok(Event::End(_)) => {
                let n = stack.pop()?;
                stack.last_mut()?.kids.push(n);
            }
            Ok(Event::Eof) => break,
            Err(_) => return None,
            _ => {}
        }
        if stack.len() > 64 {
            return None;
        }
    }
    stack.pop()?.kids.into_iter().next()
}

fn from_xml(text: &str, name: &str) -> Vec<Parsed> {
    let Some(root) = tree(text) else {
        return vec![];
    };
    if root.name == "playlist" {
        let title = root
            .kid("title")
            .map(|t| t.text.trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| name.into());
        let mut tracks = Vec::new();
        root.all("track", &mut tracks);
        let songs = tracks
            .iter()
            .map(|t| Wanted {
                title: t.deep_text("title"),
                artist: t.deep_text("creator"),
                album: t.deep_text("album"),
                duration_ms: t.deep_text("duration").parse().unwrap_or(0),
                ..Wanted::default()
            })
            .filter(|w| !w.title.is_empty())
            .collect();
        return vec![Parsed { name: title, songs }];
    }
    if root.name == "plist" {
        return apple_plist(&root);
    }
    vec![]
}

fn dict(d: &Node) -> Vec<(String, &Node)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < d.kids.len() {
        if let (Some(k), Some(v)) = (d.kids.get(i), d.kids.get(i + 1)) {
            if k.name == "key" {
                out.push((k.text.clone(), v));
            }
        }
        i += 2;
    }
    out
}

fn get<'a>(d: &[(String, &'a Node)], k: &str) -> Option<&'a Node> {
    d.iter().find(|(x, _)| x == k).map(|(_, v)| *v)
}

fn apple_plist(root: &Node) -> Vec<Parsed> {
    let Some(top) = root.kid("dict") else {
        return vec![];
    };
    let top = dict(top);
    let Some(tracks) = get(&top, "Tracks") else {
        return vec![];
    };
    let tracks = dict(tracks);
    let lists = get(&top, "Playlists")
        .map(|p| p.kids.clone())
        .unwrap_or_default();
    lists
        .iter()
        .filter_map(|pl| {
            let m = dict(pl);
            let pl_name = get(&m, "Name")?.text.clone();
            if get(&m, "Master").is_some()
                || get(&m, "Distinguished Kind").is_some()
                || get(&m, "Folder").is_some()
            {
                return None;
            }
            let items = get(&m, "Playlist Items")
                .map(|i| i.kids.clone())
                .unwrap_or_default();
            let songs = items
                .iter()
                .filter_map(|item| {
                    let id = get(&dict(item), "Track ID")?.text.clone();
                    let t = dict(get(&tracks, &id)?);
                    let s = |k: &str| get(&t, k).map(|n| n.text.clone()).unwrap_or_default();
                    Some(Wanted {
                        title: s("Name"),
                        artist: s("Artist"),
                        album: s("Album"),
                        duration_ms: s("Total Time").parse().unwrap_or(0),
                        ..Wanted::default()
                    })
                })
                .collect();
            Some(Parsed {
                name: pl_name,
                songs,
            })
        })
        .collect()
}

fn from_json(text: &str, name: &str) -> Vec<Parsed> {
    let Some(root) = json::parse(text) else {
        return vec![];
    };
    if let Some(o) = root.as_object() {
        if let Some(p) = json::o(o, "playlist") {
            let title = json::s(p, "title");
            let songs = json::objs(p, "track")
                .map(|t| {
                    let ids: Vec<String> = match t.get("identifier") {
                        Some(Value::Array(a)) => a
                            .iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect(),
                        Some(Value::String(s)) => vec![s.clone()],
                        _ => vec![],
                    };
                    let mbid = ids
                        .iter()
                        .find(|i| i.contains("musicbrainz.org/recording/"))
                        .and_then(|i| i.rsplit('/').next())
                        .unwrap_or("")
                        .to_string();
                    Wanted {
                        title: json::s(t, "title"),
                        artist: json::s(t, "creator"),
                        album: json::s(t, "album"),
                        duration_ms: json::i(t, "duration"),
                        isrc: String::new(),
                        mbid,
                    }
                })
                .collect();
            return vec![Parsed {
                name: if title.is_empty() { name.into() } else { title },
                songs,
            }];
        }
        if o.contains_key("playlists") {
            return json::objs(o, "playlists")
                .map(|p| {
                    let n = json::s(p, "name");
                    Parsed {
                        name: if n.is_empty() { name.into() } else { n },
                        songs: json::objs(p, "items")
                            .filter_map(|i| json::o(i, "track"))
                            .map(|t| Wanted {
                                title: json::s(t, "trackName"),
                                artist: json::s(t, "artistName"),
                                album: json::s(t, "albumName"),
                                ..Wanted::default()
                            })
                            .collect(),
                    }
                })
                .collect();
        }
    }
    if let Some(arr) = root.as_array() {
        let pick = |t: &json::Obj, ks: &[&str]| {
            ks.iter()
                .map(|k| json::s(t, k))
                .find(|v| !v.is_empty())
                .unwrap_or_default()
        };
        let songs = arr
            .iter()
            .filter_map(|v| v.as_object())
            .map(|t| Wanted {
                title: pick(t, &["title", "name", "trackName"]),
                artist: pick(t, &["artist", "artistName"]),
                album: json::s(t, "album"),
                ..Wanted::default()
            })
            .collect();
        return vec![Parsed {
            name: name.into(),
            songs,
        }];
    }
    vec![]
}

// ------------------------------------------------------------------ writing

/// M3U, as 0.20.4 writes it.
pub fn to_m3u(name: &str, tracks: &[Track]) -> String {
    let mut s = format!("#EXTM3U\n#PLAYLIST:{name}\n");
    for t in tracks {
        s.push_str(&format!(
            "#EXTINF:{},{} - {}\n",
            t.duration_ms / 1000,
            t.artist,
            t.title
        ));
        let num = if t.track_no > 0 {
            format!("{:02} ", t.track_no)
        } else {
            String::new()
        };
        let aa = if t.album_artist.is_empty() {
            &t.artist
        } else {
            &t.album_artist
        };
        let parts = [aa.clone(), t.album.clone(), format!("{num}{}", t.title)];
        s.push_str(
            &parts
                .iter()
                .map(|p| p.replace('/', "-"))
                .collect::<Vec<_>>()
                .join("/"),
        );
        s.push('\n');
    }
    s
}

/// CSV, as 0.20.4 writes it.
pub fn to_csv(tracks: &[Track]) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut s = String::from("Title,Artist,Album,Duration (ms),ISRC\n");
    for t in tracks {
        s.push_str(&format!(
            "{},{},{},{},{}\n",
            q(&t.title),
            q(&t.artist),
            q(&t.album),
            t.duration_ms,
            q(&t.isrc)
        ));
    }
    s
}

/// JSPF (ListenBrainz), as 0.20.4 writes it.
pub fn to_jspf(name: &str, tracks: &[Track]) -> String {
    let list: Vec<Value> = tracks
        .iter()
        .map(|t| {
            let mut o = json!({"title": t.title, "creator": t.artist, "album": t.album, "duration": t.duration_ms});
            if !t.mbid.is_empty() {
                if let Some(m) = o.as_object_mut() {
                    m.insert("identifier".into(), json!([format!("https://musicbrainz.org/recording/{}", t.mbid)]));
                }
            }
            o
        })
        .collect();
    json::text(&json!({"playlist": {"title": name, "creator": "Plenty Music", "track": list}}))
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// XSPF (new in the rewrite, so export goes every way import does).
pub fn to_xspf(name: &str, tracks: &[Track]) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\">\n");
    s.push_str(&format!(
        "  <title>{}</title>\n  <creator>Plenty Music</creator>\n  <trackList>\n",
        xml_escape(name)
    ));
    for t in tracks {
        s.push_str(&format!(
            "    <track><title>{}</title><creator>{}</creator><album>{}</album><duration>{}</duration></track>\n",
            xml_escape(&t.title),
            xml_escape(&t.artist),
            xml_escape(&t.album),
            t.duration_ms
        ));
    }
    s.push_str("  </trackList>\n</playlist>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    // 0.20.4's PlaylistFilesTest and XmlSafetyTest, as vectors
    #[test]
    fn exportify_csv() {
        let csv = "\"Track URI\",\"Track Name\",\"Artist Name(s)\",\"Album Name\",\"Duration (ms)\",\"ISRC\"\n\"spotify:track:1\",\"Hey Jude\",\"The Beatles\",\"1\",\"431000\",\"GBAYE0601690\"\n\"spotify:track:2\",\"Song, with comma\",\"A;B\",\"X\",\"1000\",\"\"\n";
        let p = parse(csv.as_bytes(), Some("Road trip.csv")).unwrap();
        assert_eq!(p[0].name, "Road trip");
        assert_eq!(p[0].songs.len(), 2);
        assert_eq!(p[0].songs[0].isrc, "GBAYE0601690");
        assert_eq!(p[0].songs[1].title, "Song, with comma");
        assert_eq!(p[0].songs[1].artist, "A, B");
    }

    #[test]
    fn m3u_with_extinf() {
        let t = "#EXTM3U\n#PLAYLIST:Night\n#EXTINF:215,Mira Vale - Golden Hour\n/music/Mira Vale/Night/01 Golden Hour.flac\nArtist/Album/03 Plain Name.mp3\n";
        let p = parse(t.as_bytes(), Some("x.m3u8")).unwrap();
        assert_eq!(p[0].name, "Night");
        assert_eq!(
            (
                p[0].songs[0].title.as_str(),
                p[0].songs[0].artist.as_str(),
                p[0].songs[0].duration_ms
            ),
            ("Golden Hour", "Mira Vale", 215_000)
        );
        assert_eq!(
            (p[0].songs[1].title.as_str(), p[0].songs[1].artist.as_str()),
            ("Plain Name", "Artist")
        );
    }

    #[test]
    fn xspf_and_jspf_and_spotify() {
        let x = r#"<?xml version="1.0"?><playlist version="1" xmlns="http://xspf.org/ns/0/"><title>Mix</title><trackList><track><title>A</title><creator>B</creator><duration>1000</duration></track></trackList></playlist>"#;
        let p = parse(x.as_bytes(), Some("m.xspf")).unwrap();
        assert_eq!(
            (p[0].name.as_str(), p[0].songs[0].title.as_str()),
            ("Mix", "A")
        );
        let j = r#"{"playlist":{"title":"LB","track":[{"title":"T","creator":"C","identifier":["https://musicbrainz.org/recording/abc"]}]}}"#;
        assert_eq!(
            parse(j.as_bytes(), Some("l.jspf")).unwrap()[0].songs[0].mbid,
            "abc"
        );
        let s = r#"{"playlists":[{"name":"Gym","items":[{"track":{"trackName":"T1","artistName":"A1","albumName":"B1"}}]},{"name":"Empty","items":[]}]}"#;
        let p = parse(s.as_bytes(), Some("Playlist1.json")).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].name, "Gym");
    }

    #[test]
    fn round_trips() {
        let tracks = vec![Track {
            title: "Quote \"me\"".into(),
            artist: "Art".into(),
            album: "Alb".into(),
            duration_ms: 1000,
            mbid: "m1".into(),
            ..Track::default()
        }];
        assert_eq!(
            parse(to_csv(&tracks).as_bytes(), Some("x.csv")).unwrap()[0].songs[0].title,
            "Quote \"me\""
        );
        let x = parse(to_xspf("Mine & yours", &tracks).as_bytes(), Some("x.xspf")).unwrap();
        assert_eq!(x[0].name, "Mine & yours");
        assert_eq!(x[0].songs[0].title, "Quote \"me\"");
        assert_eq!(
            parse(to_jspf("J", &tracks).as_bytes(), None).unwrap()[0].songs[0].mbid,
            "m1"
        );
        assert_eq!(
            to_m3u("N", &tracks),
            "#EXTM3U\n#PLAYLIST:N\n#EXTINF:1,Art - Quote \"me\"\nArt/Alb/Quote \"me\"\n"
        );
    }

    #[test]
    fn entities_refused_and_apple_library_reads() {
        let bomb = r#"<?xml version="1.0"?><!DOCTYPE lolz [<!ENTITY lol "lol">]><playlist><trackList><track><title>&lol;</title></track></trackList></playlist>"#;
        assert_eq!(
            parse(bomb.as_bytes(), Some("b.xspf")),
            Err(Refused::Entities)
        );
        let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Tracks</key><dict><key>1</key><dict><key>Track ID</key><integer>1</integer><key>Name</key><string>Song</string><key>Artist</key><string>Sam</string></dict></dict>
<key>Playlists</key><array><dict><key>Name</key><string>Mine</string><key>Playlist Items</key><array><dict><key>Track ID</key><integer>1</integer></dict></array></dict></array>
</dict></plist>"#;
        let p = parse(plist.as_bytes(), Some("Library.xml")).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(
            (p[0].name.as_str(), p[0].songs[0].title.as_str()),
            ("Mine", "Song")
        );
    }

    #[test]
    fn utf16_apple_text() {
        let text = "Name\tArtist\tAlbum\tTime\nSong\tSam\tAl\t200\n";
        let mut b = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            b.extend_from_slice(&u.to_le_bytes());
        }
        let p = parse(&b, Some("x.txt")).unwrap();
        assert_eq!(p[0].songs[0].duration_ms, 200_000);
    }
}
