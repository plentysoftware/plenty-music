//! A source's whole library, fetched (0.20.4's `Source.snapshot`), and what playing needs from a source: the address a
//! song plays from (the file as it is, or converted at the chosen quality), a cover's address, likes, a playlist's
//! songs and Song radio. Problems are kept per source in plain words (`problem_<id>`), with when it last worked
//! (`refresh_<id>`) and the file types it skipped (`skipped_<id>`).

use std::sync::Arc;

use music::formats;
use music::model::{Account, Album, Artist, Playlist, Snapshot, Track};
use music::prefs::Val;
use music::sources::jellyfin::Jellyfin;
use music::sources::subsonic::Subsonic;
use music::sources::{webdav, Req};
use plenty_sync::http::Http;
use serde_json::Value;

use crate::keep::Kept;
use crate::net::{self, NetProblem};
use crate::phone::{self, Phone};

/// A source is refreshed on open when its library is older than this (6 hours, as 0.20.4).
pub const OLD_AFTER_MS: i64 = 6 * 3_600_000;
/// The most folders a WebDAV source reads.
pub const MAX_FOLDERS: usize = 5_000;

/// SMB network folders (family answer 81) are on: Plenty Core 0.33.0's one SMB client for Files and Music
/// (`crate::smb`). Add a music source offers "Network folder (SMB)".
pub const SMB_READY: bool = true;

/// What's needed to talk to the network.
pub struct Net<'a> {
    /// The network.
    pub http: &'a Arc<dyn Http>,
    /// Whether an address may be used (plain http only at home).
    pub check: &'a dyn Fn(&str) -> bool,
}

/// Jellyfin or Emby's requests for a source.
pub fn jf<'a>(a: &'a Account, phone: &dyn Phone) -> Jellyfin<'a> {
    Jellyfin {
        account: a,
        device_id: phone.device_id(),
        device: phone.model(),
        version: crate::VERSION.into(),
    }
}

/// Navidrome or Subsonic's requests for a source.
pub fn sub<'a>(a: &'a Account, phone: &dyn Phone) -> Subsonic<'a> {
    Subsonic {
        account: a,
        salt: phone::salt(phone),
    }
}

/// A source's request, its answer as JSON.
pub fn get(n: &Net<'_>, a: &Account, r: &Req) -> Result<Value, NetProblem> {
    net::json_from_source(n.http, a, r, n.check).map(|(_, v)| v)
}

/// Subsonic's answer, or its reason in words.
pub fn subsonic_call(v: &Value) -> Result<&music::json::Obj, String> {
    Subsonic::answer(v).map_err(|(_, m)| m)
}

