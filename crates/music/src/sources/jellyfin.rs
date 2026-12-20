//! Jellyfin and Emby, as 0.20.4 talks to them: the `MediaBrowser` sign-in header, `/Users/AuthenticateByName`, Quick
//! Connect, `/Items` paged by 2000 (Emby keeps the user in the path), favourites, playlists, instant mix, lyrics,
//! sharing a playlist, and plays reported to `/Sessions/Playing`.

use serde_json::{json, Value};

use super::{iso_to_ms, Req};
use crate::json::{self, Obj};
use crate::listen::{enc, query};
use crate::model::{Account, Album, Artist, LyricLine, Playlist, SearchResults, Track};

/// The fields every song asks for.
pub const TRACK_FIELDS: &str = "Genres,DateCreated,ProviderIds,MediaSources,ParentId,AlbumArtist";
/// A page of items.
pub const PAGE: i64 = 2000;

/// Talks to one Jellyfin or Emby source.
pub struct Jellyfin<'a> {
    /// The source.
    pub account: &'a Account,
    /// `plenty-music-<Android id>`.
    pub device_id: String,
    /// The phone's model.
    pub device: String,
    /// The app's version.
    pub version: String,
}

fn q(params: &[(&str, &str)]) -> String {
    query(
        &params
            .iter()
            .map(|(k, v)| (*k, Some(v.to_string())))
            .collect::<Vec<_>>(),
    )
}

impl<'a> Jellyfin<'a> {
    fn emby(&self) -> bool {
        self.account.kind == "emby"
    }

    /// The sign-in header's value.
    pub fn auth_value(&self, token: Option<&str>) -> String {
        let mut s = format!(
            "MediaBrowser Client=\"Plenty Music\", Device=\"{}\", DeviceId=\"{}\", Version=\"{}\"",
            self.device.replace('"', ""),
            self.device_id,
            self.version
        );
        if let Some(t) = token.filter(|t| !t.is_empty()) {
            s.push_str(&format!(", Token=\"{t}\""));
        }
        s
    }

    /// The headers every request and every song carries.
    pub fn headers(&self, token: Option<&str>) -> Vec<(String, String)> {
        let mut h = vec![(
            if self.emby() {
                "X-Emby-Authorization"
            } else {
                "Authorization"
            }
            .to_string(),
            self.auth_value(token),
        )];
        if let Some(t) = token.filter(|t| !t.is_empty()) {
            h.push((
                if self.emby() {
                    "X-Emby-Token"
                } else {
                    "X-MediaBrowser-Token"
                }
                .to_string(),
                t.to_string(),
            ));
        }
        h
    }

    fn h(&self) -> Vec<(String, String)> {
        self.headers(Some(&self.account.token))
    }

    fn items_path(&self) -> String {
        if self.emby() {
            format!("/Users/{}/Items", self.account.user_id)
        } else {
            "/Items".into()
        }
    }

    fn user_param(&self) -> Vec<(&'static str, String)> {
        if self.emby() {
            vec![]
        } else {
            vec![("userId", self.account.user_id.clone())]
        }
    }

    fn items(&self, extra: &[(&str, &str)]) -> Req {
        let mut p: Vec<(&str, Option<String>)> = self
            .user_param()
            .into_iter()
            .map(|(k, v)| (k, Some(v)))
            .collect();
        p.extend(extra.iter().map(|(k, v)| (*k, Some(v.to_string()))));
        Req::get(format!("{}?{}", self.items_path(), query(&p)), self.h())
    }

    /// The server's public facts (name), asked before signing in.
    pub fn public_info() -> Req {
        Req::get("/System/Info/Public".into(), vec![])
    }

    /// Signs in with a user name and password.
    pub fn sign_in(&self, user: &str, password: &str) -> Req {
        Req::json(
            "POST",
            "/Users/AuthenticateByName".into(),
            self.headers(None),
            &json!({"Username": user, "Pw": password}),
        )
    }

