//! Playlists on their servers (Jellyfin is the source of truth: a playlist is the server's): making one, adding and
//! removing songs, renaming, deleting to the recycle bin (family answer 36: straight to the bin with Undo, no dialog;
//! putting it back makes it again on its server with the same songs in the same order, under a new id there), the
//! server's lyrics, importing a playlist file (matched against the library) and exporting one (M3U, CSV, JSPF, XSPF).

use music::matching::{Index, Level, Wanted};
use music::model::{Playlist, Track};
use music::playlists::Parsed;
use serde_json::{json, Value};

use crate::keep::{Binned, Kept};
use crate::net;
use crate::phone::Phone;
use crate::sources::{get, jf, sub, subsonic_call, Net};

/// The bin's kind for a playlist.
pub const BIN_KIND: &str = "music_playlist";

fn send(n: &Net<'_>, a: &music::model::Account, r: &music::sources::Req) -> Result<Value, String> {
    net::json_from_source(n.http, a, r, n.check)
        .map(|(_, v)| v)
        .map_err(|e| e.words())
}

/// Where a new playlist can go: sources that make playlists (Jellyfin, Emby, Navidrome/Subsonic), as (id, name).
pub fn servers(k: &Kept) -> Vec<(String, String)> {
    k.accounts
        .iter()
        .filter(|a| a.enabled && matches!(a.kind.as_str(), "jellyfin" | "emby" | "subsonic"))
        .map(|a| (a.id.clone(), a.name.clone()))
        .collect()
}

