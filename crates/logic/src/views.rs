//! What each main screen shows, in words (handover §5): Home's sections in the person's order, Library's six lists,
//! Search before and after typing, Discover, an album, artist or playlist, and the listening story.

use music::library::{self, Merged};
use music::matching;
use music::model::{Album, Artist, Playlist, Track};
use music::plays;
use music::prefs;

use crate::keep::Kept;
use crate::phone::{self, Period, Phone};
use crate::{count, fill, w};

/// The most albums or artists a Library list shows.
pub const MAX_TILES: usize = 400;
/// The most songs a Library list shows (Play all plays every one).
pub const MAX_SONGS: usize = 300;

/// A tile: an album, artist, playlist, mix or pin.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tile {
    /// What a tap opens: `album:<key>`, `artist:<key>`, `playlist:<key>`, `liked`, `listen`, `mix:<id>`, `genre:<name>`.
    pub open: String,
    /// Title.
    pub title: String,
    /// The line under it.
    pub line: String,
    /// The cover's source and id (for its address).
    pub cover: Option<(String, String)>,
    /// Round (an artist).
    pub round: bool,
    /// A colour from the tile palette (mixes, radio), or -1.
    pub colour: i32,
}

/// A song row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    /// Its key.
    pub key: String,
    /// Title.
    pub title: String,
    /// "artist · album".
    pub line: String,
    /// Its number on an album ("" elsewhere).
    pub number: String,
    /// The cover.
    pub cover: Option<(String, String)>,
    /// Downloaded.
    pub downloaded: bool,
    /// Playing now.
    pub current: bool,
}

/// One of Home's sections.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Section {
    /// Its id (pinned, jump, mixes, added, played, carry).
    pub id: String,
    /// Its title.
    pub title: String,
    /// Tiles.
    pub tiles: Vec<Tile>,
    /// Song rows (Recently played).
    pub rows: Vec<Row>,
}

fn cover(source: &str, c: &Option<String>) -> Option<(String, String)> {
    c.as_ref()
        .filter(|c| !c.is_empty())
        .map(|c| (source.to_string(), c.clone()))
}

/// A tile for an album.
pub fn album_tile(a: &Album) -> Tile {
    Tile {
        open: format!("album:{}", a.key()),
        title: a.title.clone(),
        line: a.artist.clone(),
        cover: cover(&a.source_id, &a.cover),
        round: false,
        colour: -1,
    }
}

/// A tile for an artist.
pub fn artist_tile(a: &Artist) -> Tile {
    Tile {
        open: format!("artist:{}", a.key()),
        title: a.name.clone(),
        line: String::new(),
        cover: cover(&a.source_id, &a.image),
        round: true,
        colour: -1,
    }
}

/// A tile for a playlist.
pub fn playlist_tile(p: &Playlist, badge: bool, k: &Kept) -> Tile {
    let mut line = count("mu_songs_n", p.track_count);
    if badge {
        if let Some(a) = k.account(&p.source_id) {
            line = format!(
                "{line} · {}",
                music::model::Account::kind_name(&a.kind).to_uppercase()
            );
        }
    }
    Tile {
        open: format!("playlist:{}", p.key()),
        title: p.name.clone(),
        line,
        cover: cover(&p.source_id, &p.cover),
        round: false,
        colour: -1,
    }
}

/// A song row.
pub fn row(k: &Kept, t: &Track, number: bool, current: Option<&str>) -> Row {
    Row {
        key: t.key(),
        title: t.title.clone(),
        line: [t.artist.as_str(), t.album.as_str()]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" · "),
        number: if number && t.track_no > 0 {
            t.track_no.to_string()
        } else {
            String::new()
        },
        cover: cover(&t.source_id, &t.cover),
        downloaded: k.downloads.iter().any(|d| d.key == t.key()),
        current: current == Some(t.key().as_str()),
    }
}

/// The source the filter shows ("" for all), when it's still a source.
pub fn chosen_source(k: &Kept) -> Option<String> {
    let s = k.prefs.text("home_source");
    (!s.is_empty() && k.accounts.iter().any(|a| a.id == s && a.enabled)).then_some(s)
}

/// Whether the filter shows (two or more sources on).
pub fn has_filter(k: &Kept) -> bool {
    k.accounts.iter().filter(|a| a.enabled).count() >= 2
}

/// The library for the main screens (the filter counted).
pub fn library(k: &Kept) -> Merged {
    k.merged(chosen_source(k).as_deref())
}

