//! 0.20.4's shapes (`Model.kt`): a source (`Account`), a song (`Track`), an album, an artist, a playlist and one
//! source's whole library (`LibrarySnapshot`), read leniently and written in the Kotlin's field order, nulls left out,
//! so `accounts.json` and `library/<id>.json` stay byte for byte what 0.20.4 writes.

use serde_json::{Number, Value};

use crate::json::{self, Obj, Out};

/// The kinds of source there are (`Source.KINDS`).
pub const KINDS: [&str; 6] = ["jellyfin", "emby", "subsonic", "webdav", "smb", "local"];

/// One music source the person has added: a server, a network folder, or this phone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Account {
    /// Its id (a UUID; "local" for this phone).
    pub id: String,
    /// jellyfin, emby, subsonic, webdav, smb or local.
    pub kind: String,
    /// Its name.
    pub name: String,
    /// The home address.
    pub url: String,
    /// The user name.
    pub user: String,
    /// Jellyfin and Emby's access token (open here; locked on disk).
    pub token: String,
    /// The server's id for the user.
    pub user_id: String,
    /// Subsonic, WebDAV and SMB's password (open here; locked on disk).
    pub password: String,
    /// The away address, tried when the home one can't be reached.
    pub away_url: String,
    /// SMB share and folder, WebDAV folder.
    pub path: String,
    /// On or off.
    pub enabled: bool,
    /// The server's own name.
    pub server_name: String,
}

impl Account {
    /// This phone's songs, as 0.20.4's `ensureLocal` makes it.
    pub fn local() -> Account {
        Account {
            id: "local".into(),
            kind: "local".into(),
            name: "On this phone".into(),
            enabled: true,
            ..Account::default()
        }
    }

    /// From JSON (unknown fields left out; `enabled` true when missing, as the Kotlin's default).
    pub fn from_json(o: &Obj) -> Account {
        Account {
            id: json::s(o, "id"),
            kind: json::s(o, "kind"),
            name: json::s(o, "name"),
            url: json::s(o, "url"),
            user: json::s(o, "user"),
            token: json::s(o, "token"),
            user_id: json::s(o, "userId"),
            password: json::s(o, "password"),
            away_url: json::s(o, "awayUrl"),
            path: json::s(o, "path"),
            enabled: o
                .get("enabled")
                .map(|v| v != &Value::Bool(false))
                .unwrap_or(true),
            server_name: json::s(o, "serverName"),
        }
    }

    /// As 0.20.4 writes it.
    pub fn to_json(&self) -> Obj {
        Out::new()
            .s("id", &self.id)
            .s("kind", &self.kind)
            .s("name", &self.name)
            .s("url", &self.url)
            .s("user", &self.user)
            .s("token", &self.token)
            .s("userId", &self.user_id)
            .s("password", &self.password)
            .s("awayUrl", &self.away_url)
            .s("path", &self.path)
            .b("enabled", self.enabled)
            .s("serverName", &self.server_name)
            .done()
    }

    /// The kind's name, for people (`Source.kindName`).
    pub fn kind_name(kind: &str) -> &'static str {
        match kind {
            "jellyfin" => "Jellyfin",
            "emby" => "Emby",
            "subsonic" => "Navidrome / Subsonic",
            "webdav" => "WebDAV folder",
            "smb" => "Network folder (SMB)",
            _ => "On this phone",
        }
    }

    /// The addresses to try, home first, then away (each without its last `/`). Either one alone is enough: an empty
    /// one is left out (a source with only an away address tries just that one).
    pub fn bases(&self) -> Vec<String> {
        let home = self.url.trim().trim_end_matches('/').to_string();
        let away = self.away_url.trim().trim_end_matches('/').to_string();
        let mut v = Vec::new();
        if !home.is_empty() {
            v.push(home.clone());
        }
        if !away.is_empty() && away != home {
            v.push(away);
        }
        if v.is_empty() {
            v.push(String::new());
        }
        v
    }

    /// The address to show or to build a folder's address on: the home one, else the away one.
    pub fn address(&self) -> &str {
        if self.url.trim().is_empty() {
            self.away_url.trim()
        } else {
            self.url.trim()
        }
    }
}

/// `accounts.json`: the sources in the person's order.
pub fn accounts_from(text: &str) -> Vec<Account> {
    json::list(text).iter().map(Account::from_json).collect()
}

/// `accounts.json` as 0.20.4 writes it (the caller has locked the sign-ins first).
pub fn accounts_text(list: &[Account]) -> String {
    json::list_text(list.iter().map(Account::to_json))
}

