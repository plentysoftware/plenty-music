//! Every source's library merged into one (0.20.4's `Library.merged`): the same song in two sources shows once, from
//! the source higher in the list; offline mode keeps only what plays with no connection; quick search of the phone's
//! copy.

use std::collections::HashSet;

use crate::matching::{self, norm};
use crate::model::{Account, Album, Artist, Playlist, SearchResults, Snapshot, Track};

/// One library from every chosen source.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Merged {
    /// Songs.
    pub tracks: Vec<Track>,
    /// Albums, A to Z.
    pub albums: Vec<Album>,
    /// Artists, A to Z.
    pub artists: Vec<Artist>,
    /// Playlists, by name.
    pub playlists: Vec<Playlist>,
}

fn dedupe<T, K: Fn(&T) -> String>(all: Vec<T>, key: K) -> Vec<T> {
    let mut seen = HashSet::new();
    all.into_iter().filter(|x| seen.insert(key(x))).collect()
}

/// The duplicate key for a song: artist, title, album and length in 5-second steps.
pub fn track_dupe_key(t: &Track) -> String {
    format!(
        "{}|{}|{}",
        matching::key(&t.artist, &t.title),
        norm(&t.album),
        t.duration_ms / 5000
    )
}

/// Merges the enabled sources' libraries (in the person's order). `only`: one source's id. `merge`: Merge duplicates.
pub fn merge(accounts: &[Account], snaps: &[Snapshot], only: Option<&str>, merge: bool) -> Merged {
    let chosen: Vec<&Snapshot> = accounts
        .iter()
        .filter(|a| a.enabled && only.map(|o| o == a.id).unwrap_or(true))
        .filter_map(|a| snaps.iter().find(|s| s.source_id == a.id))
        .collect();
    let merge = only.is_none() && merge;
    let tracks: Vec<Track> = chosen.iter().flat_map(|s| s.tracks.clone()).collect();
    let albums: Vec<Album> = chosen.iter().flat_map(|s| s.albums.clone()).collect();
    let artists: Vec<Artist> = chosen.iter().flat_map(|s| s.artists.clone()).collect();
    let mut playlists: Vec<Playlist> = chosen.iter().flat_map(|s| s.playlists.clone()).collect();
    let tracks = if merge {
        dedupe(tracks, track_dupe_key)
    } else {
        tracks
    };
    let mut albums = if merge {
        dedupe(albums, |a| matching::key(&a.artist, &a.title))
    } else {
        albums
    };
    let mut artists = if merge {
        dedupe(artists, |a| norm(&a.name))
    } else {
        artists
    };
    albums.sort_by_cached_key(|a| matching::sort_key(&a.title));
    artists.sort_by_cached_key(|a| matching::sort_key(&a.name));
    playlists.sort_by_cached_key(|p| p.name.to_lowercase());
    Merged {
        tracks,
        albums,
        artists,
        playlists,
    }
}

/// Offline mode: only songs that play with no connection (`playable`: on this phone or downloaded), their albums and
/// artists, and no playlists (they live on the servers).
pub fn offline_only(m: Merged, playable: impl Fn(&Track) -> bool) -> Merged {
    let tracks: Vec<Track> = m.tracks.into_iter().filter(|t| playable(t)).collect();
    let album_keys: HashSet<String> = tracks
        .iter()
        .map(|t| format!("{}|{}", t.source_id, t.album_id))
        .collect();
    let album_names: HashSet<String> = tracks
        .iter()
        .map(|t| {
            let a = if t.album_artist.is_empty() {
                &t.artist
            } else {
                &t.album_artist
            };
            matching::key(a, &t.album)
        })
        .collect();
    let artist_names: HashSet<String> = tracks
        .iter()
        .flat_map(|t| {
            [
                norm(&t.artist),
                norm(&t.album_artist),
                matching::main_artist(&t.artist),
            ]
        })
        .collect();
    Merged {
        albums: m
            .albums
            .into_iter()
            .filter(|a| {
                album_keys.contains(&a.key())
                    || album_names.contains(&matching::key(&a.artist, &a.title))
            })
            .collect(),
        artists: m
            .artists
            .into_iter()
            .filter(|a| artist_names.contains(&norm(&a.name)))
            .collect(),
        playlists: Vec::new(),
        tracks,
    }
}

