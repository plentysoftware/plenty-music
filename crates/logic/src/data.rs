//! Your data (handover §9.3): Export everything as `plenty-music-YYYY-MM-DD-HHmm.json` (sources with their sign-ins
//! opened, settings with keys opened, finds and plays), readable both ways with 0.20.4; Import adds sources not
//! already here, checks every setting (never this phone's own, never a protected one turned on), adds finds, and
//! plays only into an empty log. Reset all settings leaves sources, downloads, finds and plays alone.

use std::collections::BTreeMap;

use music::export::{self, Bundle};
use music::listen::{self, Found};
use music::prefs::{self, Val};
use serde_json::Value;

use crate::keep::{Binned, Kept, BIN_DAYS};
use crate::phone::{self, Phone};
use crate::{count, fill};

/// What to put in the file (Choose what to export).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticks {
    /// Sources and sign-ins.
    pub sources: bool,
    /// Settings, pins and each speaker's sound.
    pub settings: bool,
    /// Listen finds.
    pub finds: bool,
    /// Plays.
    pub plays: bool,
    /// The recycle bin (as `bin`, which 0.20.4 and older builds pass over).
    pub bin: bool,
}

impl Default for Ticks {
    fn default() -> Ticks {
        Ticks {
            sources: true,
            settings: true,
            finds: true,
            plays: true,
            bin: true,
        }
    }
}

/// The file (its name and text). It holds sign-ins: the screen warns and offers a password first.
pub fn export(k: &Kept, phone: &dyn Phone, t: Ticks) -> (String, String) {
    let mut settings: BTreeMap<String, Val> = BTreeMap::new();
    if t.settings {
        settings.extend(k.prefs.0.clone());
        settings.insert("pins".into(), Val::Text(prefs::pins_text(&k.pins)));
        for key in k.secrets.keys() {
            let open = k.secret(phone, key);
            if !open.is_empty() {
                settings.insert(key.clone(), Val::Text(open));
            }
        }
    }
    let b = Bundle {
        accounts: if t.sources {
            k.accounts
                .iter()
                .filter(|a| a.kind != "local")
                .cloned()
                .collect()
        } else {
            vec![]
        },
        settings: export::settings_for_export(&settings),
        finds: if t.finds { k.finds.clone() } else { vec![] },
        plays: if t.plays { k.plays.clone() } else { vec![] },
    };
    let name = jiff::Timestamp::from_millisecond(phone.now())
        .map(|ts| {
            let z = ts.to_zoned(phone::tz(phone));
            export::file_name(z.year(), z.month(), z.day(), z.hour(), z.minute())
        })
        .unwrap_or_else(|_| "plenty-music.json".into());
    let mut text = b.to_text();
    if t.bin && !k.bin.is_empty() {
        if let Some(Value::Object(mut o)) = music::json::parse(&text) {
            let bin = k.bin.iter().map(Binned::to_json).collect();
            o.insert("bin".into(), Value::Array(bin));
            text = music::json::text(&Value::Object(o));
        }
    }
    (name, text)
}

/// Brings a file in: the words saying what was added, or why it couldn't.
pub fn import(k: &mut Kept, phone: &dyn Phone, bytes: &[u8]) -> Result<String, String> {
    let b = Bundle::from_bytes(bytes)?;
    let plan = export::plan(&b, &k.accounts, || phone::uuid(phone));
    let added = plan.accounts.len();
    for a in plan.accounts {
        let local = k
            .accounts
            .iter()
            .position(|x| x.kind == "local")
            .unwrap_or(k.accounts.len());
        k.accounts.insert(local, a);
    }
    for (key, v) in plan.settings {
        if prefs::SECRETS.contains(&key.as_str()) {
            if let Some(t) = v.as_text() {
                k.set_secret(phone, &key, t);
            }
        } else if key == "pins" {
            if let Some(t) = v.as_text() {
                k.pins = prefs::pins_from(t);
            }
        } else {
            k.prefs.put(&key, v);
        }
    }
    let incoming: Vec<_> = b
        .finds
        .into_iter()
        .filter(|f| !f.title.trim().is_empty())
        .take(500)
        .collect();
    // a find waiting in this phone's bin stays there
    let in_bin: Vec<String> = k
        .bin
        .iter()
        .filter(|b| b.kind == FIND_KIND)
        .filter_map(|b| b.data.as_object())
        .map(|o| Found::from_json(o).key())
        .collect();
    let add = listen::to_merge(&k.finds, &incoming, &in_bin);
    let finds = add.len();
    k.finds.extend(add);
    bin_back(k, bytes, phone.now());
    let plays = if k.plays.is_empty() && !b.plays.is_empty() {
        k.plays = b.plays;
        k.save_plays().map_err(|e| e.0)?;
        k.plays.len()
    } else {
        0
    };
    k.save_accounts(phone).map_err(|e| e.0)?;
    k.save_finds().map_err(|e| e.0)?;
    k.save_state().map_err(|e| e.0)?;
    Ok(fill(
        "mu_import_added",
        &[
            &count("mu_sources_n", added as i64),
            &count("mu_finds_n", finds as i64),
            &count("mu_plays_n", plays as i64),
        ],
    ))
}

/// The bin's kind for a song find.
const FIND_KIND: &str = "music_find";

