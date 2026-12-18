//! Downloads and smart downloads (0.20.4's `Downloads`): songs asked for by hand stay until removed; smart downloads
//! come and go to match the rules, never past the limit. Files go where 0.20.4 put them
//! (`Android/data/<app>/files/music/<safe key>`), `files/downloads.json` and `files/downloads_pending.txt` keep their
//! shapes. One song at a time: no connection or no room stops the round (nothing is forgotten), anything else skips
//! that song.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use music::downloads::{self as dl, Entry, SmartRules};
use music::model::Track;
use plenty_sync::http::{Body, Request, AWAY_TIMEOUT};

use crate::keep::Kept;
use crate::net::{self, AGENT};
use crate::phone::Phone;
use crate::sources::{self, Net, Stream};

/// The background job that downloads what's waiting.
pub const JOB: &str = "music_downloads";
/// The background job that works out smart downloads (every 6 hours).
pub const SMART_JOB: &str = "music_smart";
/// Room left for the phone itself.
pub const KEEP_FREE: i64 = 200 * 1024 * 1024;

/// Asks for songs by hand (they stay until removed). Songs on this phone are skipped. Gives how many were added.
pub fn want(k: &mut Kept, keys: &[String]) -> usize {
    let mut n = 0;
    for key in keys {
        if key.starts_with("local|") {
            continue;
        }
        if let Some(e) = k.downloads.iter_mut().find(|e| e.key == *key) {
            e.manual = true;
        } else if !k.pending.iter().any(|(p, _)| p == key) {
            k.pending.push((key.clone(), true));
            n += 1;
        }
    }
    let _ = k.save_downloads();
    n
}

/// Removes downloads (and anything waiting) for these songs.
pub fn remove(k: &mut Kept, keys: &[String]) {
    k.pending.retain(|(p, _)| !keys.contains(p));
    let (gone, kept): (Vec<Entry>, Vec<Entry>) = std::mem::take(&mut k.downloads)
        .into_iter()
        .partition(|e| keys.contains(&e.key));
    k.downloads = kept;
    for e in gone {
        let _ = std::fs::remove_file(&e.file);
    }
    let _ = k.save_downloads();
}

/// Removes a source's downloads (when it's removed).
pub fn forget_source(k: &mut Kept, source_id: &str) {
    let pre = format!("{source_id}|");
    let keys: Vec<String> = k
        .downloads
        .iter()
        .map(|e| e.key.clone())
        .chain(k.pending.iter().map(|(p, _)| p.clone()))
        .filter(|x| x.starts_with(&pre))
        .collect();
    remove(k, &keys);
}

/// Whether a song is on the phone, or waiting.
pub fn state_of(k: &Kept, key: &str) -> (bool, bool) {
    (
        k.downloads.iter().any(|e| e.key == key),
        k.pending.iter().any(|(p, _)| p == key),
    )
}

/// Space used by downloads.
pub fn used(k: &Kept) -> i64 {
    k.downloads.iter().map(|e| e.size).sum()
}

/// Smart downloads' rules from the settings.
pub fn rules(k: &Kept) -> SmartRules {
    SmartRules {
        liked: k.prefs.on("smart_liked"),
        most: k.prefs.on("smart_most"),
        new: k.prefs.on("smart_new"),
    }
}

/// The playlists smart downloads follows.
pub fn smart_playlists(k: &Kept) -> Vec<music::model::Playlist> {
    let chosen = k.prefs.set("smart_playlists");
    k.merged(None)
        .playlists
        .into_iter()
        .filter(|p| chosen.contains(&p.key()))
        .collect()
}

/// Chosen playlists' picker ("Keep these playlists", 0.20.4's `pickPlaylists`): every playlist, as (key, name,
/// chosen).
pub fn playlist_choices(k: &Kept) -> Vec<(String, String, bool)> {
    let chosen = k.prefs.set("smart_playlists");
    k.merged(None)
        .playlists
        .iter()
        .map(|p| (p.key(), p.name.clone(), chosen.contains(&p.key())))
        .collect()
}