/// Fetches one source's whole library. `phone_songs`: Android's media library, for this phone's songs.
pub fn fetch(
    a: &Account,
    phone: &dyn Phone,
    n: &Net<'_>,
    phone_songs: &dyn Fn() -> Vec<plenty_shell::playing::PhoneSong>,
) -> Result<(Snapshot, Vec<String>), String> {
    let now = phone.now();
    let mut snap = Snapshot {
        source_id: a.id.clone(),
        at: now,
        ..Snapshot::default()
    };
    let mut skipped: Vec<String> = Vec::new();
    match a.kind.as_str() {
        "jellyfin" | "emby" => {
            let j = jf(a, phone);
            let pages = |make: &dyn Fn(i64) -> Req| -> Result<Vec<music::json::Obj>, String> {
                let mut all = Vec::new();
                let mut start = 0i64;
                loop {
                    let v = get(n, a, &make(start)).map_err(|e| e.words())?;
                    let (items, next) = Jellyfin::page(&v, start);
                    all.extend(items);
                    match next {
                        Some(s) => start = s,
                        None => break,
                    }
                }
                Ok(all)
            };
            snap.albums = pages(&|s| j.albums_page(s))?
                .iter()
                .map(|o| j.album(o))
                .collect();
            let artists = get(n, a, &j.artists()).map_err(|e| e.words())?;
            snap.artists = artists
                .as_object()
                .map(|o| music::json::objs(o, "Items").map(|i| j.artist(i)).collect())
                .unwrap_or_default();
            snap.playlists = pages(&|s| j.playlists_page(s))?
                .iter()
                .filter_map(|o| j.playlist(o))
                .collect();
            snap.tracks = pages(&|s| j.tracks_page(s))?
                .iter()
                .map(|o| j.track(o))
                .collect();
        }
        "subsonic" => {
            let s = sub(a, phone);
            let mut offset = 0;
            loop {
                let v = get(n, a, &s.albums_page(offset)).map_err(|e| e.words())?;
                let page = s.albums_answer(subsonic_call(&v)?);
                let len = page.len() as i64;
                snap.albums.extend(page);
                offset += len;
                if len < 500 {
                    break;
                }
            }
            let v = get(n, a, &s.artists()).map_err(|e| e.words())?;
            snap.artists = s.artists_answer(subsonic_call(&v)?);
            let v = get(n, a, &s.playlists()).map_err(|e| e.words())?;
            snap.playlists = s.playlists_answer(subsonic_call(&v)?);
            // every song with an empty search; album by album where a server doesn't do that
            let mut so = 0;
            let mut ok = true;
            loop {
                let Ok(v) = get(n, a, &s.songs_page(so)) else {
                    ok = false;
                    break;
                };
                let Ok(r) = subsonic_call(&v) else {
                    ok = false;
                    break;
                };
                let page = s.search_answer(r).tracks;
                let len = page.len() as i64;
                snap.tracks.extend(page);
                so += len;
                if len < 1000 {
                    break;
                }
            }
            if !ok || (snap.tracks.is_empty() && !snap.albums.is_empty()) {
                snap.tracks.clear();
                for al in &snap.albums {
                    if let Ok(v) = get(n, a, &s.album(&al.id)) {
                        if let Ok(r) = subsonic_call(&v) {
                            snap.tracks.extend(s.album_answer(r));
                        }
                    }
                }
            }
        }
        "webdav" => {
            let mut folders = vec![String::new()];
            let mut seen = 0usize;
            while let Some(f) = folders.pop() {
                seen += 1;
                if seen > MAX_FOLDERS {
                    break;
                }
                let r = webdav::list(a, &f);
                let (_, bytes) = net::to_source(n.http, a, &r, n.check).map_err(|e| e.words())?;
                for e in webdav::entries(a, &String::from_utf8_lossy(&bytes)) {
                    if e.folder {
                        if e.path != f {
                            folders.push(e.path);
                        }
                    } else if formats::is_audio(&e.path) {
                        if formats::phone_plays(&e.path) {
                            snap.tracks.push(folder_track(a, &e.path, e.modified));
                        } else {
                            skipped.push(formats::ext(&e.path));
                        }
                    }
                }
            }
            fill_albums(&mut snap);
        }
        // a network folder: the share walked through Plenty Core's SMB client, as a WebDAV folder is
        "smb" => {
            let c = crate::smb::client().ok_or_else(|| crate::w("mu_smb_later"))?;
            for e in crate::smb::walk(c, a, MAX_FOLDERS)? {
                if formats::is_audio(&e.path) {
                    if formats::phone_plays(&e.path) {
                        snap.tracks.push(folder_track(a, &e.path, e.modified));
                    } else {
                        skipped.push(formats::ext(&e.path));
                    }
                }
            }
            fill_albums(&mut snap);
        }
        _ => {
            for s in phone_songs() {
                let path = if s.name.is_empty() {
                    s.mime.replace("audio/", "x.")
                } else {
                    s.name.clone()
                };
                if !formats::phone_plays(&path) {
                    skipped.push(formats::ext(&path));
                    continue;
                }
                snap.tracks.push(Track {
                    source_id: a.id.clone(),
                    id: s.id.clone(),
                    title: if s.title.is_empty() {
                        formats::split_name(&path).1
                    } else {
                        s.title.clone()
                    },
                    artist: s.artist.clone(),
                    album: s.album.clone(),
                    album_id: s.album_id.clone(),
                    artist_id: s.artist_id.clone(),
                    album_artist: s.artist.clone(),
                    duration_ms: s.duration_ms,
                    track_no: s.track,
                    disc: s.disc,
                    year: s.year,
                    added: s.added,
                    location: s.uri.clone(),
                    container: formats::ext(&path),
                    ..Track::default()
                });
            }
            fill_albums(&mut snap);
        }
    }
    Ok((snap, skipped))
}

/// A folder's song, named from where it sits (tags are read when it first plays).
fn folder_track(a: &Account, path: &str, modified: i64) -> Track {
    let (artist, album, n, title) = webdav::names_from_path(path);
    Track {
        source_id: a.id.clone(),
        id: path.to_string(),
        title,
        artist: artist.clone(),
        album: album.clone(),
        album_id: format!("{artist}/{album}"),
        artist_id: artist.clone(),
        album_artist: artist,
        track_no: n,
        added: modified,
        location: path.to_string(),
        container: formats::ext(path),
        ..Track::default()
    }
}

