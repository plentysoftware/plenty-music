//! Your data (handover §9.3): Export everything as `plenty-music-YYYY-MM-DD-HHmm.json` (sources with their sign-ins
//! opened, settings with keys opened, finds and plays), readable both ways with 0.20.4; Import adds sources not
//! already here, checks every setting (never this phone's own, never a protected one turned on), adds finds, and
//! plays only into an empty log. Reset all settings leaves sources, downloads, finds and plays alone.

use std::collections::BTreeMap;

use music::export::{self, Bundle};
use music::listen;
use music::prefs::{self, Val};

use crate::keep::Kept;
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
}

impl Default for Ticks {
    fn default() -> Ticks {
        Ticks {
            sources: true,
            settings: true,
            finds: true,
            plays: true,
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
    (name, b.to_text())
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
    let add = listen::to_merge(&k.finds, &incoming, &[]);
    let finds = add.len();
    k.finds.extend(add);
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
}
