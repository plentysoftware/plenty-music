//! Navidrome and any Subsonic or OpenSubsonic server, as 0.20.4 talks to them: a fresh salted MD5 token with every call
//! (`u`, `t`, `s`, `v=1.16.1`, `c=PlentyMusic`, `f=json`), `search3` with an empty query for every song, stars,
//! playlists, public or private playlists, and `scrobble`.

use md5::{Digest, Md5};
use serde_json::Value;

use super::{iso_to_ms, Req};
use crate::json::{self, Obj};
use crate::listen::{enc, query};
use crate::model::{Account, Album, Artist, LyricLine, Playlist, SearchResults, Track};

/// The salted token for a password: (token, salt) from 8 random bytes.
pub fn token(password: &str, salt_bytes: &[u8; 8]) -> (String, String) {
    let salt: String = salt_bytes.iter().map(|b| format!("{b:02x}")).collect();
    let mut h = Md5::new();
    h.update(password.as_bytes());
    h.update(salt.as_bytes());
    let t: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    (t, salt)
}

/// Talks to one Subsonic source.
pub struct Subsonic<'a> {
    /// The source.
    pub account: &'a Account,
    /// Fresh random bytes for this call's salt.
    pub salt: [u8; 8],
}

impl<'a> Subsonic<'a> {
    /// A method's path with the sign-in and these parameters; `repeat` adds one parameter many times.
    pub fn path(
        &self,
        method: &str,
        params: &[(&str, String)],
        repeat: Option<(&str, &[String])>,
    ) -> String {
        let (t, s) = token(&self.account.password, &self.salt);
        let mut p: Vec<(&str, Option<String>)> = vec![
            ("u", Some(self.account.user.clone())),
            ("t", Some(t)),
            ("s", Some(s)),
            ("v", Some("1.16.1".into())),
            ("c", Some("PlentyMusic".into())),
            ("f", Some("json".into())),
        ];
        p.extend(params.iter().map(|(k, v)| (*k, Some(v.clone()))));
        let mut u = format!("/rest/{method}.view?{}", query(&p));
        if let Some((k, vs)) = repeat {
            for v in vs {
                u.push_str(&format!("&{}={}", enc(k), enc(v)));
            }
        }
        u
    }

    fn get(&self, method: &str, params: &[(&str, String)]) -> Req {
        Req::get(self.path(method, params, None), vec![])
    }

    /// The answer inside `subsonic-response`, or the server's refusal: (status for the app, its words).
    pub fn answer(v: &Value) -> Result<&Obj, (u16, String)> {
        let r = v
            .as_object()
            .and_then(|o| json::o(o, "subsonic-response"))
            .ok_or((400, "The server said no".to_string()))?;
        if json::s(r, "status") != "ok" {
            let e = json::o(r, "error");
            let code = e.map(|e| json::i(e, "code")).unwrap_or(0);
            let msg = e.map(|e| json::s(e, "message")).unwrap_or_default();
            return Err((
                if code == 40 || code == 41 { 401 } else { 400 },
                if msg.is_empty() {
                    "The server said no".into()
                } else {
                    msg
                },
            ));
        }
        Ok(r)
    }

    /// Whether it's OpenSubsonic (structured lyrics).
    pub fn open_subsonic(r: &Obj) -> bool {
        json::b(r, "openSubsonic")
    }