/// What Home's empty screen says, if Home is empty: (title, line), or the library still coming in.
pub fn home_empty(k: &Kept, refreshing: bool) -> Option<(String, String)> {
    let m = library(k);
    if !m.tracks.is_empty() {
        return None;
    }
    if refreshing {
        return Some((String::new(), w("mu_getting_ready")));
    }
    if k.offline() {
        return Some((w("mu_offline_mode"), w("mu_offline_nothing")));
    }
    Some((w("mu_empty_title"), w("mu_empty_line")))
}

/// Home's sections, in the person's order, each only when it has something.
pub fn home(k: &Kept, phone: &dyn Phone, current: Option<&str>) -> Vec<Section> {
    let m = library(k);
    let now = phone.now();
    let mut out = Vec::new();
    for (id, on) in prefs::home_sections(&k.prefs.text("home_sections")) {
        if !on {
            continue;
        }
        let title = prefs::SECTIONS
            .iter()
            .find(|(s, _, _)| *s == id)
            .map(|(_, t, _)| t.to_string())
            .unwrap_or_default();
        let mut s = Section {
            id: id.clone(),
            title,
            ..Section::default()
        };
        match id.as_str() {
            "pinned" => {
                s.tiles = k
                    .pins
                    .iter()
                    .filter(|p| {
                        p.kind == "liked"
                            || k.account(&p.source_id).map(|a| a.enabled).unwrap_or(false)
                    })
                    .map(|p| Tile {
                        open: if p.kind == "liked" {
                            "liked".into()
                        } else {
                            format!("{}:{}|{}", p.kind, p.source_id, p.id)
                        },
                        title: p.name.clone(),
                        line: String::new(),
                        cover: cover(&p.source_id, &p.cover),
                        round: p.kind == "artist",
                        colour: -1,
                    })
                    .collect();
            }
            "jump" => {
                let mut tiles = vec![Tile {
                    open: "liked".into(),
                    title: w("mu_liked_songs"),
                    ..Tile::default()
                }];
                let mut seen: Vec<String> = Vec::new();
                for p in k.plays.iter().rev() {
                    if let Some(t) = k.track(&p.key) {
                        let ak = format!("{}|{}", t.source_id, t.album_id);
                        if t.album_id.is_empty() || seen.contains(&ak) {
                            continue;
                        }
                        if let Some(al) = m.albums.iter().find(|a| a.key() == ak) {
                            seen.push(ak);
                            tiles.push(album_tile(al));
                        }
                    }
                    if tiles.len() >= 6 {
                        break;
                    }
                }
                s.tiles = tiles;
            }
            "mixes" => s.tiles = mixes(&m, now),
            "added" => {
                let mut v: Vec<&Album> = m.albums.iter().collect();
                v.sort_by_key(|a| std::cmp::Reverse(a.added));
                s.tiles = v.into_iter().take(12).map(album_tile).collect();
            }
            "played" => {
                s.rows = plays::recent_keys(&k.plays, 0, 12)
                    .iter()
                    .filter_map(|key| k.track(key))
                    .map(|t| row(k, t, false, current))
                    .collect();
            }
            _ => {}
        }
        if !s.tiles.is_empty() || !s.rows.is_empty() {
            out.push(s);
        }
    }
    out
}

/// Mixes for you: Liked mix (5 or more liked), Rediscover (not played in a year, 5 or more), Fresh in your library
/// (added this month), Everything (shuffled, up to 500).
pub fn mixes(m: &Merged, now: i64) -> Vec<Tile> {
    let mut v = Vec::new();
    let mix = |id: &str, key: &str, line: String, c: i32| Tile {
        open: format!("mix:{id}"),
        title: w(key),
        line,
        cover: None,
        round: false,
        colour: c,
    };
    let liked = m.tracks.iter().filter(|t| t.liked).count();
    if liked >= 5 {
        v.push(mix(
            "liked",
            "mu_liked_mix",
            count("mu_songs_n", liked as i64),
            0,
        ));
    }
    let fresh = m
        .tracks
        .iter()
        .filter(|t| t.added > now - 31 * 86_400_000)
        .count();
    if fresh > 0 {
        v.push(mix(
            "fresh",
            "mu_fresh",
            count("mu_songs_n", fresh as i64),
            2,
        ));
    }
    if m.tracks.len() >= 5 {
        v.push(mix("rediscover", "mu_rediscover", String::new(), 1));
        v.push(mix(
            "everything",
            "mu_everything",
            count("mu_songs_n", m.tracks.len().min(500) as i64),
            3,
        ));
    }
    v
}