/// Makes a playlist on a server with these songs (keys of that server's songs), giving its new id.
pub fn create(
    k: &Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    source_id: &str,
    name: &str,
    keys: &[String],
) -> Result<String, String> {
    let a = k
        .account(source_id)
        .ok_or_else(|| "That source was removed".to_string())?;
    let ids = ids_on(source_id, keys);
    match a.kind.as_str() {
        "jellyfin" | "emby" => {
            let v = send(n, a, &jf(a, phone).create_playlist(name, &ids))?;
            Ok(v.get("Id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string())
        }
        "subsonic" => {
            let v = send(n, a, &sub(a, phone).create_playlist(name, &ids))?;
            let r = subsonic_call(&v)?;
            Ok(music::json::o(r, "playlist")
                .map(|p| music::json::s(p, "id"))
                .unwrap_or_default())
        }
        _ => Err(music::sources::why_not(
            &a.kind,
            music::sources::Cap::Playlists,
        )),
    }
}

/// The ids on `source_id` of these song keys (`source|id`), in order.
pub fn ids_on(source_id: &str, keys: &[String]) -> Vec<String> {
    keys.iter()
        .filter_map(|k| k.split_once('|'))
        .filter(|(s, _)| *s == source_id)
        .map(|(_, id)| id.to_string())
        .collect()
}

/// Adds songs to a playlist.
pub fn add(
    k: &Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    p: &Playlist,
    keys: &[String],
) -> Result<usize, String> {
    let a = k
        .account(&p.source_id)
        .ok_or_else(|| "That source was removed".to_string())?;
    let ids = ids_on(&p.source_id, keys);
    if ids.is_empty() {
        return Err(crate::w("mu_other_server"));
    }
    match a.kind.as_str() {
        "jellyfin" | "emby" => {
            for r in jf(a, phone).add_to_playlist(&p.id, &ids) {
                send(n, a, &r)?;
            }
        }
        "subsonic" => {
            let v = send(n, a, &sub(a, phone).add_to_playlist(&p.id, &ids))?;
            subsonic_call(&v)?;
        }
        _ => {
            return Err(music::sources::why_not(
                &a.kind,
                music::sources::Cap::Playlists,
            ))
        }
    }
    Ok(ids.len())
}

/// Removes songs from a playlist: `at` are their places in its list (`songs` is the list as the server gave it).
pub fn remove_songs(
    k: &Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    p: &Playlist,
    songs: &[Track],
    at: &[usize],
) -> Result<(), String> {
    let a = k
        .account(&p.source_id)
        .ok_or_else(|| "That source was removed".to_string())?;
    match a.kind.as_str() {
        "jellyfin" | "emby" => {
            let entries: Vec<String> = at
                .iter()
                .filter_map(|i| songs.get(*i))
                .map(|t| {
                    if t.entry_id.is_empty() {
                        t.id.clone()
                    } else {
                        t.entry_id.clone()
                    }
                })
                .collect();
            for r in jf(a, phone).remove_from_playlist(&p.id, &entries) {
                send(n, a, &r)?;
            }
        }
        "subsonic" => {
            let places: Vec<i64> = at.iter().map(|i| *i as i64).collect();
            let v = send(n, a, &sub(a, phone).remove_from_playlist(&p.id, &places))?;
            subsonic_call(&v)?;
        }
        _ => {
            return Err(music::sources::why_not(
                &a.kind,
                music::sources::Cap::Playlists,
            ))
        }
    }
    Ok(())
}

/// Renames a playlist on its server, and in what's kept.
pub fn rename(
    k: &mut Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    p: &Playlist,
    name: &str,
) -> Result<(), String> {
    let a = k
        .account(&p.source_id)
        .cloned()
        .ok_or_else(|| "That source was removed".to_string())?;
    match a.kind.as_str() {
        "jellyfin" | "emby" => {
            send(n, &a, &jf(&a, phone).rename_playlist(&p.id, name))?;
        }
        "subsonic" => {
            let v = send(n, &a, &sub(&a, phone).rename_playlist(&p.id, name))?;
            subsonic_call(&v)?;
        }
        _ => {
            return Err(music::sources::why_not(
                &a.kind,
                music::sources::Cap::Playlists,
            ))
        }
    }
    if let Some(l) = k.libraries.iter_mut().find(|l| l.source_id == p.source_id) {
        if let Some(x) = l.playlists.iter_mut().find(|x| x.id == p.id) {
            x.name = name.to_string();
        }
    }
    let _ = k.save_library(&p.source_id);
    Ok(())
}

/// What the bin keeps to make a deleted playlist again.
pub fn binned(p: &Playlist, songs: &[Track], server: &str, now: i64) -> Binned {
    Binned {
        id: format!("playlist:{}", p.key()),
        kind: BIN_KIND.into(),
        title: p.name.clone(),
        line: crate::fill(
            "mu_bin_playlist_line",
            &[&crate::count("mu_songs_n", songs.len() as i64), server],
        ),
        at: now,
        data: json!({
            "sourceId": p.source_id,
            "name": p.name,
            "keys": songs.iter().map(Track::key).collect::<Vec<_>>(),
        }),
    }
}

/// Deletes a playlist on its server and puts it in the bin (no dialog: answer 36). `songs`: its songs, in order.
pub fn delete(
    k: &mut Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    p: &Playlist,
    songs: &[Track],
) -> Result<Binned, String> {
    let a = k
        .account(&p.source_id)
        .cloned()
        .ok_or_else(|| "That source was removed".to_string())?;
    match a.kind.as_str() {
        "jellyfin" | "emby" => {
            send(n, &a, &jf(&a, phone).delete_playlist(&p.id))?;
        }
        "subsonic" => {
            let v = send(n, &a, &sub(&a, phone).delete_playlist(&p.id))?;
            subsonic_call(&v)?;
        }
        _ => {
            return Err(music::sources::why_not(
                &a.kind,
                music::sources::Cap::Playlists,
            ))
        }
    }
    let b = binned(p, songs, &a.name, phone.now());
    gone_here(k, p);
    k.to_bin(b.clone());
    k.save_state().map_err(|e| e.0)?;
    Ok(b)
}

/// Takes a playlist out of what's kept (its library's copy and pins).
pub fn gone_here(k: &mut Kept, p: &Playlist) {
    if let Some(l) = k.libraries.iter_mut().find(|l| l.source_id == p.source_id) {
        l.playlists.retain(|x| x.id != p.id);
    }
    let key = format!("playlist:{}", p.key());
    k.pins.retain(|x| x.key() != key && x.id != p.id);
    let _ = k.save_library(&p.source_id);
}

/// Makes a binned playlist again on its server (a new id there), taking it out of the bin.
pub fn restore(
    k: &mut Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    bin_id: &str,
) -> Result<String, String> {
    let b = k
        .bin
        .iter()
        .find(|b| b.id == bin_id && b.kind == BIN_KIND)
        .cloned()
        .ok_or_else(|| "That isn't in the bin any more".to_string())?;
    let source = b.data.get("sourceId").and_then(Value::as_str).unwrap_or("");
    let name = b
        .data
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(&b.title);
    let keys: Vec<String> = b
        .data
        .get("keys")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let id = create(k, phone, n, source, name, &keys)?;
    if let Some(l) = k.libraries.iter_mut().find(|l| l.source_id == source) {
        l.playlists.push(Playlist {
            source_id: source.to_string(),
            id: id.clone(),
            name: name.to_string(),
            track_count: keys.len() as i64,
            can_edit: true,
            ..Playlist::default()
        });
    }
    let _ = k.save_library(source);
    k.bin.retain(|x| x.id != bin_id);
    k.save_state().map_err(|e| e.0)?;
    Ok(id)
}

/// The server's lyrics (Jellyfin's, OpenSubsonic's), or none.
pub fn server_lyrics(
    k: &Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    t: &Track,
) -> Vec<music::model::LyricLine> {
    let Some(a) = k.account(&t.source_id) else {
        return Vec::new();
    };
    match a.kind.as_str() {
        "jellyfin" | "emby" => get(n, a, &jf(a, phone).lyrics(&t.id))
            .map(|v| music::sources::jellyfin::Jellyfin::lyrics_answer(&v))
            .unwrap_or_default(),
        "subsonic" => {
            let s = sub(a, phone);
            let by_id = get(n, a, &s.lyrics_by_id(&t.id))
                .ok()
                .and_then(|v| {
                    subsonic_call(&v)
                        .ok()
                        .map(music::sources::subsonic::Subsonic::lyrics_answer)
                })
                .unwrap_or_default();
            if !by_id.is_empty() {
                return by_id;
            }
            get(n, a, &s.lyrics(t))
                .ok()
                .and_then(|v| {
                    subsonic_call(&v)
                        .ok()
                        .map(music::sources::subsonic::Subsonic::lyrics_answer)
                })
                .unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// Who a Jellyfin playlist is shared with: each other person on the server as (id, name, 0 can't see, 1 can listen,
/// 2 can change).
pub fn sharing(
    k: &Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    p: &Playlist,
) -> Result<Vec<(String, String, i64)>, String> {
    let a = k
        .account(&p.source_id)
        .ok_or_else(|| "That source was removed".to_string())?;
    if !matches!(a.kind.as_str(), "jellyfin" | "emby") {
        return Err(music::sources::why_not(
            &a.kind,
            music::sources::Cap::SharePlaylists,
        ));
    }
    let j = jf(a, phone);
    let people = send(n, a, &j.users(false)).or_else(|_| send(n, a, &j.users(true)))?;
    let shares = send(n, a, &j.shares(&p.id)).unwrap_or(Value::Null);
    let level = |id: &str| -> i64 {
        shares
            .as_array()
            .and_then(|l| {
                l.iter()
                    .find(|x| x.get("UserId").and_then(Value::as_str) == Some(id))
            })
            .map(|x| {
                if x.get("CanEdit").and_then(Value::as_bool).unwrap_or(false) {
                    2
                } else {
                    1
                }
            })
            .unwrap_or(0)
    };
    Ok(people
        .as_array()
        .map(|l| l.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter_map(|u| {
            let id = u.get("Id").and_then(Value::as_str)?.to_string();
            let name = u
                .get("Name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            (id != a.user_id).then(|| {
                let l = level(&id);
                (id, name, l)
            })
        })
        .collect())
}

/// Saves who a Jellyfin playlist is shared with (only the people whose level changed).
pub fn save_sharing(
    k: &Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    p: &Playlist,
    changes: &[(String, i64)],
) -> Result<(), String> {
    let a = k
        .account(&p.source_id)
        .ok_or_else(|| "That source was removed".to_string())?;
    let j = jf(a, phone);
    for (id, level) in changes {
        let edit = match level {
            0 => None,
            1 => Some(false),
            _ => Some(true),
        };
        send(n, a, &j.set_share(&p.id, id, edit))?;
    }
    Ok(())
}

/// Makes a Navidrome playlist public or private.
pub fn set_public(
    k: &Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    p: &Playlist,
    public: bool,
) -> Result<(), String> {
    let a = k
        .account(&p.source_id)
        .ok_or_else(|| "That source was removed".to_string())?;
    let v = send(n, a, &sub(a, phone).set_public(&p.id, public))?;
    subsonic_call(&v).map(|_| ())
}

/// One song of an imported playlist, matched against the library.
#[derive(Debug, Clone, PartialEq)]
pub struct Matched {
    /// What the file asked for.
    pub wanted: Wanted,
    /// The song picked (its key), if any.
    pub key: Option<String>,
    /// How sure.
    pub level: Level,
    /// Left out by the person.
    pub left_out: bool,
}

/// Matches an imported playlist's songs against the library on one server (or every server for "").
pub fn match_songs(k: &Kept, parsed: &Parsed, source_id: &str) -> Vec<Matched> {
    let all = k.merged(None).tracks;
    let tracks: Vec<Track> = all
        .into_iter()
        .filter(|t| source_id.is_empty() || t.source_id == source_id)
        .collect();
    let idx = Index::new(&tracks);
    parsed
        .songs
        .iter()
        .map(|w| {
            let f = idx.find(w);
            Matched {
                wanted: w.clone(),
                key: f.track.and_then(|i| idx.track(i)).map(Track::key),
                level: f.level,
                left_out: false,
            }
        })
        .collect()
}

/// The keys an import makes its playlist from: sure and close matches, and near ones the person kept.
pub fn import_keys(m: &[Matched]) -> Vec<String> {
    m.iter()
        .filter(|x| !x.left_out && x.level != Level::None)
        .filter_map(|x| x.key.clone())
        .collect()
}

/// A playlist as a file: (file name, type, text) for M3U, CSV, JSPF or XSPF.
pub fn export(format: &str, name: &str, songs: &[Track]) -> (String, String, String) {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    match format {
        "csv" => (
            format!("{safe}.csv"),
            "text/csv".into(),
            music::playlists::to_csv(songs),
        ),
        "jspf" => (
            format!("{safe}.jspf"),
            "application/json".into(),
            music::playlists::to_jspf(name, songs),
        ),
        "xspf" => (
            format!("{safe}.xspf"),
            "application/xspf+xml".into(),
            music::playlists::to_xspf(name, songs),
        ),
        _ => (
            format!("{safe}.m3u8"),
            "audio/x-mpegurl".into(),
            music::playlists::to_m3u(name, songs),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;

    #[test]
    fn a_deleted_playlist_waits_in_the_bin() {
        let p = Playlist {
            source_id: "s1".into(),
            id: "p1".into(),
            name: "Road trip".into(),
            ..Playlist::default()
        };
        let songs = vec![
            Track {
                source_id: "s1".into(),
                id: "a".into(),
                ..Track::default()
            },
            Track {
                source_id: "s1".into(),
                id: "b".into(),
                ..Track::default()
            },
        ];
        let b = binned(&p, &songs, "Jellyfin", 5);
        assert_eq!(b.kind, BIN_KIND);
        assert_eq!(b.data["keys"], json!(["s1|a", "s1|b"]));
        assert!(b.line.contains("2 songs"));
        assert_eq!(ids_on("s1", &["s1|a".into(), "s2|x".into()]), vec!["a"]);
    }

    #[test]
    fn importing_matches_the_library() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        k.accounts.push(music::model::Account {
            id: "s1".into(),
            kind: "jellyfin".into(),
            enabled: true,
            ..music::model::Account::default()
        });
        k.libraries.push(music::model::Snapshot {
            source_id: "s1".into(),
            tracks: vec![Track {
                source_id: "s1".into(),
                id: "t1".into(),
                title: "Song One".into(),
                artist: "Band".into(),
                ..Track::default()
            }],
            ..music::model::Snapshot::default()
        });
        let parsed = Parsed {
            name: "Mine".into(),
            songs: vec![
                Wanted::new("Song One", "Band"),
                Wanted::new("Missing", "Nobody"),
            ],
        };
        let m = match_songs(&k, &parsed, "");
        assert_eq!(m[0].key.as_deref(), Some("s1|t1"));
        assert_eq!(m[1].level, Level::None);
        assert_eq!(import_keys(&m), vec!["s1|t1"]);
        let (file, kind, text) = export("m3u", "Road/trip", &[]);
        assert_eq!(file, "Road_trip.m3u8");
        assert_eq!(kind, "audio/x-mpegurl");
        assert!(text.starts_with("#EXTM3U"));
    }
}