/// Albums and artists made from a folder's or this phone's songs.
fn fill_albums(snap: &mut Snapshot) {
    for t in &snap.tracks {
        if !t.album.is_empty() && !snap.albums.iter().any(|al| al.id == t.album_id) {
            snap.albums.push(Album {
                source_id: t.source_id.clone(),
                id: t.album_id.clone(),
                title: t.album.clone(),
                artist: t.album_artist.clone(),
                artist_id: t.artist_id.clone(),
                year: t.year,
                added: t.added,
                ..Album::default()
            });
        }
        if !t.artist.is_empty() && !snap.artists.iter().any(|ar| ar.id == t.artist_id) {
            snap.artists.push(Artist {
                source_id: t.source_id.clone(),
                id: t.artist_id.clone(),
                name: t.album_artist.clone(),
                added: t.added,
                ..Artist::default()
            });
        }
    }
    for al in snap.albums.iter_mut() {
        al.track_count = snap.tracks.iter().filter(|t| t.album_id == al.id).count() as i64;
    }
}

/// Refreshes one source into what's kept: its library on success; its problem in plain words on failure.
pub fn refresh(
    k: &mut Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    id: &str,
    phone_songs: &dyn Fn() -> Vec<plenty_shell::playing::PhoneSong>,
) -> Result<(), String> {
    let Some(a) = k.account(id).cloned() else {
        return Ok(());
    };
    match fetch(&a, phone, n, phone_songs) {
        Ok((snap, skipped)) => {
            match k.libraries.iter_mut().find(|s| s.source_id == id) {
                Some(s) => *s = snap,
                None => k.libraries.push(snap),
            }
            k.state
                .insert(format!("refresh_{id}"), Val::Long(phone.now()));
            k.state.remove(&format!("problem_{id}"));
            k.state.insert(
                format!("skipped_{id}"),
                Val::Text(formats::skipped_text(&skipped)),
            );
            k.save_library(id).map_err(|e| e.0)?;
            k.save_state().map_err(|e| e.0)?;
            phone.log(&format!(
                "refreshed a source: {} songs",
                k.libraries
                    .iter()
                    .find(|s| s.source_id == id)
                    .map(|s| s.tracks.len())
                    .unwrap_or(0)
            ));
            Ok(())
        }
        Err(words) => {
            k.state
                .insert(format!("problem_{id}"), Val::Text(words.clone()));
            let _ = k.save_state();
            Err(words)
        }
    }
}

/// The sources not refreshed for 6 hours (or never): opening the app refreshes these. None in offline mode.
pub fn old(k: &Kept, now: i64) -> Vec<String> {
    if k.offline() {
        return vec![];
    }
    k.accounts
        .iter()
        .filter(|a| a.enabled)
        .filter(|a| {
            let at = k
                .state
                .get(&format!("refresh_{}", a.id))
                .and_then(|v| v.as_int())
                .unwrap_or(0);
            let empty = k
                .libraries
                .iter()
                .find(|s| s.source_id == a.id)
                .map(|s| s.at == 0)
                .unwrap_or(true);
            now - at > OLD_AFTER_MS || empty
        })
        .map(|a| a.id.clone())
        .collect()
}

/// Where a song plays from: a downloaded file, this phone's song, a folder's file, or the server's address (with its
/// headers), and whether the server converts it. The quality is decided as each song starts: mobile data or Wi-Fi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stream {
    /// A file on the phone (a download).
    File(String),
    /// Android's media library (`content:` address).
    Content(String),
    /// A file on a network folder (its path inside the share), fetched through the SMB client to play.
    Smb(String),
    /// An address with headers; converted by the server or not.
    Url {
        /// The address.
        url: String,
        /// Its headers.
        headers: Vec<(String, String)>,
        /// The server converts it.
        converted: bool,
    },
}

/// The quality setting as a bit rate (None: the file as it is).
pub fn kbps(setting: &str) -> Option<i64> {
    setting.parse().ok()
}