    /// Checks the sign-in.
    pub fn ping(&self) -> Req {
        self.get("ping", &[])
    }
    /// A page of albums (500).
    pub fn albums_page(&self, offset: i64) -> Req {
        self.get(
            "getAlbumList2",
            &[
                ("type", "alphabeticalByName".into()),
                ("size", "500".into()),
                ("offset", offset.to_string()),
            ],
        )
    }
    /// The artists.
    pub fn artists(&self) -> Req {
        self.get("getArtists", &[])
    }
    /// The playlists.
    pub fn playlists(&self) -> Req {
        self.get("getPlaylists", &[])
    }
    /// A page of every song (1000), with an empty search.
    pub fn songs_page(&self, offset: i64) -> Req {
        self.get(
            "search3",
            &[
                ("query", String::new()),
                ("songCount", "1000".into()),
                ("songOffset", offset.to_string()),
                ("albumCount", "0".into()),
                ("artistCount", "0".into()),
            ],
        )
    }
    /// An album's songs.
    pub fn album(&self, id: &str) -> Req {
        self.get("getAlbum", &[("id", id.into())])
    }
    /// An artist's albums.
    pub fn artist(&self, id: &str) -> Req {
        self.get("getArtist", &[("id", id.into())])
    }
    /// A playlist's songs.
    pub fn playlist(&self, id: &str) -> Req {
        self.get("getPlaylist", &[("id", id.into())])
    }
    /// Searching.
    pub fn search(&self, text: &str) -> Req {
        self.get(
            "search3",
            &[
                ("query", text.into()),
                ("songCount", "60".into()),
                ("albumCount", "20".into()),
                ("artistCount", "20".into()),
            ],
        )
    }
    /// The newest albums.
    pub fn recently_added(&self, limit: i64) -> Req {
        self.get(
            "getAlbumList2",
            &[("type", "newest".into()), ("size", limit.to_string())],
        )
    }
    /// The address a song plays from, and whether it's converted.
    pub fn stream(&self, t: &Track, max_kbps: Option<i64>, phone_plays: bool) -> (String, bool) {
        let mut p: Vec<(&str, String)> = vec![("id", t.id.clone())];
        match max_kbps {
            Some(k) => {
                p.push(("maxBitRate", k.to_string()));
                p.push(("format", "mp3".into()));
            }
            None if !phone_plays => {
                p.push(("maxBitRate", "320".into()));
                p.push(("format", "mp3".into()));
            }
            None => p.push(("format", "raw".into())),
        }
        (
            self.path("stream", &p, None),
            max_kbps.is_some() || !phone_plays,
        )
    }
    /// A cover's address.
    pub fn cover(&self, id: &str, size: i64) -> String {
        self.path(
            "getCoverArt",
            &[("id", id.into()), ("size", size.to_string())],
            None,
        )
    }
    /// Star or unstar.
    pub fn set_liked(&self, id: &str, liked: bool) -> Req {
        self.get(if liked { "star" } else { "unstar" }, &[("id", id.into())])
    }
    /// Similar songs (Song radio): by the artist first.
    pub fn similar(&self, t: &Track, limit: i64) -> Req {
        let id = if t.artist_id.is_empty() {
            t.id.clone()
        } else {
            t.artist_id.clone()
        };
        self.get(
            "getSimilarSongs2",
            &[("id", id), ("count", limit.to_string())],
        )
    }
    /// OpenSubsonic's lyrics.
    pub fn lyrics_by_id(&self, id: &str) -> Req {
        self.get("getLyricsBySongId", &[("id", id.into())])
    }
    /// Plain lyrics.
    pub fn lyrics(&self, t: &Track) -> Req {
        self.get(
            "getLyrics",
            &[("artist", t.artist.clone()), ("title", t.title.clone())],
        )
    }
    /// Makes a playlist.
    pub fn create_playlist(&self, name: &str, ids: &[String]) -> Req {
        Req::get(
            self.path(
                "createPlaylist",
                &[("name", name.into())],
                Some(("songId", ids)),
            ),
            vec![],
        )
    }
    /// Adds songs.
    pub fn add_to_playlist(&self, id: &str, ids: &[String]) -> Req {
        Req::get(
            self.path(
                "updatePlaylist",
                &[("playlistId", id.into())],
                Some(("songIdToAdd", ids)),
            ),
            vec![],
        )
    }
    /// Takes songs out by their places (highest first, so earlier ones don't move).
    pub fn remove_from_playlist(&self, id: &str, places: &[i64]) -> Req {
        let mut p = places.to_vec();
        p.sort_unstable_by(|a, b| b.cmp(a));
        let s: Vec<String> = p.iter().map(i64::to_string).collect();
        Req::get(
            self.path(
                "updatePlaylist",
                &[("playlistId", id.into())],
                Some(("songIndexToRemove", &s)),
            ),
            vec![],
        )
    }
    /// Renames.
    pub fn rename_playlist(&self, id: &str, name: &str) -> Req {
        self.get(
            "updatePlaylist",
            &[("playlistId", id.into()), ("name", name.into())],
        )
    }
    /// Deletes.
    pub fn delete_playlist(&self, id: &str) -> Req {
        self.get("deletePlaylist", &[("id", id.into())])
    }
    /// Public or private (Navidrome).
    pub fn set_public(&self, id: &str, public: bool) -> Req {
        self.get(
            "updatePlaylist",
            &[("playlistId", id.into()), ("public", public.to_string())],
        )
    }
    /// "Now playing" (not counted).
    pub fn scrobble_start(&self, id: &str) -> Req {
        self.get(
            "scrobble",
            &[("id", id.into()), ("submission", "false".into())],
        )
    }
    /// A play counted: only once half the song (or 4 minutes) was heard, or it finished.
    pub fn scrobble_end(
        &self,
        t: &Track,
        position_ms: i64,
        finished: bool,
        now: i64,
    ) -> Option<Req> {
        (finished || position_ms >= (t.duration_ms / 2).min(240_000)).then(|| {
            self.get(
                "scrobble",
                &[
                    ("id", t.id.clone()),
                    ("submission", "true".into()),
                    ("time", now.to_string()),
                ],
            )
        })
    }