/// Everything a song needs to be shown, played, downloaded and matched.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    /// Its source's id.
    pub source_id: String,
    /// Its id in the source.
    pub id: String,
    /// Title.
    pub title: String,
    /// Artist.
    pub artist: String,
    /// Album.
    pub album: String,
    /// The album's id in the source.
    pub album_id: String,
    /// The artist's id in the source.
    pub artist_id: String,
    /// The album's artist.
    pub album_artist: String,
    /// Length.
    pub duration_ms: i64,
    /// Track number.
    pub track_no: i64,
    /// Disc number.
    pub disc: i64,
    /// Year.
    pub year: i64,
    /// The cover's id or address.
    pub cover: Option<String>,
    /// ISRC.
    pub isrc: String,
    /// MusicBrainz recording id.
    pub mbid: String,
    /// The song's own levelling (dB), exactly as written.
    pub gain_db: Option<Number>,
    /// The album's levelling (dB).
    pub album_gain_db: Option<Number>,
    /// Liked on the server.
    pub liked: bool,
    /// The server's play count.
    pub play_count: i64,
    /// When it came into the library (ms).
    pub added: i64,
    /// Where the file is (this phone, a folder).
    pub location: String,
    /// The file's kind ("flac").
    pub container: String,
    /// Bit rate, kbps.
    pub bitrate: i64,
    /// First genre.
    pub genre: String,
    /// A playlist entry's own id (to take out one copy).
    pub entry_id: String,
    /// Marked explicit.
    pub explicit: bool,
}

impl Track {
    /// `sourceId|itemId`: how pins, downloads, plays and the queue name a song.
    pub fn key(&self) -> String {
        format!("{}|{}", self.source_id, self.id)
    }

    /// The song's levelling in dB, as a decimal.
    pub fn gain(&self) -> Option<f64> {
        self.gain_db.as_ref().and_then(Number::as_f64)
    }

    /// The album's levelling in dB.
    pub fn album_gain(&self) -> Option<f64> {
        self.album_gain_db.as_ref().and_then(Number::as_f64)
    }

    /// From JSON.
    pub fn from_json(o: &Obj) -> Track {
        Track {
            source_id: json::s(o, "sourceId"),
            id: json::s(o, "id"),
            title: json::s(o, "title"),
            artist: json::s(o, "artist"),
            album: json::s(o, "album"),
            album_id: json::s(o, "albumId"),
            artist_id: json::s(o, "artistId"),
            album_artist: json::s(o, "albumArtist"),
            duration_ms: json::i(o, "durationMs"),
            track_no: json::i(o, "trackNo"),
            disc: json::i(o, "disc"),
            year: json::i(o, "year"),
            cover: json::opt_s(o, "cover"),
            isrc: json::s(o, "isrc"),
            mbid: json::s(o, "mbid"),
            gain_db: json::opt_num(o, "gainDb"),
            album_gain_db: json::opt_num(o, "albumGainDb"),
            liked: json::b(o, "liked"),
            play_count: json::i(o, "playCount"),
            added: json::i(o, "added"),
            location: json::s(o, "location"),
            container: json::s(o, "container"),
            bitrate: json::i(o, "bitrate"),
            genre: json::s(o, "genre"),
            entry_id: json::s(o, "entryId"),
            explicit: json::b(o, "explicit"),
        }
    }

    /// As 0.20.4 writes it.
    pub fn to_json(&self) -> Obj {
        Out::new()
            .s("sourceId", &self.source_id)
            .s("id", &self.id)
            .s("title", &self.title)
            .s("artist", &self.artist)
            .s("album", &self.album)
            .s("albumId", &self.album_id)
            .s("artistId", &self.artist_id)
            .s("albumArtist", &self.album_artist)
            .i("durationMs", self.duration_ms)
            .i("trackNo", self.track_no)
            .i("disc", self.disc)
            .i("year", self.year)
            .opt_s("cover", &self.cover)
            .s("isrc", &self.isrc)
            .s("mbid", &self.mbid)
            .opt_num("gainDb", &self.gain_db)
            .opt_num("albumGainDb", &self.album_gain_db)
            .b("liked", self.liked)
            .i("playCount", self.play_count)
            .i("added", self.added)
            .s("location", &self.location)
            .s("container", &self.container)
            .i("bitrate", self.bitrate)
            .s("genre", &self.genre)
            .s("entryId", &self.entry_id)
            .b("explicit", self.explicit)
            .done()
    }
}

/// An album.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Album {
    /// Its source's id.
    pub source_id: String,
    /// Its id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Artist.
    pub artist: String,
    /// Artist id.
    pub artist_id: String,
    /// Year.
    pub year: i64,
    /// Cover.
    pub cover: Option<String>,
    /// Songs on it.
    pub track_count: i64,
    /// When added (ms).
    pub added: i64,
    /// MusicBrainz id.
    pub mbid: String,
    /// Genre.
    pub genre: String,
}

