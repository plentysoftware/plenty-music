//! Sync with another device (0.20.4's `MusicPhoneSync`, handover §9.4), through Plenty Core's runner, as the other
//! released apps do: the music sources (with their sign-ins: a pairing is locked end to end; "On this phone" never
//! goes; the same server and user on both phones is one source) and the pins, in 0.20.4's records, so a phone still
//! on 0.20.4 keeps syncing. Settings ride in the locked backup and Transfer for now (Plenty Core has no settings
//! file record yet).

use std::sync::{Mutex, MutexGuard};

use music::devices::{self as rules, PINS, PINS_ID, SOURCES};
use plenty_sync::phone::core::{Records, Store as SyncStore};
use serde_json::{Map, Value};

use crate::keep::Kept;
use crate::phone::Phone;

/// The app's name for the runner.
pub const APP: &str = "music";
/// The background job.
pub const JOB: &str = "music_other_sync";

/// Music's records as the runner sees them.
pub struct MusicRecords<'a> {
    kept: &'a Mutex<Kept>,
    phone: &'a (dyn Phone + Sync),
    changed: Mutex<bool>,
}

impl<'a> MusicRecords<'a> {
    /// The records.
    pub fn new(kept: &'a Mutex<Kept>, phone: &'a (dyn Phone + Sync)) -> MusicRecords<'a> {
        MusicRecords {
            kept,
            phone,
            changed: Mutex::new(false),
        }
    }

    fn k(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn mark(&self) {
        *self.changed.lock().unwrap_or_else(|e| e.into_inner()) = true;
    }

    /// Whether anything here changed.
    pub fn did_change(&self) -> bool {
        *self.changed.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl SyncStore for MusicRecords<'_> {
    fn records(&self, collection: &str) -> Result<Records, String> {
        let k = self.k();
        Ok(match collection {
            SOURCES => k
                .accounts
                .iter()
                .filter(|a| a.kind != "local")
                .map(|a| (a.id.clone(), rules::source_data(a)))
                .collect(),
            PINS => vec![(PINS_ID.to_string(), rules::pins_record(&k.pins))],
            _ => Vec::new(),
        })
    }

    fn include(&self, collection: &str, local: &str, _data: &Map<String, Value>) -> bool {
        collection != SOURCES || self.k().account(local).is_some_and(|a| a.kind != "local")
    }

    fn shared_id_of(
        &self,
        collection: &str,
        local: &str,
        _data: &Map<String, Value>,
    ) -> Option<String> {
        let _ = local;
        (collection == PINS).then(|| PINS_ID.to_string())
    }

    fn write(
        &self,
        collection: &str,
        local: Option<&str>,
        data: &Map<String, Value>,
    ) -> Result<Option<String>, String> {
        let mut k = self.k();
        match collection {
            SOURCES => {
                let here_id = local
                    .filter(|id| k.account(id).is_some())
                    .unwrap_or("")
                    .to_string();
                let Some(incoming) = rules::source_from(data, &here_id) else {
                    return Ok(None);
                };
                // this phone's copy: the same id, or the same server and user
                let here = k
                    .accounts
                    .iter()
                    .position(|a| !here_id.is_empty() && a.id == here_id)
                    .or_else(|| {
                        k.accounts
                            .iter()
                            .position(|a| a.kind != "local" && rules::same_source(a, &incoming))
                    });
                let id = match here.and_then(|i| k.accounts.get(i)) {
                    Some(a) => a.id.clone(),
                    None if !incoming.id.trim().is_empty() && k.account(&incoming.id).is_none() => {
                        incoming.id.clone()
                    }
                    None => crate::phone::uuid(self.phone),
                };
                let merged =
                    rules::merge_source(incoming, here.and_then(|i| k.accounts.get(i)), id.clone());
                match here.and_then(|i| k.accounts.get_mut(i)) {
                    Some(slot) => *slot = merged,
                    None => k.accounts.push(merged),
                }
                k.save_accounts(self.phone).map_err(|p| p.0)?;
                self.mark();
                Ok(Some(id))
            }
            PINS => {
                let Some(pins) = rules::pins_from_record(data) else {
                    return Ok(None);
                };
                k.pins = pins;
                k.save_state().map_err(|p| p.0)?;
                self.mark();
                Ok(Some(PINS_ID.to_string()))
            }
            _ => Ok(None),
        }
    }

    fn delete(&self, collection: &str, local: &str) -> Result<(), String> {
        if collection != SOURCES {
            return Ok(());
        }
        let mut k = self.k();
        let before = k.accounts.len();
        k.accounts.retain(|a| a.id != local || a.kind == "local");
        if k.accounts.len() != before {
            k.save_accounts(self.phone).map_err(|p| p.0)?;
            self.mark();
        }
        Ok(())
    }
}

/// One run with the paired phones (and the folder, if one is chosen).
#[allow(clippy::too_many_arguments)]
pub fn run<'f>(
    phone: &(dyn Phone + Sync),
    kept: &Mutex<Kept>,
    keep: &plenty_sync::phone::keep::Keep,
    nearby: &dyn plenty_sync::phone::runner::Nearby,
    open_folder: &dyn Fn(&str) -> Option<Box<dyn plenty_sync::phone::folder::Folder + 'f>>,
    backup_password: &dyn Fn() -> Option<String>,
    name: &str,
    listen_ms: i64,
    manual: bool,
) -> plenty_sync::phone::runner::Ran {
    use plenty_sync::phone::runner::{self, App};
    let now = phone.now();
    let store = MusicRecords::new(kept, phone);
    let app = App {
        app: APP,
        name,
        collections: vec![SOURCES.to_string(), PINS.to_string()],
        store: &store,
        phone: true,
        // folder sync stays off: what it would carry holds sign-ins (Music's rule)
        folder: false,
        files: false,
    };
    let clock = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(now))
            .unwrap_or(now)
    };
    let ran = runner::run(
        keep,
        &app,
        nearby,
        open_folder,
        backup_password,
        listen_ms,
        manual,
        &clock,
    );
    phone.log(&format!("other sync: {} changed", ran.changed));
    ran
}