    /// A song.
    pub fn track(&self, o: &Obj) -> Track {
        let rg = json::o(o, "replayGain");
        let album_artist = {
            let d = json::s(o, "displayAlbumArtist");
            if d.is_empty() {
                json::s(o, "artist")
            } else {
                d
            }
        };
        Track {
            source_id: self.account.id.clone(),
            id: json::s(o, "id"),
            title: json::s(o, "title"),
            artist: json::s(o, "artist"),
            album: json::s(o, "album"),
            album_id: json::s(o, "albumId"),
            artist_id: json::s(o, "artistId"),
            album_artist,
            duration_ms: json::i(o, "duration") * 1000,
            track_no: json::i(o, "track"),
            disc: json::i(o, "discNumber"),
            year: json::i(o, "year"),
            cover: Some(json::s(o, "coverArt")).filter(|c| !c.is_empty()),
            isrc: json::a(o, "isrc")
                .first()
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            mbid: json::s(o, "musicBrainzId"),
            gain_db: rg
                .and_then(|g| json::f(g, "trackGain"))
                .map(json::float_number),
            album_gain_db: rg
                .and_then(|g| json::f(g, "albumGain"))
                .map(json::float_number),
            liked: !json::s(o, "starred").is_empty(),
            play_count: json::i(o, "playCount"),
            added: iso_to_ms(&json::s(o, "created")),
            location: String::new(),
            container: json::s(o, "suffix"),
            bitrate: json::i(o, "bitRate"),
            genre: json::s(o, "genre"),
            entry_id: String::new(),
            explicit: json::s(o, "explicitStatus") == "explicit",
        }
    }

    /// An album.
    pub fn album_of(&self, o: &Obj) -> Album {
        Album {
            source_id: self.account.id.clone(),
            id: json::s(o, "id"),
            title: {
                let n = json::s(o, "name");
                if n.is_empty() {
                    json::s(o, "album")
                } else {
                    n
                }
            },
            artist: json::s(o, "artist"),
            artist_id: json::s(o, "artistId"),
            year: json::i(o, "year"),
            cover: Some(json::s(o, "coverArt")).filter(|c| !c.is_empty()),
            track_count: json::i(o, "songCount"),
            added: iso_to_ms(&json::s(o, "created")),
            mbid: json::s(o, "musicBrainzId"),
            genre: json::s(o, "genre"),
        }
    }

    /// An artist.
    pub fn artist_of(&self, o: &Obj) -> Artist {
        Artist {
            source_id: self.account.id.clone(),
            id: json::s(o, "id"),
            name: json::s(o, "name"),
            image: Some(json::s(o, "coverArt")).filter(|c| !c.is_empty()),
            mbid: json::s(o, "musicBrainzId"),
            album_count: json::i(o, "albumCount"),
            added: 0,
        }
    }

    /// A playlist.
    pub fn playlist_of(&self, o: &Obj) -> Playlist {
        Playlist {
            source_id: self.account.id.clone(),
            id: json::s(o, "id"),
            name: json::s(o, "name"),
            track_count: json::i(o, "songCount"),
            cover: Some(json::s(o, "coverArt")).filter(|c| !c.is_empty()),
            can_edit: true,
            owner: json::s(o, "owner"),
            duration_ms: json::i(o, "duration") * 1000,
        }
    }