    /// The token and user id from the sign-in's answer.
    pub fn signed_in(v: &Value) -> Option<(String, String, String)> {
        let o = v.as_object()?;
        let token = json::s(o, "AccessToken");
        let user = json::o(o, "User")?;
        (!token.is_empty()).then(|| (token, json::s(user, "Id"), json::s(user, "Name")))
    }

    /// Quick Connect: start (the answer has `Secret` and `Code`).
    pub fn quick_connect_start(&self) -> Req {
        Req {
            method: "POST".into(),
            path: "/QuickConnect/Initiate".into(),
            headers: self.headers(None),
            body: None,
            content_type: String::new(),
        }
    }

    /// Quick Connect's start answer: (secret, code).
    pub fn quick_connect_started(v: &Value) -> Option<(String, String)> {
        let o = v.as_object()?;
        let (secret, code) = (json::s(o, "Secret"), json::s(o, "Code"));
        (!secret.is_empty() && !code.is_empty()).then_some((secret, code))
    }

    /// Quick Connect: has it been approved yet (`Authenticated`)?
    pub fn quick_connect_state(&self, secret: &str) -> Req {
        Req::get(
            format!("/QuickConnect/Connect?secret={}", enc(secret)),
            self.headers(None),
        )
    }

    /// Quick Connect: sign in once approved.
    pub fn quick_connect_finish(&self, secret: &str) -> Req {
        Req::json(
            "POST",
            "/Users/AuthenticateWithQuickConnect".into(),
            self.headers(None),
            &json!({"Secret": secret}),
        )
    }

    /// Checks the sign-in still works.
    pub fn check(&self) -> Req {
        Req::get(
            if self.emby() {
                format!("/Users/{}", self.account.user_id)
            } else {
                "/Users/Me".into()
            },
            self.h(),
        )
    }

    /// One page of albums.
    pub fn albums_page(&self, start: i64) -> Req {
        let s = start.to_string();
        let l = PAGE.to_string();
        self.items(&[
            ("IncludeItemTypes", "MusicAlbum"),
            ("SortBy", "SortName"),
            ("Fields", "DateCreated,ProviderIds,ChildCount,Genres"),
            ("StartIndex", &s),
            ("Limit", &l),
            ("Recursive", "true"),
        ])
    }

    /// The artists.
    pub fn artists(&self) -> Req {
        let mut p: Vec<(&str, Option<String>)> = self
            .user_param()
            .into_iter()
            .map(|(k, v)| (k, Some(v)))
            .collect();
        p.push(("Fields", Some("ProviderIds,DateCreated".into())));
        p.push(("UserId", Some(self.account.user_id.clone())));
        p.push(("Recursive", Some("true".into())));
        Req::get(format!("/Artists/AlbumArtists?{}", query(&p)), self.h())
    }

    /// One page of playlists.
    pub fn playlists_page(&self, start: i64) -> Req {
        let s = start.to_string();
        let l = PAGE.to_string();
        self.items(&[
            ("IncludeItemTypes", "Playlist"),
            ("Fields", "ChildCount,CumulativeRunTimeTicks,MediaType"),
            ("StartIndex", &s),
            ("Limit", &l),
            ("Recursive", "true"),
        ])
    }

    /// One page of songs.
    pub fn tracks_page(&self, start: i64) -> Req {
        let s = start.to_string();
        let l = PAGE.to_string();
        self.items(&[
            ("IncludeItemTypes", "Audio"),
            ("SortBy", "AlbumArtist,Album,ParentIndexNumber,IndexNumber"),
            ("Fields", TRACK_FIELDS),
            ("EnableUserData", "true"),
            ("StartIndex", &s),
            ("Limit", &l),
            ("Recursive", "true"),
        ])
    }

    /// A page's items, and where the next page starts (None at the end).
    pub fn page(v: &Value, start: i64) -> (Vec<Obj>, Option<i64>) {
        let Some(o) = v.as_object() else {
            return (vec![], None);
        };
        let items: Vec<Obj> = json::objs(o, "Items").cloned().collect();
        let next = start + items.len() as i64;
        let total = json::i(o, "TotalRecordCount");
        let more = !items.is_empty() && next < total;
        (items, more.then_some(next))
    }