/// Library's lists.
pub const LIBRARY_TABS: [&str; 6] = [
    "playlists",
    "downloads",
    "albums",
    "artists",
    "songs",
    "genres",
];

/// What Library shows on a chip.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryList {
    /// "A to Z · All sources".
    pub line: String,
    /// Tiles (playlists, albums, artists, genres).
    pub tiles: Vec<Tile>,
    /// Songs.
    pub rows: Vec<Row>,
    /// "Showing 400 of 1,204. Search to find the rest." when cut.
    pub more: String,
    /// A note (playlists in offline mode, "148 songs on this phone · 1.2 GB").
    pub note: String,
}

/// One of Library's lists.
pub fn library_list(k: &Kept, tab: &str, current: Option<&str>) -> LibraryList {
    let m = library(k);
    let by_added = k.prefs.text("library_sort") == "added";
    let src = chosen_source(k)
        .and_then(|s| k.account(&s).map(|a| a.name.clone()))
        .unwrap_or_else(|| w("mu_all_sources"));
    let mut out = LibraryList {
        line: format!(
            "{} · {src}",
            if by_added {
                w("mu_recently_added_sort")
            } else {
                w("mu_a_to_z")
            }
        ),
        ..LibraryList::default()
    };
    let shown = |total: usize| {
        if total > MAX_TILES {
            fill(
                "mu_showing_of",
                &[&MAX_TILES.to_string(), &total.to_string()],
            )
        } else {
            String::new()
        }
    };
    match tab {
        "playlists" => {
            if k.offline() {
                out.note = w("mu_playlists_offline");
            } else {
                let badge = has_filter(k);
                out.tiles.push(Tile {
                    open: "liked".into(),
                    title: w("mu_liked_songs"),
                    ..Tile::default()
                });
                out.tiles.push(Tile {
                    open: "listen".into(),
                    title: w("mu_found_with_listen"),
                    ..Tile::default()
                });
                out.tiles
                    .extend(m.playlists.iter().map(|p| playlist_tile(p, badge, k)));
            }
        }
        "downloads" => {
            let used: i64 = k.downloads.iter().map(|d| d.size).sum();
            out.note = fill(
                "mu_on_phone",
                &[
                    &k.downloads.len().to_string(),
                    &music::downloads::size_words(used),
                ],
            );
            out.rows = k
                .downloads
                .iter()
                .filter_map(|d| k.track(&d.key))
                .map(|t| row(k, t, false, current))
                .collect();
        }
        "albums" => {
            let mut v: Vec<&Album> = m.albums.iter().collect();
            if by_added {
                v.sort_by_key(|a| std::cmp::Reverse(a.added));
            }
            out.more = shown(v.len());
            out.tiles = v.into_iter().take(MAX_TILES).map(album_tile).collect();
        }
        "artists" => {
            let mut v: Vec<&Artist> = m.artists.iter().collect();
            if by_added {
                v.sort_by_key(|a| std::cmp::Reverse(a.added));
            }
            out.more = shown(v.len());
            out.tiles = v.into_iter().take(MAX_TILES).map(artist_tile).collect();
        }
        "songs" => {
            let mut v: Vec<&Track> = m.tracks.iter().collect();
            if by_added {
                v.sort_by_key(|t| std::cmp::Reverse(t.added));
            } else {
                v.sort_by_cached_key(|t| matching::sort_key(&t.title));
            }
            out.rows = v
                .into_iter()
                .take(MAX_SONGS)
                .map(|t| row(k, t, false, current))
                .collect();
        }
        _ => {
            out.tiles = library::genres(&m)
                .into_iter()
                .enumerate()
                .map(|(i, (g, n))| Tile {
                    open: format!("genre:{g}"),
                    title: g,
                    line: count("mu_songs_n", n as i64),
                    cover: None,
                    round: false,
                    colour: (i % 8) as i32,
                })
                .collect();
        }
    }
    out
}