/// The next background run with the paired phones, at the next whole interval on the clock (so paired phones meet).
pub fn delay_ms(
    phone: &dyn Phone,
    keep: &plenty_sync::phone::keep::Keep,
    minutes: i64,
) -> Option<i64> {
    keep.is_set_up(phone.now())
        .then(|| plenty_sync::phone::runner::delay_to_slot(phone.now(), minutes.max(15)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use music::model::Account;

    struct P;
    impl Phone for P {
        fn now(&self) -> i64 {
            1_000
        }
        fn seed(&self) -> Vec<u8> {
            vec![7; 16]
        }
        fn app_dir(&self) -> Option<std::path::PathBuf> {
            None
        }
    }

    #[test]
    fn sources_go_but_this_phone_never_and_the_same_server_is_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::load(dir.path(), &P);
        k.accounts = vec![
            Account {
                id: "a".into(),
                kind: "jellyfin".into(),
                url: "http://jf:8096".into(),
                user: "dec".into(),
                token: "t".into(),
                name: "Home".into(),
                ..Account::default()
            },
            Account {
                id: "local".into(),
                kind: "local".into(),
                ..Account::default()
            },
        ];
        let m = Mutex::new(k);
        let r = MusicRecords::new(&m, &P);
        let recs = r.records(SOURCES).unwrap();
        assert_eq!(recs.len(), 1);
        assert!(!r.include(SOURCES, "local", &Map::new()));
        // the same server and user from the other phone, under its own id, keeps this phone's id and token
        let mut other = recs[0].1.clone();
        other.insert("id".into(), Value::String("zz".into()));
        other.insert("token".into(), Value::String(String::new()));
        other.insert("url".into(), Value::String("http://JF:8096/".into()));
        let id = r.write(SOURCES, None, &other).unwrap();
        assert_eq!(id.as_deref(), Some("a"));
        let k = m.lock().unwrap();
        assert_eq!(k.accounts.len(), 2);
        assert_eq!(k.account("a").unwrap().token, "t");
        drop(k);
        assert!(r.did_change());
        assert_eq!(r.records(PINS).unwrap()[0].0, PINS_ID);
    }
}