    /// An album's songs.
    pub fn album_tracks(&self, album_id: &str) -> Req {
        self.items(&[
            ("ParentId", album_id),
            ("IncludeItemTypes", "Audio"),
            ("Recursive", "true"),
            ("SortBy", "ParentIndexNumber,IndexNumber,SortName"),
            ("Fields", TRACK_FIELDS),
        ])
    }

    /// A playlist's songs.
    pub fn playlist_tracks(&self, playlist_id: &str) -> Req {
        let key = if self.emby() { "UserId" } else { "userId" };
        Req::get(
            format!(
                "/Playlists/{playlist_id}/Items?{}",
                q(&[(key, &self.account.user_id), ("Fields", TRACK_FIELDS)])
            ),
            self.h(),
        )
    }

    /// Searching the server.
    pub fn search(&self, text: &str) -> Req {
        self.items(&[
            ("SearchTerm", text),
            ("IncludeItemTypes", "Audio,MusicAlbum,MusicArtist,Playlist"),
            ("Recursive", "true"),
            ("Limit", "80"),
            ("Fields", TRACK_FIELDS),
        ])
    }

    /// The newest albums.
    pub fn recently_added(&self, limit: i64) -> Req {
        let l = limit.to_string();
        self.items(&[
            ("IncludeItemTypes", "MusicAlbum"),
            ("Recursive", "true"),
            ("SortBy", "DateCreated"),
            ("SortOrder", "Descending"),
            ("Limit", &l),
            ("Fields", "DateCreated,ProviderIds,ChildCount"),
        ])
    }

    /// The address a song plays from: the file as it is, or converted (to MP3 at a lower quality, or to FLAC when the
    /// phone can't play the file), and whether it's converted.
    pub fn stream(
        &self,
        base: &str,
        t: &Track,
        max_kbps: Option<i64>,
        phone_plays: bool,
    ) -> (String, bool) {
        let token = &self.account.token;
        if max_kbps.is_none() && phone_plays {
            return (
                format!(
                    "{base}/Audio/{}/stream?static=true&api_key={}",
                    t.id,
                    enc(token)
                ),
                false,
            );
        }
        let lossless = max_kbps.is_none();
        let rate = (max_kbps.unwrap_or(100_000) * 1000).to_string();
        let p = q(&[
            ("UserId", &self.account.user_id),
            ("DeviceId", &self.device_id),
            ("MaxStreamingBitrate", &rate),
            (
                "Container",
                "opus,mp3,aac,m4a,m4b,flac,webma,webm,wav,ogg,oga,mka,ac3,eac3",
            ),
            (
                "TranscodingContainer",
                if lossless { "flac" } else { "mp3" },
            ),
            ("TranscodingProtocol", "http"),
            ("AudioCodec", if lossless { "flac" } else { "mp3" }),
            ("api_key", token),
        ]);
        (format!("{base}/Audio/{}/universal?{p}", t.id), true)
    }

    /// A cover's address at a size.
    pub fn cover_url(base: &str, cover: &str, size: i64) -> String {
        format!("{base}/Items/{cover}/Images/Primary?fillHeight={size}&fillWidth={size}&quality=90")
    }

    /// Like or unlike a song.
    pub fn set_liked(&self, id: &str, liked: bool) -> Req {
        let path = if self.emby() {
            format!("/Users/{}/FavoriteItems/{id}", self.account.user_id)
        } else {
            format!("/UserFavoriteItems/{id}")
        };
        Req {
            method: if liked { "POST" } else { "DELETE" }.into(),
            path,
            headers: self.h(),
            body: None,
            content_type: String::new(),
        }
    }

    /// A mix from a song (Song radio).
    pub fn instant_mix(&self, id: &str, limit: i64) -> Req {
        let l = limit.to_string();
        Req::get(
            format!(
                "/Items/{id}/InstantMix?{}",
                q(&[
                    ("UserId", &self.account.user_id),
                    ("Limit", &l),
                    ("Fields", TRACK_FIELDS)
                ])
            ),
            self.h(),
        )
    }