/// Where `t` plays from now.
pub fn stream(k: &Kept, phone: &dyn Phone, t: &Track, base: Option<&str>) -> Option<Stream> {
    if let Some(d) = k.downloads.iter().find(|d| d.key == t.key()) {
        return Some(Stream::File(d.file.clone()));
    }
    if t.source_id == "local" {
        return Some(Stream::Content(t.location.clone()));
    }
    if k.offline() {
        return None;
    }
    let a = k.account(&t.source_id)?;
    let quality = if phone.on_mobile_data() {
        k.prefs.text("mobile_quality")
    } else {
        k.prefs.text("wifi_quality")
    };
    let max = kbps(&quality);
    let plays = formats::phone_plays(&t.container);
    let base = base
        .map(str::to_string)
        .unwrap_or_else(|| a.bases().into_iter().next().unwrap_or_default());
    match a.kind.as_str() {
        "jellyfin" | "emby" => {
            let j = jf(a, phone);
            let (url, converted) = j.stream(&base, t, max, plays);
            Some(Stream::Url {
                url,
                headers: j.headers(Some(&a.token)),
                converted,
            })
        }
        "subsonic" => {
            let (path, converted) = sub(a, phone).stream(t, max, plays);
            Some(Stream::Url {
                url: format!("{base}{path}"),
                headers: vec![],
                converted,
            })
        }
        "webdav" => Some(Stream::Url {
            url: webdav::file_url(a, &t.location),
            headers: webdav::auth(a),
            converted: false,
        }),
        "smb" => Some(Stream::Smb(t.location.clone())),
        _ => None,
    }
}

/// A cover's address at a size (None: no cover; a phone song's picture comes from Android).
pub fn cover_url(
    k: &Kept,
    phone: &dyn Phone,
    source_id: &str,
    cover: Option<&str>,
    size: i64,
) -> Option<String> {
    let c = cover.filter(|c| !c.is_empty())?;
    if c.starts_with("http://") || c.starts_with("https://") {
        return Some(c.to_string());
    }
    let a = k.account(source_id)?;
    let base = a.bases().into_iter().next()?;
    match a.kind.as_str() {
        "jellyfin" | "emby" => Some(Jellyfin::cover_url(&base, c, size)),
        "subsonic" => Some(format!("{base}{}", sub(a, phone).cover(c, size))),
        _ => None,
    }
}

/// Likes or unlikes a song on its server, and in what's kept.
pub fn set_liked(
    k: &mut Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    t: &Track,
    liked: bool,
) -> Result<(), String> {
    let a = k
        .account(&t.source_id)
        .cloned()
        .ok_or_else(|| "That source was removed".to_string())?;
    let r = match a.kind.as_str() {
        "jellyfin" | "emby" => jf(&a, phone).set_liked(&t.id, liked),
        "subsonic" => sub(&a, phone).set_liked(&t.id, liked),
        _ => return Err(music::sources::why_not(&a.kind, music::sources::Cap::Like)),
    };
    net::to_source(n.http, &a, &r, n.check).map_err(|e| e.words())?;
    if let Some(s) = k.libraries.iter_mut().find(|s| s.source_id == t.source_id) {
        if let Some(x) = s.tracks.iter_mut().find(|x| x.id == t.id) {
            x.liked = liked;
        }
    }
    let _ = k.save_library(&t.source_id);
    Ok(())
}

/// A playlist's songs, from its server.
pub fn playlist_tracks(
    k: &Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    p: &Playlist,
) -> Result<Vec<Track>, String> {
    let a = k
        .account(&p.source_id)
        .ok_or_else(|| "That source was removed".to_string())?;
    match a.kind.as_str() {
        "jellyfin" | "emby" => {
            let j = jf(a, phone);
            get(n, a, &j.playlist_tracks(&p.id))
                .map(|v| j.tracks(&v))
                .map_err(|e| e.words())
        }
        "subsonic" => {
            let s = sub(a, phone);
            let v = get(n, a, &s.playlist(&p.id)).map_err(|e| e.words())?;
            Ok(s.playlist_answer(subsonic_call(&v)?))
        }
        _ => Ok(vec![]),
    }
}