/// Quick search of the phone's copy (instant, works offline): every word must be in the song's title, artist or
/// album; songs whose title starts with the search come first.
pub fn search(m: &Merged, query: &str) -> SearchResults {
    let q = norm(query);
    if q.is_empty() {
        return SearchResults::default();
    }
    let words: Vec<&str> = q.split(' ').filter(|w| !w.is_empty()).collect();
    let hit = |fields: &[&str]| {
        let hay = fields.iter().map(|f| norm(f)).collect::<Vec<_>>().join(" ");
        words.iter().all(|w| hay.contains(w))
    };
    let mut tracks: Vec<Track> = m
        .tracks
        .iter()
        .filter(|t| hit(&[&t.title, &t.artist, &t.album]))
        .cloned()
        .collect();
    tracks.sort_by_key(|t| if norm(&t.title).starts_with(&q) { 0 } else { 1 });
    tracks.truncate(100);
    SearchResults {
        tracks,
        albums: m
            .albums
            .iter()
            .filter(|a| hit(&[&a.title, &a.artist]))
            .take(40)
            .cloned()
            .collect(),
        artists: m
            .artists
            .iter()
            .filter(|a| hit(&[&a.name]))
            .take(40)
            .cloned()
            .collect(),
        playlists: m
            .playlists
            .iter()
            .filter(|p| hit(&[&p.name]))
            .take(40)
            .cloned()
            .collect(),
    }
}

/// An album's songs in order (disc, then track, then title).
pub fn album_tracks(m: &Merged, album: &Album) -> Vec<Track> {
    let mut v: Vec<Track> = m
        .tracks
        .iter()
        .filter(|t| {
            (t.source_id == album.source_id && t.album_id == album.id)
                || (matching::key(
                    if t.album_artist.is_empty() {
                        &t.artist
                    } else {
                        &t.album_artist
                    },
                    &t.album,
                ) == matching::key(&album.artist, &album.title))
        })
        .cloned()
        .collect();
    v.sort_by(|a, b| {
        (a.disc, a.track_no, a.title.clone()).cmp(&(b.disc, b.track_no, b.title.clone()))
    });
    v
}

/// An artist's albums, newest first.
pub fn artist_albums(m: &Merged, artist: &Artist) -> Vec<Album> {
    let n = norm(&artist.name);
    let mut v: Vec<Album> = m
        .albums
        .iter()
        .filter(|a| {
            (a.source_id == artist.source_id && a.artist_id == artist.id) || norm(&a.artist) == n
        })
        .cloned()
        .collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.year));
    v
}

/// Genres by size: (name, songs), biggest first.
pub fn genres(m: &Merged) -> Vec<(String, usize)> {
    let mut v: Vec<(String, usize)> = Vec::new();
    for t in &m.tracks {
        if t.genre.trim().is_empty() {
            continue;
        }
        match v.iter_mut().find(|(g, _)| g.eq_ignore_ascii_case(&t.genre)) {
            Some((_, n)) => *n += 1,
            None => v.push((t.genre.clone(), 1)),
        }
    }
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr(src: &str, id: &str, title: &str, artist: &str) -> Track {
        Track {
            source_id: src.into(),
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: "X".into(),
            duration_ms: 200_000,
            ..Track::default()
        }
    }

    fn acc(id: &str) -> Account {
        Account {
            id: id.into(),
            kind: "jellyfin".into(),
            enabled: true,
            ..Account::default()
        }
    }

    #[test]
    fn the_first_source_wins() {
        let a = Snapshot {
            source_id: "a".into(),
            tracks: vec![tr("a", "1", "Song", "Band")],
            ..Snapshot::default()
        };
        let b = Snapshot {
            source_id: "b".into(),
            tracks: vec![tr("b", "9", "Song", "Band"), tr("b", "8", "Other", "Band")],
            ..Snapshot::default()
        };
        let m = merge(&[acc("a"), acc("b")], &[a.clone(), b.clone()], None, true);
        assert_eq!(m.tracks.len(), 2);
        assert_eq!(m.tracks[0].source_id, "a");
        let m = merge(&[acc("b"), acc("a")], &[a.clone(), b.clone()], None, true);
        assert_eq!(m.tracks[0].source_id, "b");
        assert_eq!(
            merge(&[acc("a"), acc("b")], &[a, b], None, false)
                .tracks
                .len(),
            3
        );
    }

    #[test]
    fn offline_keeps_what_plays() {
        let a = Snapshot {
            source_id: "a".into(),
            tracks: vec![tr("a", "1", "Song", "Band"), tr("a", "2", "Gone", "Other")],
            playlists: vec![Playlist::default()],
            ..Snapshot::default()
        };
        let m = offline_only(merge(&[acc("a")], &[a], None, true), |t| t.id == "1");
        assert_eq!(m.tracks.len(), 1);
        assert!(m.playlists.is_empty());
    }

    #[test]
    fn search_words_anywhere() {
        let a = Snapshot {
            source_id: "a".into(),
            tracks: vec![
                tr("a", "1", "Golden Hour", "Mira Vale"),
                tr("a", "2", "Hour of Gold", "Mira"),
            ],
            ..Snapshot::default()
        };
        let m = merge(&[acc("a")], &[a], None, true);
        let r = search(&m, "hour mira");
        assert_eq!(r.tracks.len(), 2);
        let r = search(&m, "hour");
        assert_eq!(r.tracks[0].id, "2");
        assert!(search(&m, "  ").tracks.is_empty());
    }
}