/// Keeps what the picker shows ticked (key, ticked). A chosen playlist that isn't shown (its server is off now) stays
/// chosen, as 0.20.4 kept it. The setting is saved.
pub fn choose_playlists(k: &mut Kept, shown: &[(String, bool)]) -> Result<(), String> {
    let mut chosen = k.prefs.set("smart_playlists");
    for (key, ticked) in shown {
        if *ticked {
            chosen.insert(key.clone());
        } else {
            chosen.remove(key);
        }
    }
    k.prefs
        .put("smart_playlists", music::prefs::Val::Set(chosen));
    k.save_state().map_err(|e| e.0)
}

/// Works out what smart downloads should hold now: removes smart copies no longer wanted and queues what's missing.
/// `playlist_songs`: the followed playlists' songs, fetched. True when something is waiting to download.
pub fn plan_smart(k: &mut Kept, playlist_songs: Vec<Track>, now: i64) -> bool {
    if !k.prefs.on("smart_on") {
        let keys: Vec<String> = k
            .downloads
            .iter()
            .filter(|e| !e.manual)
            .map(|e| e.key.clone())
            .chain(k.pending.iter().filter(|(_, m)| !m).map(|(p, _)| p.clone()))
            .collect();
        remove(k, &keys);
        return k.pending.iter().any(|(_, m)| *m);
    }
    let all = k.merged(None).tracks;
    let wanted = dl::smart_wanted(&all, playlist_songs, &rules(k), &k.plays, now);
    let quality = k.prefs.text("download_quality");
    let known: HashMap<String, i64> = k
        .downloads
        .iter()
        .map(|e| (e.key.clone(), e.size))
        .collect();
    let est: Vec<(String, i64)> = wanted
        .iter()
        .map(|t| {
            (
                t.key(),
                dl::estimate_bytes(t, &quality, known.get(&t.key()).copied()),
            )
        })
        .collect();
    let manual: i64 = k
        .downloads
        .iter()
        .filter(|e| e.manual)
        .map(|e| e.size)
        .sum();
    let chosen = dl::choose(&est, &k.prefs.text("smart_limit"), manual, &known);
    let stale: Vec<String> = k
        .downloads
        .iter()
        .filter(|e| !e.manual && !chosen.contains(&e.key))
        .map(|e| e.key.clone())
        .collect();
    remove(k, &stale);
    k.pending.retain(|(p, m)| *m || chosen.contains(p));
    for key in chosen {
        if !k.downloads.iter().any(|e| e.key == key) && !k.pending.iter().any(|(p, _)| *p == key) {
            k.pending.push((key, false));
        }
    }
    let _ = k.save_downloads();
    !k.pending.is_empty()
}

/// Why a download stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stopped {
    /// No connection, or the phone is nearly full: the rest wait.
    Wait(String),
    /// This song couldn't be fetched: it's skipped.
    Skip(String),
}

/// Where downloads go: 0.20.4's folder (`files/music` in the app's own external folder), or the app's own `files/music`.
pub fn folder(k: &Kept, external: Option<&Path>) -> PathBuf {
    external
        .map(|e| e.join("music"))
        .unwrap_or_else(|| k.files().join("music"))
}