    /// A song's lyrics.
    pub fn lyrics(&self, id: &str) -> Req {
        Req::get(format!("/Audio/{id}/Lyrics"), self.h())
    }

    /// The lyrics' answer (`Start` in ticks).
    pub fn lyrics_answer(v: &Value) -> Vec<LyricLine> {
        v.as_object()
            .map(|o| {
                json::objs(o, "Lyrics")
                    .map(|l| LyricLine {
                        start_ms: l.get("Start").and_then(Value::as_i64).map(|t| t / 10_000),
                        text: json::s(l, "Text"),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Makes a playlist with these songs.
    pub fn create_playlist(&self, name: &str, ids: &[String]) -> Req {
        let joined = ids.join(",");
        if self.emby() {
            Req {
                method: "POST".into(),
                path: format!(
                    "/Playlists?{}",
                    q(&[
                        ("Name", name),
                        ("Ids", &joined),
                        ("UserId", &self.account.user_id),
                        ("MediaType", "Audio")
                    ])
                ),
                headers: self.h(),
                body: None,
                content_type: String::new(),
            }
        } else {
            Req::json(
                "POST",
                "/Playlists".into(),
                self.h(),
                &json!({"Name": name, "Ids": ids, "UserId": self.account.user_id, "MediaType": "Audio"}),
            )
        }
    }

    /// Adds songs to a playlist (100 at a time: one request per hundred).
    pub fn add_to_playlist(&self, playlist_id: &str, ids: &[String]) -> Vec<Req> {
        let (ik, uk) = if self.emby() {
            ("Ids", "UserId")
        } else {
            ("ids", "userId")
        };
        ids.chunks(100)
            .map(|c| Req {
                method: "POST".into(),
                path: format!(
                    "/Playlists/{playlist_id}/Items?{}",
                    q(&[(ik, &c.join(",")), (uk, &self.account.user_id)])
                ),
                headers: self.h(),
                body: None,
                content_type: String::new(),
            })
            .collect()
    }

    /// Takes entries out of a playlist (their entry ids).
    pub fn remove_from_playlist(&self, playlist_id: &str, entry_ids: &[String]) -> Vec<Req> {
        let k = if self.emby() { "EntryIds" } else { "entryIds" };
        entry_ids
            .chunks(100)
            .map(|c| Req {
                method: "DELETE".into(),
                path: format!("/Playlists/{playlist_id}/Items?{}", q(&[(k, &c.join(","))])),
                headers: self.h(),
                body: None,
                content_type: String::new(),
            })
            .collect()
    }

    /// Renames a playlist.
    pub fn rename_playlist(&self, playlist_id: &str, name: &str) -> Req {
        Req::json(
            "POST",
            format!("/Playlists/{playlist_id}"),
            self.h(),
            &json!({"Name": name}),
        )
    }

    /// Deletes a playlist on the server.
    pub fn delete_playlist(&self, playlist_id: &str) -> Req {
        Req {
            method: "DELETE".into(),
            path: format!("/Items/{playlist_id}"),
            headers: self.h(),
            body: None,
            content_type: String::new(),
        }
    }

    /// The people on the server (Jellyfin: `/Users`, else the public list).
    pub fn users(&self, public: bool) -> Req {
        Req::get(
            if public {
                "/Users/Public".into()
            } else {
                "/Users".into()
            },
            self.h(),
        )
    }

    /// Who a playlist is shared with.
    pub fn shares(&self, playlist_id: &str) -> Req {
        Req::get(format!("/Playlists/{playlist_id}/Users"), self.h())
    }

    /// Shares a playlist with someone (or stops, with None).
    pub fn set_share(&self, playlist_id: &str, user_id: &str, can_edit: Option<bool>) -> Req {
        match can_edit {
            None => Req {
                method: "DELETE".into(),
                path: format!("/Playlists/{playlist_id}/Users/{user_id}"),
                headers: self.h(),
                body: None,
                content_type: String::new(),
            },
            Some(e) => Req::json(
                "POST",
                format!("/Playlists/{playlist_id}/Users/{user_id}"),
                self.h(),
                &json!({"CanEdit": e}),
            ),
        }
    }

    /// Reports a play: started, its progress, stopped.
    pub fn report(&self, what: &str, id: &str, position_ms: i64, paused: bool) -> Req {
        let path = match what {
            "start" => "/Sessions/Playing",
            "progress" => "/Sessions/Playing/Progress",
            _ => "/Sessions/Playing/Stopped",
        };
        Req::json(
            "POST",
            path.into(),
            self.h(),
            &json!({"ItemId": id, "PositionTicks": position_ms * 10_000, "IsPaused": paused, "PlayMethod": "DirectPlay", "CanSeek": true}),
        )
    }

    fn cover(o: &Obj) -> Option<String> {
        if json::o(o, "ImageTags")
            .map(|t| t.contains_key("Primary"))
            .unwrap_or(false)
        {
            Some(json::s(o, "Id"))
        } else if !json::s(o, "AlbumPrimaryImageTag").is_empty() {
            Some(json::s(o, "AlbumId"))
        } else if !json::s(o, "ParentPrimaryImageItemId").is_empty() {
            Some(json::s(o, "ParentPrimaryImageItemId"))
        } else {
            None
        }
    }

    fn first_id(o: &Obj, key: &str) -> String {
        json::objs(o, key)
            .next()
            .map(|x| json::s(x, "Id"))
            .unwrap_or_default()
    }

    fn first_text(o: &Obj, key: &str) -> String {
        json::a(o, key)
            .first()
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    }

    /// A song from an item.
    pub fn track(&self, o: &Obj) -> Track {
        let artists: Vec<String> = json::strings(o, "Artists");
        let provider = json::o(o, "ProviderIds");
        let pv = |k: &str| provider.map(|p| json::s(p, k)).unwrap_or_default();
        let media = json::objs(o, "MediaSources").next();
        let user = json::o(o, "UserData");
        let artist_id = {
            let a = Self::first_id(o, "AlbumArtists");
            if a.is_empty() {
                Self::first_id(o, "ArtistItems")
            } else {
                a
            }
        };
        let container = media
            .map(|m| json::s(m, "Container"))
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| json::s(o, "Container"));
        let mbid = {
            let t = pv("MusicBrainzTrack");
            if t.is_empty() {
                pv("MusicBrainzRecording")
            } else {
                t
            }
        };
        Track {
            source_id: self.account.id.clone(),
            id: json::s(o, "Id"),
            title: json::s(o, "Name"),
            artist: if artists.is_empty() {
                json::s(o, "AlbumArtist")
            } else {
                artists.join(", ")
            },
            album: json::s(o, "Album"),
            album_id: json::s(o, "AlbumId"),
            artist_id,
            album_artist: json::s(o, "AlbumArtist"),
            duration_ms: json::i(o, "RunTimeTicks") / 10_000,
            track_no: json::i(o, "IndexNumber"),
            disc: json::i(o, "ParentIndexNumber"),
            year: json::i(o, "ProductionYear"),
            cover: Self::cover(o),
            isrc: pv("ISRC"),
            mbid,
            gain_db: json::f(o, "NormalizationGain").map(json::float_number),
            album_gain_db: None,
            liked: user.map(|u| json::b(u, "IsFavorite")).unwrap_or(false),
            play_count: user.map(|u| json::i(u, "PlayCount")).unwrap_or(0),
            added: iso_to_ms(&json::s(o, "DateCreated")),
            location: String::new(),
            container,
            bitrate: media.map(|m| json::i(m, "Bitrate") / 1000).unwrap_or(0),
            genre: Self::first_text(o, "Genres"),
            entry_id: json::s(o, "PlaylistItemId"),
            explicit: false,
        }
    }

    /// An album from an item.
    pub fn album(&self, o: &Obj) -> Album {
        let p = json::o(o, "ProviderIds");
        let rg = p
            .map(|p| json::s(p, "MusicBrainzReleaseGroup"))
            .unwrap_or_default();
        Album {
            source_id: self.account.id.clone(),
            id: json::s(o, "Id"),
            title: json::s(o, "Name"),
            artist: {
                let a = json::s(o, "AlbumArtist");
                if a.is_empty() {
                    Self::first_text(o, "Artists")
                } else {
                    a
                }
            },
            artist_id: Self::first_id(o, "AlbumArtists"),
            year: json::i(o, "ProductionYear"),
            cover: Self::cover(o),
            track_count: json::i(o, "ChildCount"),
            added: iso_to_ms(&json::s(o, "DateCreated")),
            mbid: if rg.is_empty() {
                p.map(|p| json::s(p, "MusicBrainzAlbum"))
                    .unwrap_or_default()
            } else {
                rg
            },
            genre: Self::first_text(o, "Genres"),
        }
    }

    /// An artist from an item.
    pub fn artist(&self, o: &Obj) -> Artist {
        Artist {
            source_id: self.account.id.clone(),
            id: json::s(o, "Id"),
            name: json::s(o, "Name"),
            image: Self::cover(o),
            mbid: json::o(o, "ProviderIds")
                .map(|p| json::s(p, "MusicBrainzArtist"))
                .unwrap_or_default(),
            album_count: 0,
            added: iso_to_ms(&json::s(o, "DateCreated")),
        }
    }

    /// A playlist from an item (None when it isn't for music).
    pub fn playlist(&self, o: &Obj) -> Option<Playlist> {
        let mt = json::s(o, "MediaType");
        (mt.is_empty() || mt == "Audio").then(|| Playlist {
            source_id: self.account.id.clone(),
            id: json::s(o, "Id"),
            name: json::s(o, "Name"),
            track_count: json::i(o, "ChildCount"),
            cover: Self::cover(o),
            duration_ms: json::i(o, "CumulativeRunTimeTicks") / 10_000,
            ..Playlist::default()
        })
    }

    /// Songs from an answer's `Items`.
    pub fn tracks(&self, v: &Value) -> Vec<Track> {
        v.as_object()
            .map(|o| json::objs(o, "Items").map(|i| self.track(i)).collect())
            .unwrap_or_default()
    }

    /// A search's answer.
    pub fn search_answer(&self, v: &Value) -> SearchResults {
        let items: Vec<&Obj> = v
            .as_object()
            .map(|o| json::objs(o, "Items").collect())
            .unwrap_or_default();
        let of = |t: &'static str| {
            items
                .iter()
                .copied()
                .filter(move |i| json::s(i, "Type") == t)
        };
        SearchResults {
            tracks: of("Audio").map(|i| self.track(i)).collect(),
            albums: of("MusicAlbum").map(|i| self.album(i)).collect(),
            artists: of("MusicArtist").map(|i| self.artist(i)).collect(),
            playlists: of("Playlist").filter_map(|i| self.playlist(i)).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc(kind: &str) -> Account {
        Account {
            id: "j".into(),
            kind: kind.into(),
            token: "tok".into(),
            user_id: "u1".into(),
            url: "http://192.168.1.10:8096".into(),
            enabled: true,
            ..Account::default()
        }
    }

    fn jf(a: &Account) -> Jellyfin<'_> {
        Jellyfin {
            account: a,
            device_id: "plenty-music-abc".into(),
            device: "Pixel \"9a\"".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        }
    }

    #[test]
    fn headers_like_0204() {
        let a = acc("jellyfin");
        let h = jf(&a).headers(Some("tok"));
        assert_eq!(h[0].0, "Authorization");
        assert_eq!(
            h[0].1,
            format!(
                "MediaBrowser Client=\"Plenty Music\", Device=\"Pixel 9a\", DeviceId=\"plenty-music-abc\", Version=\"{}\", Token=\"tok\"",
                env!("CARGO_PKG_VERSION")
            )
        );
        assert_eq!(
            h[1],
            ("X-MediaBrowser-Token".to_string(), "tok".to_string())
        );
        let e = acc("emby");
        assert_eq!(jf(&e).headers(None)[0].0, "X-Emby-Authorization");
        assert_eq!(jf(&e).headers(None).len(), 1);
    }

    #[test]
    fn items_paths() {
        let a = acc("jellyfin");
        assert!(jf(&a)
            .tracks_page(0)
            .path
            .starts_with("/Items?userId=u1&IncludeItemTypes=Audio"));
        let e = acc("emby");
        assert!(jf(&e)
            .tracks_page(2000)
            .path
            .starts_with("/Users/u1/Items?IncludeItemTypes=Audio"));
        assert!(jf(&e)
            .tracks_page(2000)
            .path
            .contains("StartIndex=2000&Limit=2000"));
    }

    #[test]
    fn paging() {
        let v = serde_json::json!({"Items":[{"Id":"1"},{"Id":"2"}],"TotalRecordCount":3});
        assert_eq!(Jellyfin::page(&v, 0).1, Some(2));
        assert_eq!(Jellyfin::page(&v, 1).1, None);
    }

    #[test]
    fn a_recorded_song() {
        let a = acc("jellyfin");
        let v: Value = serde_json::from_str(r#"{"Id":"t1","Name":"Golden Hour","Artists":["Mira Vale","Sol"],"AlbumArtist":"Mira Vale","Album":"Night","AlbumId":"al1","AlbumArtists":[{"Id":"ar1"}],"RunTimeTicks":2150000000,"IndexNumber":1,"ParentIndexNumber":1,"ProductionYear":2021,"AlbumPrimaryImageTag":"x","ProviderIds":{"ISRC":"US1","MusicBrainzTrack":"mb"},"NormalizationGain":-7.5,"UserData":{"IsFavorite":true,"PlayCount":4},"DateCreated":"2024-01-02T03:04:05.1234567Z","MediaSources":[{"Container":"flac","Bitrate":905000}],"Genres":["Pop"]}"#).unwrap();
        let t = jf(&a).track(v.as_object().unwrap());
        assert_eq!(t.artist, "Mira Vale, Sol");
        assert_eq!(t.duration_ms, 215_000);
        assert_eq!(t.cover.as_deref(), Some("al1"));
        assert_eq!(t.gain(), Some(-7.5));
        assert!(t.liked);
        assert_eq!(t.bitrate, 905);
        assert_eq!(t.added, 1_704_164_645_123);
        assert_eq!(t.artist_id, "ar1");
    }

    #[test]
    fn streams() {
        let a = acc("jellyfin");
        let t = Track {
            id: "t1".into(),
            ..Track::default()
        };
        let (u, conv) = jf(&a).stream("http://h", &t, None, true);
        assert_eq!(u, "http://h/Audio/t1/stream?static=true&api_key=tok");
        assert!(!conv);
        let (u, conv) = jf(&a).stream("http://h", &t, None, false);
        assert!(
            conv && u.contains("TranscodingContainer=flac")
                && u.contains("MaxStreamingBitrate=100000000")
        );
        let (u, _) = jf(&a).stream("http://h", &t, Some(192), true);
        assert!(u.contains("AudioCodec=mp3") && u.contains("MaxStreamingBitrate=192000"));
    }

    #[test]
    fn quick_connect() {
        let v = serde_json::json!({"Secret": "s3cret", "Code": "123456", "Authenticated": false});
        assert_eq!(
            Jellyfin::quick_connect_started(&v),
            Some(("s3cret".to_string(), "123456".to_string()))
        );
        assert_eq!(
            Jellyfin::quick_connect_started(&serde_json::json!({"Code": "1"})),
            None
        );
        let a = acc("jellyfin");
        assert_eq!(jf(&a).quick_connect_start().path, "/QuickConnect/Initiate");
        assert!(jf(&a)
            .quick_connect_finish("s")
            .path
            .ends_with("AuthenticateWithQuickConnect"));
    }
}