impl Album {
    /// `sourceId|id`.
    pub fn key(&self) -> String {
        format!("{}|{}", self.source_id, self.id)
    }
    /// From JSON.
    pub fn from_json(o: &Obj) -> Album {
        Album {
            source_id: json::s(o, "sourceId"),
            id: json::s(o, "id"),
            title: json::s(o, "title"),
            artist: json::s(o, "artist"),
            artist_id: json::s(o, "artistId"),
            year: json::i(o, "year"),
            cover: json::opt_s(o, "cover"),
            track_count: json::i(o, "trackCount"),
            added: json::i(o, "added"),
            mbid: json::s(o, "mbid"),
            genre: json::s(o, "genre"),
        }
    }
    /// As 0.20.4 writes it.
    pub fn to_json(&self) -> Obj {
        Out::new()
            .s("sourceId", &self.source_id)
            .s("id", &self.id)
            .s("title", &self.title)
            .s("artist", &self.artist)
            .s("artistId", &self.artist_id)
            .i("year", self.year)
            .opt_s("cover", &self.cover)
            .i("trackCount", self.track_count)
            .i("added", self.added)
            .s("mbid", &self.mbid)
            .s("genre", &self.genre)
            .done()
    }
}

/// An artist.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Artist {
    /// Its source's id.
    pub source_id: String,
    /// Its id.
    pub id: String,
    /// Name.
    pub name: String,
    /// Picture.
    pub image: Option<String>,
    /// MusicBrainz id.
    pub mbid: String,
    /// Albums.
    pub album_count: i64,
    /// When added.
    pub added: i64,
}

impl Artist {
    /// `sourceId|id`.
    pub fn key(&self) -> String {
        format!("{}|{}", self.source_id, self.id)
    }
    /// From JSON.
    pub fn from_json(o: &Obj) -> Artist {
        Artist {
            source_id: json::s(o, "sourceId"),
            id: json::s(o, "id"),
            name: json::s(o, "name"),
            image: json::opt_s(o, "image"),
            mbid: json::s(o, "mbid"),
            album_count: json::i(o, "albumCount"),
            added: json::i(o, "added"),
        }
    }
    /// As 0.20.4 writes it.
    pub fn to_json(&self) -> Obj {
        Out::new()
            .s("sourceId", &self.source_id)
            .s("id", &self.id)
            .s("name", &self.name)
            .opt_s("image", &self.image)
            .s("mbid", &self.mbid)
            .i("albumCount", self.album_count)
            .i("added", self.added)
            .done()
    }
}

/// A playlist (on its server).
#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    /// Its source's id.
    pub source_id: String,
    /// Its id.
    pub id: String,
    /// Name.
    pub name: String,
    /// Songs.
    pub track_count: i64,
    /// Cover.
    pub cover: Option<String>,
    /// Whether this person can change it.
    pub can_edit: bool,
    /// Its owner.
    pub owner: String,
    /// Its length.
    pub duration_ms: i64,
}

impl Default for Playlist {
    fn default() -> Playlist {
        Playlist {
            source_id: String::new(),
            id: String::new(),
            name: String::new(),
            track_count: 0,
            cover: None,
            can_edit: true,
            owner: String::new(),
            duration_ms: 0,
        }
    }
}

impl Playlist {
    /// `sourceId|id`.
    pub fn key(&self) -> String {
        format!("{}|{}", self.source_id, self.id)
    }
    /// From JSON.
    pub fn from_json(o: &Obj) -> Playlist {
        Playlist {
            source_id: json::s(o, "sourceId"),
            id: json::s(o, "id"),
            name: json::s(o, "name"),
            track_count: json::i(o, "trackCount"),
            cover: json::opt_s(o, "cover"),
            can_edit: o
                .get("canEdit")
                .map(|v| v != &Value::Bool(false))
                .unwrap_or(true),
            owner: json::s(o, "owner"),
            duration_ms: json::i(o, "durationMs"),
        }
    }
    /// As 0.20.4 writes it.
    pub fn to_json(&self) -> Obj {
        Out::new()
            .s("sourceId", &self.source_id)
            .s("id", &self.id)
            .s("name", &self.name)
            .i("trackCount", self.track_count)
            .opt_s("cover", &self.cover)
            .b("canEdit", self.can_edit)
            .s("owner", &self.owner)
            .i("durationMs", self.duration_ms)
            .done()
    }
}