/// Downloads one song into `dir`. `free`: the space left there, when known.
pub fn fetch(
    k: &Kept,
    phone: &dyn Phone,
    n: &Net<'_>,
    t: &Track,
    dir: &Path,
    free: Option<i64>,
    manual: bool,
) -> Result<Entry, Stopped> {
    let quality = k.prefs.text("download_quality");
    if let Some(f) = free {
        if f < dl::estimate_bytes(t, &quality, None) * 3 / 2 + KEEP_FREE {
            return Err(Stopped::Wait(crate::w("mu_phone_full")));
        }
    }
    let a = k
        .account(&t.source_id)
        .ok_or_else(|| Stopped::Skip("Its source was removed".into()))?;
    // the Downloads quality, not the streaming one
    let mut k2 = k.clone();
    k2.prefs
        .put("wifi_quality", music::prefs::Val::Text(quality.clone()));
    k2.prefs
        .put("mobile_quality", music::prefs::Val::Text(quality));
    k2.downloads.clear();
    let stream = sources::stream(&k2, phone, t, None)
        .ok_or_else(|| Stopped::Skip("It can't be downloaded".into()))?;
    std::fs::create_dir_all(dir).map_err(|_| Stopped::Wait(crate::w("mu_phone_full")))?;
    let safe = dl::safe_name(&t.key());
    let target = dir.join(&safe);
    let part = dir.join(format!("{safe}.part"));
    let (url, headers) = match stream {
        Stream::Url { url, headers, .. } => (url, headers),
        // a network folder's song: copied through the SMB client
        Stream::Smb(path) => {
            let c = crate::smb::client().ok_or_else(|| Stopped::Skip(crate::w("mu_smb_later")))?;
            let ad = crate::smb::address(a)
                .ok_or_else(|| Stopped::Skip(crate::w("mu_smb_bad_address")))?;
            if let Err(e) = c.download(a, &ad, &crate::smb::full_path(&ad, &path), &part) {
                let _ = std::fs::remove_file(&part);
                return Err(Stopped::Wait(e));
            }
            let size = std::fs::metadata(&part)
                .map(|m| m.len() as i64)
                .unwrap_or(0);
            std::fs::rename(&part, &target)
                .map_err(|_| Stopped::Wait(crate::w("mu_phone_full")))?;
            return Ok(Entry {
                key: t.key(),
                file: target.to_string_lossy().into_owned(),
                size,
                manual,
                at: phone.now(),
            });
        }
        _ => return Err(Stopped::Skip("It's already on this phone".into())),
    };
    if !(n.check)(&url) {
        return Err(Stopped::Skip(crate::w("mu_http_away")));
    }
    let mut h: Vec<(&'static str, String)> = vec![("User-Agent", AGENT.into())];
    for (key, v) in headers {
        let name: &'static str = match key.as_str() {
            "Authorization" => "Authorization",
            "X-Emby-Authorization" => "X-Emby-Authorization",
            "X-Emby-Token" => "X-Emby-Token",
            _ => continue,
        };
        h.push((name, v));
    }
    let mut file =
        std::fs::File::create(&part).map_err(|_| Stopped::Wait(crate::w("mu_phone_full")))?;
    let got = n.http.send(
        Request {
            method: "GET",
            url,
            headers: h,
            body: Body::Bytes(&[]),
            connect_timeout: AWAY_TIMEOUT,
        },
        Some(&mut file as &mut dyn Write),
    );
    drop(file);
    let fail = |s: Stopped| {
        let _ = std::fs::remove_file(&part);
        Err(s)
    };
    let r = match got {
        Ok(r) => r,
        Err(plenty_sync::http::NetError::Sink) => {
            return fail(Stopped::Wait(crate::w("mu_phone_full")))
        }
        Err(_) => return fail(Stopped::Wait(net::NetProblem::Unreachable.words())),
    };
    if (300..400).contains(&r.status) {
        return fail(Stopped::Skip(net::NetProblem::Moved.words()));
    }
    if !(200..300).contains(&r.status) {
        return fail(Stopped::Skip(net::NetProblem::Status(r.status).words()));
    }
    let size = std::fs::metadata(&part)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    if size < 1024 {
        return fail(Stopped::Skip("The file came back empty".into()));
    }
    std::fs::rename(&part, &target).map_err(|_| Stopped::Wait(crate::w("mu_phone_full")))?;
    Ok(Entry {
        key: t.key(),
        file: target.to_string_lossy().into_owned(),
        size,
        manual,
        at: phone.now(),
    })
}

