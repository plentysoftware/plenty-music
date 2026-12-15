//! Listen (handover §5.7, §8.5): asks the chosen song finder about a clip (Shazam with our own fingerprint, or AudD and
//! ACRCloud with the person's own key and the clip), checks the library first, keeps the find (when Keep a list of
//! finds is on), and with no internet keeps the clip to name later. The microphone itself is the shell's.

use std::sync::Arc;

use music::listen::{self, Found};
use music::matching::{Index, Level, Wanted};
use plenty_sync::http::Http;

use crate::keep::{Binned, Kept};
use crate::net::{self, NetProblem};
use crate::phone::{self, Phone};
use crate::w;

/// How a try ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Named.
    Found(Box<Found>),
    /// Not known.
    NoMatch,
    /// No connection (the clip may wait).
    NoInternet,
    /// Something else, in words.
    Problem(String),
}

/// The moments Listen asks (seconds of sound).
pub const ASK_AT: [u32; 3] = [4, 8, 12];

/// Asks the chosen song finder about 16 kHz mono sound.
pub fn recognise(
    k: &Kept,
    phone: &dyn Phone,
    http: &Arc<dyn Http>,
    check: &dyn Fn(&str) -> bool,
    pcm: &[i16],
) -> Outcome {
    let finder = k.prefs.text("recognizer");
    let answer = match finder.as_str() {
        "audd" => {
            let token = k.secret(phone, "audd_token");
            let body = listen::multipart(
                "plentyaudd",
                &[("api_token", &token), ("return", "apple_music,spotify")],
                "file",
                "listen.wav",
                "audio/wav",
                &listen::wav(pcm),
            );
            net::post(
                http,
                "https://api.audd.io/",
                &[],
                &body,
                "multipart/form-data; boundary=plentyaudd",
                check,
            )
            .map(|v| listen::audd_answer(&v))
        }
        "acrcloud" => {
            let (host, key, secret) = (
                k.prefs.text("acr_host"),
                k.secret(phone, "acr_key"),
                k.secret(phone, "acr_secret"),
            );
            if host.is_empty() || key.is_empty() || secret.is_empty() {
                return Outcome::Problem(
                    "Add your ACRCloud host, key and secret in Listen settings".into(),
                );
            }
            let wav = listen::wav(pcm);
            let ts = (phone.now() / 1000).to_string();
            let sig = listen::acr_signature(&key, &secret, phone.now() / 1000);
            let size = wav.len().to_string();
            let fields = [
                ("access_key", key.as_str()),
                ("sample_bytes", size.as_str()),
                ("timestamp", ts.as_str()),
                ("signature", sig.as_str()),
                ("data_type", "audio"),
                ("signature_version", "1"),
            ];
            let body = listen::multipart(
                "plentyacr",
                &fields,
                "sample",
                "listen.wav",
                "audio/wav",
                &wav,
            );
            net::post(
                http,
                &listen::acr_url(&host),
                &[],
                &body,
                "multipart/form-data; boundary=plentyacr",
                check,
            )
            .map(|v| listen::acr_answer(&v))
        }
        _ => {
            let now = phone.now();
            let tz = listen::TIMEZONES
                .get((now as usize / 1000) % listen::TIMEZONES.len())
                .copied()
                .unwrap_or("Europe/London");
            let body = listen::shazam_body(&music::fingerprint::uri(pcm), pcm.len(), now, tz);
            let (a, b) = (
                phone::uuid(phone),
                phone::uuid(phone).chars().rev().collect::<String>(),
            );
            let headers = vec![("Content-Language".to_string(), "en_US".to_string())];
            net::post(
                http,
                &listen::shazam_url(&a, &b),
                &headers,
                body.to_string().as_bytes(),
                "application/json",
                check,
            )
            .map(|v| Ok(listen::shazam_answer(&v)))
        }
    };
    match answer {
        Ok(Ok(Some(mut f))) => {
            f.at = phone.now();
            Outcome::Found(Box::new(with_library(k, f)))
        }
        Ok(Ok(None)) => Outcome::NoMatch,
        Ok(Err(words)) => Outcome::Problem(words),
        Err(NetProblem::Unreachable) => Outcome::NoInternet,
        Err(e) => Outcome::Problem(e.words()),
    }
}

/// Looks for the find in the library (ISRC, then title and artist): only a close match counts.
pub fn with_library(k: &Kept, mut f: Found) -> Found {
    let m = k.merged(None);
    let idx = Index::new(&m.tracks);
    let r = idx.find(&Wanted {
        title: f.title.clone(),
        artist: f.artist.clone(),
        album: f.album.clone(),
        duration_ms: f.duration_ms,
        isrc: f.isrc.clone(),
        mbid: String::new(),
    });
    if matches!(r.level, Level::Exact | Level::Close) {
        f.library_key = r.track.and_then(|i| idx.track(i)).map(|t| t.key());
    }
    f
}

/// Keeps a find (when Keep a list of finds is on).
pub fn keep(k: &mut Kept, f: Found) -> Result<(), String> {
    if !k.prefs.on("listen_history") {
        return Ok(());
    }
    listen::add(&mut k.finds, f);
    k.save_finds().map_err(|e| e.0)
}