/// One source's whole library, kept on the phone (`files/library/<id>.json`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    /// The source.
    pub source_id: String,
    /// When it was fetched (ms; 0: never).
    pub at: i64,
    /// Albums.
    pub albums: Vec<Album>,
    /// Artists.
    pub artists: Vec<Artist>,
    /// Playlists.
    pub playlists: Vec<Playlist>,
    /// Every song.
    pub tracks: Vec<Track>,
}

impl Snapshot {
    /// From the file's text (an empty library for `id` when it can't be read, as 0.20.4).
    pub fn from_text(id: &str, text: &str) -> Snapshot {
        let Some(v) = json::parse(text) else {
            return Snapshot {
                source_id: id.into(),
                ..Snapshot::default()
            };
        };
        let Some(o) = v.as_object() else {
            return Snapshot {
                source_id: id.into(),
                ..Snapshot::default()
            };
        };
        Snapshot {
            source_id: json::s(o, "sourceId"),
            at: json::i(o, "at"),
            albums: json::objs(o, "albums").map(Album::from_json).collect(),
            artists: json::objs(o, "artists").map(Artist::from_json).collect(),
            playlists: json::objs(o, "playlists")
                .map(Playlist::from_json)
                .collect(),
            tracks: json::objs(o, "tracks").map(Track::from_json).collect(),
        }
    }

    /// As 0.20.4 writes it.
    pub fn to_text(&self) -> String {
        let list = |v: Vec<Obj>| Value::Array(v.into_iter().map(Value::Object).collect());
        json::text(
            &Out::new()
                .s("sourceId", &self.source_id)
                .i("at", self.at)
                .v(
                    "albums",
                    list(self.albums.iter().map(Album::to_json).collect()),
                )
                .v(
                    "artists",
                    list(self.artists.iter().map(Artist::to_json).collect()),
                )
                .v(
                    "playlists",
                    list(self.playlists.iter().map(Playlist::to_json).collect()),
                )
                .v(
                    "tracks",
                    list(self.tracks.iter().map(Track::to_json).collect()),
                )
                .value(),
        )
    }
}

/// A lyric line: when it starts (None: not synced) and its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    /// Start, ms.
    pub start_ms: Option<i64>,
    /// Words.
    pub text: String,
}

/// What a search found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchResults {
    /// Songs.
    pub tracks: Vec<Track>,
    /// Albums.
    pub albums: Vec<Album>,
    /// Artists.
    pub artists: Vec<Artist>,
    /// Playlists.
    pub playlists: Vec<Playlist>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_round_trip_byte_for_byte() {
        let line = r#"{"sourceId":"a","id":"1","title":"Golden Hour","artist":"Mira Vale","album":"Night","albumId":"al","artistId":"ar","albumArtist":"Mira Vale","durationMs":215000,"trackNo":1,"disc":1,"year":2021,"cover":"al","isrc":"","mbid":"","gainDb":-7.13,"liked":true,"playCount":3,"added":1700000000000,"location":"","container":"flac","bitrate":900,"genre":"Pop","entryId":"","explicit":false}"#;
        let v = json::parse(line).unwrap();
        let t = Track::from_json(v.as_object().unwrap());
        assert_eq!(t.key(), "a|1");
        assert_eq!(t.gain(), Some(-7.13));
        assert_eq!(json::text(&Value::Object(t.to_json())), line);
    }

    #[test]
    fn account_defaults() {
        let a = accounts_from(r#"[{"id":"x","kind":"jellyfin","name":"Home"}]"#);
        assert!(a[0].enabled);
        assert_eq!(
            accounts_text(&a),
            r#"[{"id":"x","kind":"jellyfin","name":"Home","url":"","user":"","token":"","userId":"","password":"","awayUrl":"","path":"","enabled":true,"serverName":""}]"#
        );
    }

    #[test]
    fn either_address_alone_is_enough() {
        let away_only = Account {
            away_url: "https://music.example.com/".into(),
            ..Account::default()
        };
        assert_eq!(away_only.bases(), vec!["https://music.example.com"]);
        assert_eq!(away_only.address(), "https://music.example.com/");
        let both = Account {
            url: "http://192.168.1.20:8096".into(),
            away_url: "https://music.example.com".into(),
            ..Account::default()
        };
        assert_eq!(
            both.bases(),
            vec!["http://192.168.1.20:8096", "https://music.example.com"]
        );
        assert_eq!(both.address(), "http://192.168.1.20:8096");
    }

    #[test]
    fn bad_snapshot_is_empty() {
        let s = Snapshot::from_text("z", "not json");
        assert_eq!(s.source_id, "z");
        assert!(s.tracks.is_empty());
    }
}