/// Puts a file's bin entries back in the bin with the time each was deleted, leaving out ones already here (in the
/// bin, or a find or playlist that's here) and ones that have waited 30 days. A binned thing never comes back as a
/// live one. Gives back how many went in.
fn bin_back(k: &mut Kept, bytes: &[u8], now: i64) -> usize {
    let Some(v) = std::str::from_utf8(bytes).ok().and_then(music::json::parse) else {
        return 0;
    };
    let Some(o) = v.as_object() else {
        return 0;
    };
    let mut added = 0;
    for b in music::json::objs(o, "bin").map(Binned::from_json) {
        let here = match b.kind.as_str() {
            FIND_KIND => k.finds.iter().any(|f| format!("find:{}", f.key()) == b.id),
            crate::playlists::BIN_KIND => k.libraries.iter().any(|l| {
                l.playlists
                    .iter()
                    .any(|p| format!("playlist:{}", p.key()) == b.id)
            }),
            _ => true,
        };
        if here
            || b.id.is_empty()
            || now - b.at >= BIN_DAYS * 86_400_000
            || k.bin.iter().any(|x| x.id == b.id)
        {
            continue;
        }
        k.bin.push(b);
        added += 1;
    }
    k.bin.sort_by_key(|b| std::cmp::Reverse(b.at));
    added
}

/// Reset all settings: Music's settings, pins and recent searches back to how they started (sources, downloads,
/// finds, plays and this phone's state stay).
pub fn reset(k: &mut Kept) -> Result<(), String> {
    k.prefs.0.clear();
    k.pins.clear();
    k.searches.clear();
    k.save_state().map_err(|e| e.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;
    use music::model::Account;

    #[test]
    fn export_then_import_on_another_phone() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        k.accounts.insert(
            0,
            Account {
                id: "j".into(),
                kind: "jellyfin".into(),
                name: "Home".into(),
                url: "http://h".into(),
                user: "d".into(),
                token: "tok".into(),
                enabled: true,
                ..Account::default()
            },
        );
        k.prefs.put("crossfade", Val::Int(4));
        k.prefs.put("carry_on", Val::Bool(true));
        k.phone_only
            .insert("downloaded_only".into(), Val::Bool(true));
        k.set_secret(&phone, "audd_token", "key1");
        k.plays.push(music::plays::Play {
            key: "j|1".into(),
            title: "T".into(),
            artist: "".into(),
            album: "".into(),
            at: 1,
            ms: 20_000,
            cover: None,
            source_id: "j".into(),
        });
        let (name, text) = export(&k, &phone, Ticks::default());
        assert!(name.starts_with("plenty-music-") && name.ends_with(".json"));
        assert!(
            text.contains("\"token\":\"tok\""),
            "sign-ins go open, so they work on the new phone"
        );
        assert!(text.contains("\"audd_token\":\"String:key1\""));
        assert!(
            !text.contains("downloaded_only"),
            "this phone's own never goes"
        );
        let dir2 = tempfile::tempdir().unwrap();
        let phone2 = FakePhone::new(dir2.path());
        let mut k2 = Kept::load(dir2.path(), &phone2);
        let words = import(&mut k2, &phone2, text.as_bytes()).unwrap();
        assert_eq!(
            words,
            "Added 1 source, your settings, 0 song finds and 1 play"
        );
        assert_eq!(k2.prefs.int("crossfade"), 4);
        assert!(
            k2.prefs.on("carry_on"),
            "it was on by default; a file can't turn it on, only leave it"
        );
        assert_eq!(k2.secret(&phone2, "audd_token"), "key1");
        assert_eq!(k2.account("j").unwrap().token, "tok");
        assert!(!k2.offline());
        assert!(import(&mut k2, &phone2, b"#EXTM3U").is_err());
    }

    #[test]
    fn the_bin_goes_in_the_backup_and_comes_back_to_the_bin() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let now = phone.now();
        let mut k = Kept::load(dir.path(), &phone);
        let find = |title: &str, at: i64| Found {
            title: title.into(),
            artist: "Mira Vale".into(),
            at,
            by: "Shazam".into(),
            ..Found::default()
        };
        k.finds.push(find("Kept", now - 7_200_000));
        let gone = find("Binned", now - 3_600_000);
        k.finds.push(gone.clone());
        crate::listen::remove(&mut k, &[gone.key()], now - 1000).unwrap();
        assert_eq!(k.bin.len(), 1);
        let id = k.bin[0].id.clone();
        // one that has waited 30 days doesn't come back
        k.bin.push(Binned {
            id: "find:old".into(),
            at: now - BIN_DAYS * 86_400_000,
            ..k.bin[0].clone()
        });
        let (_, text) = export(&k, &phone, Ticks::default());
        let dir2 = tempfile::tempdir().unwrap();
        let phone2 = FakePhone::new(dir2.path());
        let mut k2 = Kept::load(dir2.path(), &phone2);
        import(&mut k2, &phone2, text.as_bytes()).unwrap();
        assert_eq!(
            k2.finds.len(),
            1,
            "the live one is live, the binned one isn't"
        );
        assert_eq!(k2.finds[0].title, "Kept");
        let k2 = Kept::load(dir2.path(), &phone2);
        assert_eq!(k2.bin.len(), 1, "it's back in the bin");
        assert_eq!(k2.bin[0].id, id);
        assert_eq!(k2.bin[0].at, now - 1000, "with the same time");
        // again: nothing new
        let mut k2 = k2;
        import(&mut k2, &phone2, text.as_bytes()).unwrap();
        assert_eq!(k2.bin.len(), 1);
        assert_eq!(k2.finds.len(), 1);
        // and it comes back from the bin
        assert!(crate::listen::restore(&mut k2, &id).unwrap());
        assert_eq!(k2.finds.len(), 2);
    }
}