/// Keeps a clip to name once there's a connection (`listen_offline/<ms>.wav`), when Save with no internet is on.
pub fn wait(k: &Kept, phone: &dyn Phone, pcm: &[i16]) -> Result<bool, String> {
    if !k.prefs.on("listen_offline") {
        return Ok(false);
    }
    let dir = k.waiting_dir();
    std::fs::create_dir_all(&dir).map_err(|_| "The clip couldn't be kept".to_string())?;
    std::fs::write(dir.join(format!("{}.wav", phone.now())), listen::wav(pcm))
        .map_err(|_| "The clip couldn't be kept".to_string())?;
    Ok(true)
}

/// The clips waiting: (when, path), oldest first.
pub fn waiting(k: &Kept) -> Vec<(i64, std::path::PathBuf)> {
    let mut v: Vec<(i64, std::path::PathBuf)> = std::fs::read_dir(k.waiting_dir())
        .map(|d| {
            d.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    name.strip_suffix(".wav")
                        .and_then(|n| n.parse().ok())
                        .map(|at| (at, e.path()))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Names the waiting clips (how many were found); stops at the first connection problem.
pub fn retry(
    k: &mut Kept,
    phone: &dyn Phone,
    http: &Arc<dyn Http>,
    check: &dyn Fn(&str) -> bool,
) -> usize {
    let mut n = 0;
    for (at, path) in waiting(k) {
        let pcm = std::fs::read(&path)
            .map(|b| listen::wav_samples(&b))
            .unwrap_or_default();
        if pcm.is_empty() {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        match recognise(k, phone, http, check, &pcm) {
            Outcome::Found(mut f) => {
                f.at = at;
                let _ = keep(k, *f);
                let _ = std::fs::remove_file(&path);
                n += 1;
            }
            Outcome::NoMatch => {
                let _ = std::fs::remove_file(&path);
            }
            _ => break,
        }
    }
    n
}

/// Removes finds to the bin (Undo puts them back), and off Plenty Connect at its next round.
pub fn remove(k: &mut Kept, keys: &[String], now: i64) -> Result<(), String> {
    let gone: Vec<Found> = k
        .finds
        .iter()
        .filter(|f| keys.contains(&f.key()))
        .cloned()
        .collect();
    k.finds.retain(|f| !keys.contains(&f.key()));
    for f in gone {
        k.removed.push(f.key());
        k.to_bin(Binned {
            id: format!("find:{}", f.key()),
            kind: "music_find".into(),
            title: f.title.clone(),
            line: f.artist.clone(),
            at: now,
            data: serde_json::Value::Object(f.to_json()),
        });
    }
    k.save_finds().map_err(|e| e.0)?;
    k.save_state().map_err(|e| e.0)
}

/// Puts a find back from the bin.
pub fn restore(k: &mut Kept, bin_id: &str) -> Result<bool, String> {
    let Some(b) = k
        .bin
        .iter()
        .find(|b| b.id == bin_id && b.kind == "music_find")
        .cloned()
    else {
        return Ok(false);
    };
    let Some(o) = b.data.as_object() else {
        return Ok(false);
    };
    let f = Found::from_json(o);
    k.removed.retain(|r| *r != f.key());
    listen::add(&mut k.finds, f);
    k.bin.retain(|x| x.id != bin_id);
    k.save_finds().map_err(|e| e.0)?;
    k.save_state().map_err(|e| e.0)?;
    Ok(true)
}

/// The note under the button: Shazam's fingerprint, or the clip going to AudD or ACRCloud.
pub fn note(k: &Kept) -> String {
    match k.prefs.text("recognizer").as_str() {
        "audd" => crate::fill("mu_listen_note_clip", &["AudD"]),
        "acrcloud" => crate::fill("mu_listen_note_clip", &["ACRCloud"]),
        _ => w("mu_listen_note"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{any, FakeHttp, FakePhone};

    #[test]
    fn shazam_names_it_and_its_kept() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        let http: Arc<dyn Http> = FakeHttp::with(&[(
            "amp.shazam.com/discovery/v5",
            200,
            r#"{"matches":[{}],"track":{"title":"Golden Hour","subtitle":"Mira Vale"}}"#,
        )]);
        let pcm: Vec<i16> = (0..64_000).map(|i| ((i * 31) % 4000) as i16).collect();
        let Outcome::Found(f) = recognise(&k, &phone, &http, &any, &pcm) else {
            panic!()
        };
        assert_eq!(f.title, "Golden Hour");
        assert_eq!(f.by, "Shazam");
        keep(&mut k, (*f).clone()).unwrap();
        assert_eq!(Kept::load(dir.path(), &phone).finds.len(), 1);
        remove(&mut k, &[f.key()], phone.now()).unwrap();
        assert!(k.finds.is_empty() && k.removed.len() == 1 && k.bin.len() == 1);
        assert!(restore(&mut k, &format!("find:{}", f.key())).unwrap());
        assert_eq!(k.finds.len(), 1);
        assert!(k.removed.is_empty());
    }

    #[test]
    fn no_internet_waits() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        let http: Arc<dyn Http> = FakeHttp::with(&[]);
        assert_eq!(
            recognise(&k, &phone, &http, &any, &[0; 100]),
            Outcome::NoInternet
        );
        assert!(wait(&k, &phone, &[1, 2, 3]).unwrap());
        assert_eq!(waiting(&k).len(), 1);
        assert_eq!(retry(&mut k, &phone, &http, &any), 0);
        assert_eq!(waiting(&k).len(), 1, "kept for next time");
    }
}