/// The next song waiting, with whether it was asked for by hand (songs no longer in the library are dropped).
pub fn next(k: &mut Kept) -> Option<(Track, bool)> {
    while let Some((key, manual)) = k.pending.first().cloned() {
        if let Some(t) = k.track(&key).cloned() {
            return Some((t, manual));
        }
        k.pending.remove(0);
    }
    let _ = k.save_downloads();
    None
}

/// Keeps a finished download.
pub fn done(k: &mut Kept, e: Entry) {
    k.pending.retain(|(p, _)| *p != e.key);
    k.downloads.retain(|x| x.key != e.key);
    k.downloads.push(e);
    let _ = k.save_downloads();
}

/// Skips a song that couldn't be fetched.
pub fn skip(k: &mut Kept, key: &str) {
    k.pending.retain(|(p, _)| p != key);
    let _ = k.save_downloads();
}

/// The notification's words while downloading ("Downloading 3 of 12").
pub fn progress_words(done: usize, total: usize) -> String {
    crate::fill(
        "mu_downloading_n",
        &[&(done + 1).min(total).to_string(), &total.to_string()],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;

    #[test]
    fn chosen_playlists() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        k.accounts.push(music::model::Account {
            id: "s1".into(),
            kind: "subsonic".into(),
            name: "Home".into(),
            url: "http://nd".into(),
            enabled: true,
            ..Default::default()
        });
        let pl = |id: &str, name: &str| music::model::Playlist {
            source_id: "s1".into(),
            id: id.into(),
            name: name.into(),
            ..Default::default()
        };
        k.libraries.push(music::model::Snapshot {
            source_id: "s1".into(),
            at: 1,
            playlists: vec![pl("p1", "Road trip"), pl("p2", "Quiet")],
            ..Default::default()
        });
        // one chosen before from a server that's gone now
        k.prefs.put(
            "smart_playlists",
            music::prefs::Val::Set(["old|x".to_string(), "s1|p2".to_string()].into()),
        );
        let c = playlist_choices(&k);
        assert_eq!(c.len(), 2);
        let road = c.iter().find(|x| x.1 == "Road trip").unwrap();
        assert!(!road.2);
        assert!(c.iter().find(|x| x.1 == "Quiet").unwrap().2);
        choose_playlists(&mut k, &[("s1|p1".into(), true), ("s1|p2".into(), false)]).unwrap();
        let now = k.prefs.set("smart_playlists");
        assert!(now.contains("s1|p1") && now.contains("old|x") && !now.contains("s1|p2"));
        // smart downloads follows them
        let followed: Vec<String> = smart_playlists(&k).iter().map(|p| p.name.clone()).collect();
        assert_eq!(followed, vec!["Road trip".to_string()]);
        // and they're kept
        let again = Kept::load(dir.path(), &phone);
        assert!(again.prefs.set("smart_playlists").contains("s1|p1"));
    }

    #[test]
    fn by_hand_and_smart() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        assert_eq!(want(&mut k, &["s1|a".into(), "local|x".into()]), 1);
        assert_eq!(state_of(&k, "s1|a"), (false, true));
        done(
            &mut k,
            Entry {
                key: "s1|a".into(),
                file: "/nowhere".into(),
                size: 5,
                manual: true,
                at: 1,
            },
        );
        assert_eq!(state_of(&k, "s1|a"), (true, false));
        k.pending.push(("s1|b".into(), false));
        k.prefs.put("smart_on", music::prefs::Val::Bool(false));
        plan_smart(&mut k, vec![], 0);
        assert!(k.pending.is_empty());
        assert_eq!(k.downloads.len(), 1);
        forget_source(&mut k, "s1");
        assert!(k.downloads.is_empty());
        assert_eq!(progress_words(2, 12), "Downloading 3 of 12");
    }
}