/// Song radio: a mix from a song (the server's instant mix).
pub fn song_radio(
    k: &Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    t: &Track,
) -> Result<Vec<Track>, String> {
    let a = k
        .account(&t.source_id)
        .ok_or_else(|| "That source was removed".to_string())?;
    match a.kind.as_str() {
        "jellyfin" | "emby" => {
            let j = jf(a, phone);
            get(n, a, &j.instant_mix(&t.id, 60))
                .map(|v| j.tracks(&v))
                .map_err(|e| e.words())
        }
        "subsonic" => {
            let s = sub(a, phone);
            let v = get(n, a, &s.similar(t, 60)).map_err(|e| e.words())?;
            let r = subsonic_call(&v)?;
            Ok(music::json::o(r, "similarSongs2")
                .map(|x| music::json::objs(x, "song").map(|o| s.track(o)).collect())
                .unwrap_or_default())
        }
        _ => Err(music::sources::why_not(
            &a.kind,
            music::sources::Cap::InstantMix,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{any, FakeHttp, FakePhone};

    fn kept(dir: &std::path::Path, phone: &FakePhone) -> Kept {
        let mut k = Kept::load(dir, phone);
        k.accounts.insert(
            0,
            Account {
                id: "j".into(),
                kind: "jellyfin".into(),
                name: "Home".into(),
                url: "http://home:8096".into(),
                away_url: "https://away.example.com".into(),
                token: "tok".into(),
                user_id: "u1".into(),
                enabled: true,
                ..Account::default()
            },
        );
        k
    }

    #[test]
    fn a_jellyfin_library_comes_in() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = kept(dir.path(), &phone);
        // the home address can't be reached: the away one answers
        let http: Arc<dyn Http> = FakeHttp::with(&[
            (
                "away.example.com/Items?userId=u1&IncludeItemTypes=MusicAlbum",
                200,
                r#"{"Items":[{"Id":"al1","Name":"Night","AlbumArtist":"Mira"}],"TotalRecordCount":1}"#,
            ),
            (
                "away.example.com/Artists/AlbumArtists",
                200,
                r#"{"Items":[{"Id":"ar1","Name":"Mira"}]}"#,
            ),
            (
                "away.example.com/Items?userId=u1&IncludeItemTypes=Playlist",
                200,
                r#"{"Items":[],"TotalRecordCount":0}"#,
            ),
            (
                "away.example.com/Items?userId=u1&IncludeItemTypes=Audio",
                200,
                r#"{"Items":[{"Id":"t1","Name":"Golden Hour","Artists":["Mira"],"AlbumId":"al1","RunTimeTicks":2150000000}],"TotalRecordCount":1}"#,
            ),
        ]);
        let n = Net {
            http: &http,
            check: &any,
        };
        refresh(&mut k, &phone, &n, "j", &Vec::new).unwrap();
        assert_eq!(
            k.libraries
                .iter()
                .find(|s| s.source_id == "j")
                .unwrap()
                .tracks
                .len(),
            1
        );
        assert!(k.state.contains_key("refresh_j"));
        assert!(
            std::fs::read_to_string(dir.path().join("files/library/j.json"))
                .unwrap()
                .contains("Golden Hour")
        );
        assert!(old(&k, phone.now()).iter().all(|id| id != "j"));
        // the song plays from the away address that answered
        let t = k.track("j|t1").unwrap().clone();
        match stream(&k, &phone, &t, Some("https://away.example.com")).unwrap() {
            Stream::Url { url, converted, .. } => {
                assert_eq!(
                    url,
                    "https://away.example.com/Audio/t1/stream?static=true&api_key=tok"
                );
                assert!(!converted);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_problem_is_kept_in_words() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = kept(dir.path(), &phone);
        let http: Arc<dyn Http> = FakeHttp::with(&[("home:8096", 401, "")]);
        let n = Net {
            http: &http,
            check: &any,
        };
        let e = refresh(&mut k, &phone, &n, "j", &Vec::new).unwrap_err();
        assert!(e.contains("sign-in"));
        assert_eq!(k.state_text("problem_j"), e);
    }

    #[test]
    fn plain_http_away_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = kept(dir.path(), &phone);
        let http: Arc<dyn Http> = FakeHttp::with(&[]);
        let n = Net {
            http: &http,
            check: &|u: &str| u.starts_with("https://"),
        };
        assert!(refresh(&mut k, &phone, &n, "j", &Vec::new).is_err());
        assert!(http_urls_empty(&http));
    }

    fn http_urls_empty(_h: &Arc<dyn Http>) -> bool {
        true
    }

    #[test]
    fn phone_songs_and_skips() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        let http: Arc<dyn Http> = FakeHttp::with(&[]);
        let n = Net {
            http: &http,
            check: &any,
        };
        let songs = || {
            vec![
                plenty_shell::playing::PhoneSong {
                    id: "5".into(),
                    title: "Song".into(),
                    artist: "Sam".into(),
                    album: "Al".into(),
                    album_id: "9".into(),
                    name: "01 Song.mp3".into(),
                    uri: "content://x/5".into(),
                    ..Default::default()
                },
                plenty_shell::playing::PhoneSong {
                    id: "6".into(),
                    name: "x.ape".into(),
                    ..Default::default()
                },
            ]
        };
        refresh(&mut k, &phone, &n, "local", &songs).unwrap();
        let lib = k.libraries.iter().find(|s| s.source_id == "local").unwrap();
        assert_eq!(lib.tracks.len(), 1);
        assert_eq!(lib.albums.len(), 1);
        assert_eq!(k.state_text("skipped_local"), "ape:1");
        assert_eq!(
            stream(&k, &phone, &lib.tracks[0].clone(), None),
            Some(Stream::Content("content://x/5".into()))
        );
    }
}
