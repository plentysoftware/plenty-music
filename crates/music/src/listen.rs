//! Listen (0.20.4's `Listen`, `ListenHistory`, `Links`): what a song turned out to be (`Found`), the list of finds
//! (`files/listen_history.json`, `listen_sent.txt`, `listen_removed.txt`), the clips waiting for a connection, the
//! song finders' requests and answers (Shazam, AudD, ACRCloud), and the links to other services.

use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::{json, Map, Value};

use crate::json::{self, Obj, Out};

/// The rate Listen records at.
pub const RATE: u32 = 16_000;
/// The list keeps at most this many finds.
pub const KEEP: usize = 500;

/// What a song turned out to be.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    /// Title.
    pub title: String,
    /// Artist.
    pub artist: String,
    /// Album.
    pub album: String,
    /// Year (as text).
    pub year: String,
    /// ISRC.
    pub isrc: String,
    /// Cover address.
    pub cover: Option<String>,
    /// Links the song finder gave: service id → address.
    pub links: Vec<(String, String)>,
    /// When it was found (ms).
    pub at: i64,
    /// Who found it ("Shazam").
    pub by: String,
    /// The matching song in the library (its key).
    pub library_key: Option<String>,
    /// Length, ms.
    pub duration_ms: i64,
}

impl Found {
    /// From JSON (`latitude` and `longitude` were never filled, and are dropped).
    pub fn from_json(o: &Obj) -> Found {
        let links = json::o(o, "links")
            .map(|l| {
                l.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        Found {
            title: json::s(o, "title"),
            artist: json::s(o, "artist"),
            album: json::s(o, "album"),
            year: json::s(o, "year"),
            isrc: json::s(o, "isrc"),
            cover: json::opt_s(o, "cover"),
            links,
            at: json::i(o, "at"),
            by: json::s(o, "by"),
            library_key: json::opt_s(o, "libraryKey"),
            duration_ms: json::i(o, "durationMs"),
        }
    }

    /// As 0.20.4 writes it (and sends it to Plenty Connect).
    pub fn to_json(&self) -> Obj {
        let mut links = Map::new();
        for (k, v) in &self.links {
            links.insert(k.clone(), Value::String(v.clone()));
        }
        Out::new()
            .s("title", &self.title)
            .s("artist", &self.artist)
            .s("album", &self.album)
            .s("year", &self.year)
            .s("isrc", &self.isrc)
            .opt_s("cover", &self.cover)
            .v("links", Value::Object(links))
            .i("at", self.at)
            .s("by", &self.by)
            .opt_s("libraryKey", &self.library_key)
            .i("durationMs", self.duration_ms)
            .done()
    }

    /// A find from the server's list (`foundFrom`): title, artist, album, year, isrc, cover, at, by.
    pub fn from_server(o: &Obj) -> Found {
        Found {
            title: json::s(o, "title"),
            artist: json::s(o, "artist"),
            album: json::s(o, "album"),
            year: json::s(o, "year"),
            isrc: json::s(o, "isrc"),
            cover: Some(json::s(o, "cover")).filter(|c| !c.is_empty()),
            links: Vec::new(),
            at: json::s(o, "at").parse().unwrap_or(0),
            by: json::s(o, "by"),
            library_key: None,
            duration_ms: 0,
        }
    }

    /// How a find is known between this phone and the server: "at|title" (a new line in the title as a space).
    pub fn key(&self) -> String {
        format!("{}|{}", self.at, self.title.replace('\n', " "))
    }

    /// The same find twice (the same song within ten minutes).
    pub fn same(&self, other: &Found) -> bool {
        self.title == other.title
            && self.artist == other.artist
            && (self.at - other.at).abs() < 600_000
    }
}

/// Reads `listen_history.json`.
pub fn read(text: &str) -> Vec<Found> {
    json::list(text).iter().map(Found::from_json).collect()
}

/// `listen_history.json` as 0.20.4 writes it: newest first, at most 500.
pub fn write(list: &[Found]) -> String {
    let mut v = list.to_vec();
    v.sort_by_key(|f| std::cmp::Reverse(f.at));
    v.truncate(KEEP);
    json::list_text(v.iter().map(Found::to_json))
}

/// Adds a find to the front, replacing the same one.
pub fn add(list: &mut Vec<Found>, f: Found) {
    list.retain(|x| !x.same(&f));
    list.insert(0, f);
}

/// Finds from the server (or a file) this phone hasn't got, never ones taken off here: the ones to add.
pub fn to_merge(have: &[Found], incoming: &[Found], gone: &[String]) -> Vec<Found> {
    let mut add: Vec<Found> = Vec::new();
    for f in incoming {
        if f.title.trim().is_empty() || gone.contains(&f.key()) {
            continue;
        }
        if have.iter().chain(add.iter()).any(|h| h.same(f)) {
            continue;
        }
        add.push(f.clone());
    }
    add
}

/// Reads `listen_sent.txt` or `listen_removed.txt` (one key a line).
pub fn lines(text: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for l in text.lines().filter(|l| !l.trim().is_empty()) {
        if !v.iter().any(|x| x == l) {
            v.push(l.to_string());
        }
    }
    v
}

/// Writes them back (sent keeps the newest 1000).
pub fn lines_text(v: &[String], keep: Option<usize>) -> String {
    let n = v.len();
    let skip = keep.map(|k| n.saturating_sub(k)).unwrap_or(0);
    v.iter().skip(skip).cloned().collect::<Vec<_>>().join("\n")
}

/// The body that takes finds off the server (`/api/v1/music/finds/remove`).
pub fn remove_body(gone: &[String]) -> Value {
    let finds: Vec<Value> = gone
        .iter()
        .map(|k| {
            let (at, title) = k.split_once('|').unwrap_or((k, ""));
            json!({"at": at.parse::<i64>().unwrap_or(0), "title": title})
        })
        .collect();
    json!({ "finds": finds })
}

/// A 16 kHz mono WAV of a clip (what AudD and ACRCloud get, and what waits in `listen_offline/`).
pub fn wav(pcm: &[i16]) -> Vec<u8> {
    let data = (pcm.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for s in pcm {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

/// The samples in a waiting clip (after its 44-byte header).
pub fn wav_samples(bytes: &[u8]) -> Vec<i16> {
    bytes
        .get(44..)
        .unwrap_or(&[])
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| {
            i16::from_le_bytes([
                c.first().copied().unwrap_or(0),
                c.get(1).copied().unwrap_or(0),
            ])
        })
        .collect()
}

// ------------------------------------------------------------------ the song finders

/// Shazam's address for one try (two fresh UUIDs, upper and lower case as 0.20.4).
pub fn shazam_url(uuid_a: &str, uuid_b: &str) -> String {
    format!(
        "https://amp.shazam.com/discovery/v5/en/US/android/-/tag/{}/{}?sync=true&webv3=true&sampling=true&connected=&shazamapiversion=v3&sharehub=true&video=v3",
        uuid_a.to_uppercase(),
        uuid_b
    )
}

/// Shazam's request body: the fingerprint (`data:audio/vnd.shazam.sig;base64,…`), how long the clip was, now.
pub fn shazam_body(sig_uri: &str, samples: usize, now: i64, timezone: &str) -> Value {
    json!({
        "geolocation": {"altitude": 300, "latitude": 45, "longitude": 2},
        "signature": {"samplems": samples as i64 * 1000 / RATE as i64, "timestamp": now, "uri": sig_uri},
        "timestamp": now,
        "timezone": timezone,
    })
}

/// The time zones Shazam's body names, one picked at random each time (as 0.20.4).
pub const TIMEZONES: [&str; 6] = [
    "Australia/Brisbane",
    "Europe/London",
    "America/New_York",
    "Europe/Paris",
    "Asia/Tokyo",
    "Australia/Sydney",
];

/// What Shazam said: None when it doesn't know.
pub fn shazam_answer(v: &Value) -> Option<Found> {
    let r = v.as_object()?;
    let track = json::o(r, "track")?;
    if json::a(r, "matches").is_empty() {
        return None;
    }
    let meta: Vec<&Obj> = json::a(track, "sections")
        .first()
        .and_then(|s| s.as_object())
        .map(|s| json::objs(s, "metadata").collect())
        .unwrap_or_default();
    let meta_text = |title: &str| {
        meta.iter()
            .find(|m| json::s(m, "title") == title)
            .map(|m| json::s(m, "text"))
            .unwrap_or_default()
    };
    let mut links: Vec<(String, String)> = Vec::new();
    let mut put = |k: &str, v: String| {
        links.retain(|(x, _)| x != k);
        links.push((k.to_string(), v));
    };
    if let Some(hub) = json::o(track, "hub") {
        for opt in json::objs(hub, "options") {
            if let Some(a) =
                json::objs(opt, "actions").find(|a| json::s(a, "uri").starts_with("http"))
            {
                put("appleMusic", json::s(a, "uri"));
            }
        }
        for p in json::objs(hub, "providers") {
            let uri = json::a(p, "actions")
                .first()
                .and_then(|a| a.as_object())
                .map(|a| json::s(a, "uri"))
                .unwrap_or_default();
            match json::s(p, "type").to_lowercase().as_str() {
                "spotify" if !uri.is_empty() => put("spotify", uri),
                "youtubemusic" if !uri.is_empty() => put("youtubeMusic", uri),
                _ => {}
            }
        }
    }
    let images = json::o(track, "images");
    let cover = images
        .map(|i| {
            let hq = json::s(i, "coverarthq");
            if hq.is_empty() {
                json::s(i, "coverart")
            } else {
                hq
            }
        })
        .filter(|c| !c.is_empty());
    Some(Found {
        title: json::s(track, "title"),
        artist: json::s(track, "subtitle"),
        album: meta_text("Album"),
        year: meta_text("Released"),
        isrc: json::s(track, "isrc"),
        cover,
        links,
        by: "Shazam".into(),
        ..Found::default()
    })
}

/// What AudD said: Ok(None) when it doesn't know; Err(its words) when it refused.
pub fn audd_answer(v: &Value) -> Result<Option<Found>, String> {
    let r = v.as_object().ok_or("AudD said no")?;
    if json::s(r, "status") != "success" {
        let m = json::o(r, "error")
            .map(|e| json::s(e, "error_message"))
            .unwrap_or_default();
        return Err(if m.is_empty() {
            "AudD said no".into()
        } else {
            m
        });
    }
    let Some(res) = json::o(r, "result") else {
        return Ok(None);
    };
    let mut links = Vec::new();
    let apple = json::o(res, "apple_music");
    if let Some(u) = apple.map(|a| json::s(a, "url")).filter(|u| !u.is_empty()) {
        links.push(("appleMusic".to_string(), u));
    }
    let spotify = json::o(res, "spotify");
    if let Some(u) = spotify
        .and_then(|s| json::o(s, "external_urls"))
        .map(|e| json::s(e, "spotify"))
        .filter(|u| !u.is_empty())
    {
        links.push(("spotify".to_string(), u));
    }
    let cover = spotify
        .and_then(|s| json::o(s, "album"))
        .and_then(|a| json::a(a, "images").first())
        .and_then(|i| i.as_object())
        .map(|i| json::s(i, "url"))
        .filter(|u| !u.is_empty());
    Ok(Some(Found {
        title: json::s(res, "title"),
        artist: json::s(res, "artist"),
        album: json::s(res, "album"),
        year: json::s(res, "release_date").chars().take(4).collect(),
        isrc: apple.map(|a| json::s(a, "isrc")).unwrap_or_default(),
        cover,
        links,
        by: "AudD".into(),
        ..Found::default()
    }))
}

/// ACRCloud's signature for one try: HMAC-SHA1 of "POST\n/v1/identify\n<key>\naudio\n1\n<seconds>", base64.
pub fn acr_signature(key: &str, secret: &str, seconds: i64) -> String {
    let to_sign = format!("POST\n/v1/identify\n{key}\naudio\n1\n{seconds}");
    let Ok(mut mac) = Hmac::<sha1::Sha1>::new_from_slice(secret.as_bytes()) else {
        return String::new();
    };
    mac.update(to_sign.as_bytes());
    base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes())
}

/// ACRCloud's address for a host the person typed.
pub fn acr_url(host: &str) -> String {
    let h = host
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/');
    format!("https://{h}/v1/identify")
}

/// What ACRCloud said: Ok(None) when it doesn't know (code 1001), Err(its words) when it refused. A hummed song
/// counts too.
pub fn acr_answer(v: &Value) -> Result<Option<Found>, String> {
    let r = v.as_object().ok_or("ACRCloud said no")?;
    let status = json::o(r, "status");
    let code = status.map(|s| json::i(s, "code")).unwrap_or(0);
    if code == 1001 {
        return Ok(None);
    }
    if code != 0 {
        let m = status.map(|s| json::s(s, "msg")).unwrap_or_default();
        return Err(if m.is_empty() {
            "ACRCloud said no".into()
        } else {
            m
        });
    }
    let meta = json::o(r, "metadata");
    let m = meta.and_then(|m| {
        json::objs(m, "music")
            .next()
            .or_else(|| json::objs(m, "humming").next())
    });
    let Some(m) = m else {
        return Ok(None);
    };
    let mut links = Vec::new();
    if let Some(id) = json::o(m, "external_metadata")
        .and_then(|e| json::o(e, "spotify"))
        .and_then(|s| json::o(s, "track"))
        .map(|t| json::s(t, "id"))
        .filter(|i| !i.is_empty())
    {
        links.push((
            "spotify".to_string(),
            format!("https://open.spotify.com/track/{id}"),
        ));
    }
    Ok(Some(Found {
        title: json::s(m, "title"),
        artist: json::objs(m, "artists")
            .map(|a| json::s(a, "name"))
            .collect::<Vec<_>>()
            .join(", "),
        album: json::o(m, "album")
            .map(|a| json::s(a, "name"))
            .unwrap_or_default(),
        year: json::s(m, "release_date").chars().take(4).collect(),
        isrc: json::o(m, "external_ids")
            .map(|e| json::s(e, "isrc"))
            .unwrap_or_default(),
        cover: None,
        links,
        by: "ACRCloud".into(),
        duration_ms: json::i(m, "duration_ms"),
        ..Found::default()
    }))
}

/// A multipart form body (fields, then one file).
pub fn multipart(
    boundary: &str,
    fields: &[(&str, &str)],
    file_field: &str,
    file_name: &str,
    mime: &str,
    bytes: &[u8],
) -> Vec<u8> {
    let mut b = Vec::new();
    for (k, v) in fields {
        b.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    b.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{file_field}\"; filename=\"{file_name}\"\r\nContent-Type: {mime}\r\n\r\n").as_bytes(),
    );
    b.extend_from_slice(bytes);
    b.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    b
}

// ------------------------------------------------------------------ links

/// The services Listen can link to: id, name, search address prefix (the query goes on the end, encoded).
pub const SERVICES: [(&str, &str, &str); 9] = [
    (
        "appleMusic",
        "Apple Music",
        "https://music.apple.com/search?term=",
    ),
    ("spotify", "Spotify", "https://open.spotify.com/search/"),
    (
        "youtubeMusic",
        "YouTube Music",
        "https://music.youtube.com/search?q=",
    ),
    ("qobuz", "Qobuz", "https://www.qobuz.com/search?q="),
    ("tidal", "Tidal", "https://listen.tidal.com/search?q="),
    ("deezer", "Deezer", "https://www.deezer.com/search/"),
    (
        "amazonMusic",
        "Amazon Music",
        "https://music.amazon.com/search/",
    ),
    (
        "soundcloud",
        "SoundCloud",
        "https://soundcloud.com/search?q=",
    ),
    ("bandcamp", "Bandcamp", "https://bandcamp.com/search?q="),
];

/// Text made safe for an address, as 0.20.4's `Http.enc` (UTF-8, spaces as %20).
pub fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.*".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Parameters as an address's query (`Http.query`), leaving out the empty ones given as None.
pub fn query(params: &[(&str, Option<String>)]) -> String {
    params
        .iter()
        .filter_map(|(k, v)| v.as_ref().map(|v| format!("{}={}", enc(k), enc(v))))
        .collect::<Vec<_>>()
        .join("&")
}

/// For each service turned on (in the services' order): the exact link if known, else a search.
pub fn links_for(
    f: &Found,
    on: &[String],
    exact: &[(String, String)],
) -> Vec<(String, String, String)> {
    let q = format!("{} {}", f.title, f.artist);
    SERVICES
        .iter()
        .filter(|(id, _, _)| on.iter().any(|o| o == id))
        .map(|(id, name, search)| {
            let link = exact
                .iter()
                .chain(f.links.iter())
                .find(|(k, _)| k == id)
                .map(|(_, v)| v.clone())
                .unwrap_or_else(|| format!("{search}{}", enc(&q)));
            (id.to_string(), name.to_string(), link)
        })
        .collect()
}

/// Odesli's address for a find's own link (None when it has none), with the person's key if set.
pub fn odesli_url(f: &Found, key: &str) -> Option<String> {
    let seed = f
        .links
        .iter()
        .find(|(k, _)| k == "appleMusic")
        .or_else(|| f.links.iter().find(|(k, _)| k == "spotify"))?;
    let mut u = format!(
        "https://api.song.link/v1-alpha.1/links?url={}&userCountry=AU",
        enc(&seed.1)
    );
    if !key.is_empty() {
        u.push_str(&format!("&key={}", enc(key)));
    }
    Some(u)
}

/// Odesli's answer: service id → link.
pub fn odesli_answer(v: &Value) -> Vec<(String, String)> {
    v.as_object()
        .and_then(|o| json::o(o, "linksByPlatform"))
        .map(|l| {
            l.iter()
                .filter_map(|(k, v)| {
                    let u = v.as_object().map(|x| json::s(x, "url")).unwrap_or_default();
                    (!u.is_empty()).then(|| (k.clone(), u))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIND: &str = r#"{"title":"Golden Hour","artist":"Mira Vale","album":"Night","year":"2021","isrc":"X1","cover":"https://c/x.jpg","links":{"appleMusic":"https://music.apple.com/x"},"at":1700000000000,"by":"Shazam","libraryKey":"a|1","durationMs":0}"#;

    #[test]
    fn find_round_trip_and_location_dropped() {
        let with_place = FIND.replace(
            r#""by":"Shazam","#,
            r#""by":"Shazam","latitude":1.5,"longitude":2.5,"#,
        );
        let list = read(&format!("[{with_place}]"));
        assert_eq!(write(&list), format!("[{FIND}]"));
    }

    #[test]
    fn key_is_when_and_title() {
        let f = Found {
            title: "Song\nTwo".into(),
            at: 1234,
            ..Found::default()
        };
        assert_eq!(f.key(), "1234|Song Two");
    }

    #[test]
    fn merge_never_brings_back_removed() {
        let have = read(&format!("[{FIND}]"));
        let mut other = have[0].clone();
        other.at += 700_000;
        let mut gone = other.clone();
        gone.title = "Gone".into();
        let add = to_merge(
            &have,
            &[have[0].clone(), other.clone(), gone.clone()],
            &[gone.key()],
        );
        assert_eq!(add, vec![other]);
    }

    #[test]
    fn wav_header() {
        let w = wav(&[1, -1]);
        assert_eq!(w.len(), 48);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(wav_samples(&w), vec![1, -1]);
    }

    #[test]
    fn shazam_reads_its_answer() {
        let v: Value = serde_json::from_str(r#"{"matches":[{}],"track":{"title":"T","subtitle":"A","isrc":"I","images":{"coverart":"c"},"sections":[{"metadata":[{"title":"Album","text":"Al"},{"title":"Released","text":"2020"}]}],"hub":{"options":[{"actions":[{"uri":"intent:x"},{"uri":"https://apple/x"}]}],"providers":[{"type":"SPOTIFY","actions":[{"uri":"spotify:x"}]}]}}}"#).unwrap();
        let f = shazam_answer(&v).unwrap();
        assert_eq!(
            (f.title.as_str(), f.album.as_str(), f.year.as_str()),
            ("T", "Al", "2020")
        );
        assert_eq!(f.cover.as_deref(), Some("c"));
        assert_eq!(
            f.links,
            vec![
                ("appleMusic".to_string(), "https://apple/x".to_string()),
                ("spotify".to_string(), "spotify:x".to_string())
            ]
        );
        assert!(shazam_answer(&serde_json::json!({"matches":[]})).is_none());
    }

    #[test]
    fn acr_and_audd() {
        assert_eq!(
            acr_answer(&serde_json::json!({"status":{"code":1001}})),
            Ok(None)
        );
        assert!(acr_answer(&serde_json::json!({"status":{"code":3001,"msg":"bad key"}})).is_err());
        let f = acr_answer(&serde_json::json!({"status":{"code":0},"metadata":{"humming":[{"title":"H","artists":[{"name":"A"},{"name":"B"}]}]}})).unwrap().unwrap();
        assert_eq!(f.artist, "A, B");
        assert_eq!(
            acr_url("https://identify-eu-west-1.acrcloud.com/"),
            "https://identify-eu-west-1.acrcloud.com/v1/identify"
        );
        assert_eq!(acr_signature("k", "s", 1).len(), 28);
        assert!(
            audd_answer(&serde_json::json!({"status":"error","error":{"error_message":"no"}}))
                .is_err()
        );
        assert_eq!(
            audd_answer(&serde_json::json!({"status":"success","result":null})),
            Ok(None)
        );
    }

    #[test]
    fn links() {
        let f = Found {
            title: "Golden Hour".into(),
            artist: "Mira".into(),
            links: vec![("spotify".into(), "https://s/1".into())],
            ..Found::default()
        };
        let l = links_for(&f, &["spotify".into(), "appleMusic".into()], &[]);
        assert_eq!(
            l[0].2,
            "https://music.apple.com/search?term=Golden%20Hour%20Mira"
        );
        assert_eq!(l[1].2, "https://s/1");
        assert_eq!(
            odesli_url(&f, "").unwrap(),
            "https://api.song.link/v1-alpha.1/links?url=https%3A%2F%2Fs%2F1&userCountry=AU"
        );
        let r = remove_body(&["12|A b".into()]);
        assert_eq!(r.to_string(), r#"{"finds":[{"at":12,"title":"A b"}]}"#);
    }
}