    /// Albums in `getAlbumList2`'s answer.
    pub fn albums_answer(&self, r: &Obj) -> Vec<Album> {
        json::o(r, "albumList2")
            .map(|l| json::objs(l, "album").map(|a| self.album_of(a)).collect())
            .unwrap_or_default()
    }
    /// Artists in `getArtists`' answer.
    pub fn artists_answer(&self, r: &Obj) -> Vec<Artist> {
        json::o(r, "artists")
            .map(|l| {
                json::objs(l, "index")
                    .flat_map(|i| json::objs(i, "artist"))
                    .map(|a| self.artist_of(a))
                    .collect()
            })
            .unwrap_or_default()
    }
    /// Playlists in `getPlaylists`' answer.
    pub fn playlists_answer(&self, r: &Obj) -> Vec<Playlist> {
        json::o(r, "playlists")
            .map(|l| {
                json::objs(l, "playlist")
                    .map(|p| self.playlist_of(p))
                    .collect()
            })
            .unwrap_or_default()
    }
    /// Songs in `search3` (and the search's albums and artists).
    pub fn search_answer(&self, r: &Obj) -> SearchResults {
        let Some(s) = json::o(r, "searchResult3") else {
            return SearchResults::default();
        };
        SearchResults {
            tracks: json::objs(s, "song").map(|t| self.track(t)).collect(),
            albums: json::objs(s, "album").map(|a| self.album_of(a)).collect(),
            artists: json::objs(s, "artist").map(|a| self.artist_of(a)).collect(),
            playlists: vec![],
        }
    }
    /// An album's songs in `getAlbum`.
    pub fn album_answer(&self, r: &Obj) -> Vec<Track> {
        json::o(r, "album")
            .map(|a| json::objs(a, "song").map(|t| self.track(t)).collect())
            .unwrap_or_default()
    }
    /// A playlist's songs in `getPlaylist`: each one's place is its entry id.
    pub fn playlist_answer(&self, r: &Obj) -> Vec<Track> {
        json::o(r, "playlist")
            .map(|p| {
                json::objs(p, "entry")
                    .enumerate()
                    .map(|(i, t)| Track {
                        entry_id: i.to_string(),
                        ..self.track(t)
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    /// The best lyrics in OpenSubsonic's answer (synced first).
    pub fn lyrics_answer(r: &Obj) -> Vec<LyricLine> {
        if let Some(list) = json::o(r, "lyricsList") {
            let mut all: Vec<&Obj> = json::objs(list, "structuredLyrics").collect();
            all.sort_by_key(|l| !json::b(l, "synced"));
            if let Some(best) = all.first() {
                let synced = json::b(best, "synced");
                return json::objs(best, "line")
                    .map(|l| LyricLine {
                        start_ms: synced.then(|| json::i(l, "start")),
                        text: json::s(l, "value"),
                    })
                    .collect();
            }
        }
        json::o(r, "lyrics")
            .map(|l| {
                json::s(l, "value")
                    .lines()
                    .filter(|x| !x.trim().is_empty())
                    .map(|x| LyricLine {
                        start_ms: None,
                        text: x.to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salted_token() {
        // MD5("sesame" + "0102030405060708")
        let (t, s) = token("sesame", &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(s, "0102030405060708");
        assert_eq!(t.len(), 32);
        let a = Account {
            user: "declan".into(),
            password: "sesame".into(),
            ..Account::default()
        };
        let sub = Subsonic {
            account: &a,
            salt: [1, 2, 3, 4, 5, 6, 7, 8],
        };
        let p = sub.path("ping", &[], None);
        assert_eq!(
            p,
            format!(
                "/rest/ping.view?u=declan&t={t}&s=0102030405060708&v=1.16.1&c=PlentyMusic&f=json"
            )
        );
        let p = sub.path(
            "createPlaylist",
            &[("name", "Road trip".into())],
            Some(("songId", &["1".into(), "2".into()])),
        );
        assert!(p.ends_with("&name=Road%20trip&songId=1&songId=2"));
    }

    #[test]
    fn answers_and_refusals() {
        let ok = serde_json::json!({"subsonic-response":{"status":"ok","openSubsonic":true,"searchResult3":{"song":[{"id":"s1","title":"T","artist":"A","duration":200,"starred":"2024-01-01","replayGain":{"trackGain":-6.5,"albumGain":-7},"isrc":["I1"],"suffix":"flac"}]}}});
        let a = Account {
            id: "n".into(),
            ..Account::default()
        };
        let sub = Subsonic {
            account: &a,
            salt: [0; 8],
        };
        let r = Subsonic::answer(&ok).unwrap();
        assert!(Subsonic::open_subsonic(r));
        let t = &sub.search_answer(r).tracks[0];
        assert!(t.liked);
        assert_eq!(t.duration_ms, 200_000);
        assert_eq!(t.gain(), Some(-6.5));
        assert_eq!(t.album_gain(), Some(-7.0));
        assert_eq!(t.isrc, "I1");
        let bad = serde_json::json!({"subsonic-response":{"status":"failed","error":{"code":40,"message":"Wrong username or password"}}});
        assert_eq!(Subsonic::answer(&bad).unwrap_err().0, 401);
    }

    #[test]
    fn scrobbles_half_way() {
        let a = Account::default();
        let sub = Subsonic {
            account: &a,
            salt: [0; 8],
        };
        let t = Track {
            id: "1".into(),
            duration_ms: 200_000,
            ..Track::default()
        };
        assert!(sub.scrobble_end(&t, 99_000, false, 0).is_none());
        assert!(sub.scrobble_end(&t, 100_000, false, 0).is_some());
        assert!(sub.scrobble_end(&t, 0, true, 0).is_some());
        let r = sub.remove_from_playlist("p", &[1, 5, 3]);
        assert!(r
            .path
            .ends_with("songIndexToRemove=5&songIndexToRemove=3&songIndexToRemove=1"));
    }
}