/// An opened album, artist, playlist or Liked songs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Opened {
    /// Its title.
    pub title: String,
    /// "artist · year · 11 songs · 42:10".
    pub line: String,
    /// The cover.
    pub cover: Option<(String, String)>,
    /// Round (an artist), a heart tile (Liked songs).
    pub round: bool,
    /// Its albums (an artist).
    pub albums: Vec<Tile>,
    /// Its songs.
    pub rows: Vec<Row>,
    /// Every song's key, in order (Play, Shuffle).
    pub keys: Vec<String>,
    /// Where the queue says it came from ("Album · Night").
    pub from: String,
    /// The empty words (Liked songs).
    pub empty: (String, String),
    /// Every song is downloaded.
    pub all_downloaded: bool,
    /// The pin it would be.
    pub pin: Option<prefs::Pin>,
}

fn total(ts: &[Track]) -> String {
    matching::mmss(ts.iter().map(|t| t.duration_ms).sum())
}

/// Opens `what` (`album:<key>`, `artist:<key>`, `liked`, `genre:<name>`); a playlist's songs come from its server
/// (`playlist_songs`).
pub fn open(
    k: &Kept,
    what: &str,
    playlist_songs: Option<Vec<Track>>,
    current: Option<&str>,
) -> Opened {
    let m = library(k);
    let mut o = Opened::default();
    let finish = |o: &mut Opened, ts: Vec<Track>, numbered: bool| {
        o.keys = ts.iter().map(Track::key).collect();
        o.all_downloaded = !ts.is_empty()
            && ts
                .iter()
                .all(|t| k.downloads.iter().any(|d| d.key == t.key()));
        o.rows = ts.iter().map(|t| row(k, t, numbered, current)).collect();
    };
    if what == "liked" {
        let mut ts: Vec<Track> = m.tracks.iter().filter(|t| t.liked).cloned().collect();
        ts.sort_by_key(|t| std::cmp::Reverse(t.added));
        o.title = w("mu_liked_songs");
        o.line = count("mu_songs_n", ts.len() as i64);
        o.from = w("mu_liked_songs");
        o.empty = (w("mu_liked_empty"), w("mu_liked_empty_line"));
        o.pin = Some(prefs::Pin {
            kind: "liked".into(),
            source_id: String::new(),
            id: String::new(),
            name: w("mu_liked_songs"),
            cover: None,
        });
        finish(&mut o, ts, false);
    } else if let Some(key) = what.strip_prefix("album:") {
        if let Some(al) = m.albums.iter().find(|a| a.key() == key) {
            let ts = library::album_tracks(&m, al);
            o.title = al.title.clone();
            let year = if al.year > 0 {
                al.year.to_string()
            } else {
                String::new()
            };
            o.line = [
                al.artist.clone(),
                year,
                count("mu_songs_n", ts.len() as i64),
                total(&ts),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
            o.cover = cover(&al.source_id, &al.cover);
            o.from = fill("mu_from_album", &[&al.title]);
            o.pin = Some(prefs::Pin {
                kind: "album".into(),
                source_id: al.source_id.clone(),
                id: al.id.clone(),
                name: al.title.clone(),
                cover: al.cover.clone(),
            });
            finish(&mut o, ts, true);
        }
    } else if let Some(key) = what.strip_prefix("artist:") {
        if let Some(ar) = m.artists.iter().find(|a| a.key() == key) {
            let albums = library::artist_albums(&m, ar);
            let name = matching::norm(&ar.name);
            let ts: Vec<Track> = m
                .tracks
                .iter()
                .filter(|t| {
                    (t.source_id == ar.source_id && t.artist_id == ar.id)
                        || matching::main_artist(&t.artist) == name
                })
                .cloned()
                .collect();
            o.title = ar.name.clone();
            o.line = format!(
                "{} · {}",
                count("mu_albums_n", albums.len() as i64),
                count("mu_songs_n", ts.len() as i64)
            );
            o.cover = cover(&ar.source_id, &ar.image);
            o.round = true;
            o.from = fill("mu_from_artist", &[&ar.name]);
            o.albums = albums.iter().map(album_tile).collect();
            o.pin = Some(prefs::Pin {
                kind: "artist".into(),
                source_id: ar.source_id.clone(),
                id: ar.id.clone(),
                name: ar.name.clone(),
                cover: ar.image.clone(),
            });
            finish(&mut o, ts, false);
        }
    } else if let Some(key) = what.strip_prefix("playlist:") {
        if let Some(p) = m.playlists.iter().find(|p| p.key() == key) {
            let ts = playlist_songs.unwrap_or_default();
            let src = k
                .account(&p.source_id)
                .map(|a| a.name.clone())
                .unwrap_or_default();
            o.title = p.name.clone();
            o.line = [
                count("mu_songs_n", ts.len().max(p.track_count as usize) as i64),
                total(&ts),
                src,
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
            o.cover = cover(&p.source_id, &p.cover);
            o.from = fill("mu_from_playlist", &[&p.name]);
            o.pin = Some(prefs::Pin {
                kind: "playlist".into(),
                source_id: p.source_id.clone(),
                id: p.id.clone(),
                name: p.name.clone(),
                cover: p.cover.clone(),
            });
            finish(&mut o, ts, false);
        }
    } else if let Some(g) = what.strip_prefix("genre:") {
        let ts: Vec<Track> = m
            .tracks
            .iter()
            .filter(|t| t.genre.eq_ignore_ascii_case(g))
            .cloned()
            .collect();
        o.title = g.to_string();
        o.line = count("mu_songs_n", ts.len() as i64);
        o.from = g.to_string();
        finish(&mut o, ts, false);
    }
    o
}

/// A mix's songs (`mix:<id>`), shuffled by the queue.
pub fn mix_keys(k: &Kept, id: &str, now: i64) -> Vec<String> {
    let m = library(k);
    let played_lately: std::collections::HashSet<&str> = k
        .plays
        .iter()
        .filter(|p| p.at > now - 365 * 86_400_000)
        .map(|p| p.key.as_str())
        .collect();
    let v: Vec<&Track> = match id {
        "liked" => m.tracks.iter().filter(|t| t.liked).collect(),
        "fresh" => m
            .tracks
            .iter()
            .filter(|t| t.added > now - 31 * 86_400_000)
            .collect(),
        "rediscover" => m
            .tracks
            .iter()
            .filter(|t| !played_lately.contains(t.key().as_str()))
            .collect(),
        _ => m.tracks.iter().take(500).collect(),
    };
    v.into_iter().map(Track::key).collect()
}

/// Search's results (from the phone's copy; works offline).
pub fn search(
    k: &Kept,
    q: &str,
    current: Option<&str>,
) -> (Vec<Tile>, Vec<Row>, Vec<Tile>, Vec<Tile>) {
    let m = library(k);
    let r = library::search(&m, q);
    (
        r.artists.iter().map(artist_tile).collect(),
        r.tracks
            .iter()
            .take(30)
            .map(|t| row(k, t, false, current))
            .collect(),
        r.albums.iter().map(album_tile).collect(),
        r.playlists
            .iter()
            .map(|p| playlist_tile(p, false, k))
            .collect(),
    )
}

/// The listening story card on Discover: ("42 hours", "1,318 plays · Top artist Hazel Arden"), hidden with no plays.
pub fn story_card(k: &Kept, phone: &dyn Phone) -> Option<(String, String)> {
    let s = plays::story(&k.plays, phone::period_start(phone, Period::Year), |ms| {
        phone::hour_of(phone, ms)
    });
    (s.plays > 0).then(|| {
        (
            fill("mu_hours", &[&format!("{}", s.hours.round() as i64)]),
            fill("mu_story_line", &[&s.plays.to_string(), &s.top_artist]),
        )
    })
}

/// The listening story for a period.
pub fn story(k: &Kept, phone: &dyn Phone, period: Period) -> plays::Story {
    plays::story(&k.plays, phone::period_start(phone, period), |ms| {
        phone::hour_of(phone, ms)
    })
}

/// Discover's "Recently added": albums, artists and 50 songs, newest first.
pub fn recently_added(k: &Kept, current: Option<&str>) -> (Vec<Tile>, Vec<Tile>, Vec<Row>) {
    let m = library(k);
    let mut al: Vec<&Album> = m.albums.iter().collect();
    al.sort_by_key(|a| std::cmp::Reverse(a.added));
    let mut ar: Vec<&Artist> = m.artists.iter().collect();
    ar.sort_by_key(|a| std::cmp::Reverse(a.added));
    let mut ts: Vec<&Track> = m.tracks.iter().collect();
    ts.sort_by_key(|t| std::cmp::Reverse(t.added));
    (
        al.into_iter().take(24).map(album_tile).collect(),
        ar.into_iter().take(24).map(artist_tile).collect(),
        ts.into_iter()
            .take(50)
            .map(|t| row(k, t, false, current))
            .collect(),
    )
}

/// Discover's radio tiles: "[Artist] radio" for the most played artists, "Songs like [song]" for the most played songs.
pub fn radio(k: &Kept) -> Vec<Tile> {
    let top = plays::top(&k.plays, 0, 20);
    let mut v: Vec<Tile> = Vec::new();
    for (i, (p, _)) in top.iter().enumerate() {
        if v.len() >= 8 {
            break;
        }
        if i % 2 == 0 {
            let a = p
                .artist
                .split([',', '&'])
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !a.is_empty() && !v.iter().any(|t| t.title.starts_with(&a)) {
                v.push(Tile {
                    open: format!("radio:{}", p.key),
                    title: fill("mu_artist_radio", &[&a]),
                    colour: (v.len() % 8) as i32,
                    ..Tile::default()
                });
            }
        } else {
            v.push(Tile {
                open: format!("radio:{}", p.key),
                title: fill("mu_songs_like", &[&p.title]),
                colour: (v.len() % 8) as i32,
                ..Tile::default()
            });
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;
    use music::model::{Account, Snapshot};

    fn kept(dir: &std::path::Path, phone: &FakePhone) -> Kept {
        let mut k = Kept::load(dir, phone);
        k.accounts.insert(
            0,
            Account {
                id: "a".into(),
                kind: "jellyfin".into(),
                name: "Home".into(),
                enabled: true,
                ..Account::default()
            },
        );
        let t = |id: &str, liked: bool| Track {
            source_id: "a".into(),
            id: id.into(),
            title: format!("Song {id}"),
            artist: "Mira".into(),
            album: "Night".into(),
            album_id: "al".into(),
            artist_id: "ar".into(),
            track_no: id.parse().unwrap(),
            liked,
            duration_ms: 60_000,
            genre: "Pop".into(),
            added: phone.now(),
            ..Track::default()
        };
        k.libraries.push(Snapshot {
            source_id: "a".into(),
            at: 1,
            albums: vec![Album {
                source_id: "a".into(),
                id: "al".into(),
                title: "Night".into(),
                artist: "Mira".into(),
                year: 2021,
                ..Album::default()
            }],
            artists: vec![Artist {
                source_id: "a".into(),
                id: "ar".into(),
                name: "Mira".into(),
                ..Artist::default()
            }],
            playlists: vec![Playlist {
                source_id: "a".into(),
                id: "p".into(),
                name: "Road trip".into(),
                track_count: 2,
                ..Playlist::default()
            }],
            tracks: (1..=6).map(|i| t(&i.to_string(), i <= 5)).collect(),
        });
        k
    }

    #[test]
    fn home_in_the_persons_order() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = kept(dir.path(), &phone);
        k.prefs.put(
            "home_sections",
            music::prefs::Val::Text("added:1,mixes:1,jump:0".into()),
        );
        let h = home(&k, &phone, None);
        let ids: Vec<&str> = h.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["added", "mixes"]);
        assert!(h[1].tiles.iter().any(|t| t.open == "mix:liked"));
        assert!(home_empty(&k, false).is_none());
    }

    #[test]
    fn library_and_album() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let k = kept(dir.path(), &phone);
        let l = library_list(&k, "playlists", None);
        assert_eq!(l.tiles.len(), 3);
        assert_eq!(l.line, "A to Z · All sources");
        let a = open(&k, "album:a|al", None, Some("a|2"));
        assert_eq!(a.line, "Mira · 2021 · 6 songs · 6:00");
        assert_eq!(a.rows[0].number, "1");
        assert!(a.rows[1].current);
        assert_eq!(a.from, "Album · Night");
        assert_eq!(open(&k, "liked", None, None).keys.len(), 5);
        assert_eq!(library_list(&k, "genres", None).tiles[0].title, "Pop");
    }

    #[test]
    fn search_and_story() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = kept(dir.path(), &phone);
        let (artists, songs, albums, _) = search(&k, "night", None);
        assert!(artists.is_empty() && albums.len() == 1 && songs.len() == 6);
        assert!(story_card(&k, &phone).is_none());
        k.plays.push(music::plays::Play {
            key: "a|1".into(),
            title: "Song 1".into(),
            artist: "Mira".into(),
            album: "Night".into(),
            at: phone.now(),
            ms: 3_600_000,
            cover: None,
            source_id: "a".into(),
        });
        let (hours, line) = story_card(&k, &phone).unwrap();
        assert_eq!(hours, "1 hours");
        assert_eq!(line, "1 plays · Top artist Mira");
    }
}
