//! What's kept. 0.20.4's own files stay where they are, in their shapes (`files/accounts.json`, `library/<id>.json`,
//! `downloads.json`, `downloads_pending.txt`, `plays.jsonl`, `listen_history.json`, `listen_sent.txt`,
//! `listen_removed.txt`, `listen_offline/`, `queue.json`): the engine reads and writes them byte for byte, so nothing
//! downloads again and the files stay readable by 0.20.4. Sign-ins stay locked with 0.20.4's own Keystore key
//! (`plenty_music_secrets`, `ks1:`). What 0.20.4 kept in Android's preferences (the settings, pins, each speaker's
//! sound, this phone's own state, the keys) moves to `files/rust/music-app.json`, with the recycle bin and recent
//! searches. Everything is loaded once and kept in memory; each change writes only its own file.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use music::downloads::{self, Entry};
use music::export::{typed, untyped};
use music::json::{self, Obj, Out};
use music::listen::{self, Found};
use music::model::{self, Account, Snapshot};
use music::plays::{self, Play};
use music::prefs::{self, Pin, Prefs, Val};
use music::queue::Saved;
use music::takeover::{is_locked, locked_text, sealed_bytes, KEYSTORE_ALIAS};
use serde_json::{json, Value};

use crate::phone::Phone;

/// The app's own file, beside 0.20.4's.
pub const STATE_FILE: &str = "music-app.json";
/// Bin entries last this long.
pub const BIN_DAYS: i64 = 30;

/// Something that stopped keeping, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem(pub String);

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<std::io::Error> for Problem {
    fn from(_: std::io::Error) -> Problem {
        Problem("The phone's storage couldn't be written. Is it full?".into())
    }
}

/// Something in the recycle bin.
#[derive(Debug, Clone, PartialEq)]
pub struct Binned {
    /// Its id in the bin.
    pub id: String,
    /// `music_find` or `music_playlist`.
    pub kind: String,
    /// What the bin shows.
    pub title: String,
    /// The line under it.
    pub line: String,
    /// When it was deleted.
    pub at: i64,
    /// What's needed to put it back (a find; a playlist's name, server and song keys in order).
    pub data: Value,
}

impl Binned {
    /// From what `music-app.json` (and a backup's `bin`) keeps.
    pub fn from_json(b: &Obj) -> Binned {
        Binned {
            id: json::s(b, "id"),
            kind: json::s(b, "kind"),
            title: json::s(b, "title"),
            line: json::s(b, "line"),
            at: json::i(b, "at"),
            data: b.get("data").cloned().unwrap_or(Value::Null),
        }
    }

    /// As `music-app.json` (and a backup's `bin`) keeps it.
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "kind": self.kind, "title": self.title, "line": self.line, "at": self.at, "data": self.data})
    }
}

/// Everything kept, in memory.
#[derive(Debug, Clone, Default)]
pub struct Kept {
    files: PathBuf,
    /// Music's settings (with their defaults behind them).
    pub prefs: Prefs,
    /// This phone's own settings (offline mode, the speakers met).
    pub phone_only: BTreeMap<String, Val>,
    /// Keys and tokens, locked (`ks1:`), or plain where the Keystore couldn't lock them.
    pub secrets: BTreeMap<String, String>,
    /// This phone's state (refresh times, problems, skipped types, Carry on's id, the widget's key, the features).
    pub state: BTreeMap<String, Val>,
    /// The pins.
    pub pins: Vec<Pin>,
    /// Recent searches (this phone's own).
    pub searches: Vec<String>,
    /// The bin.
    pub bin: Vec<Binned>,
    /// 0.20.4's settings were taken over.
    pub taken_over: bool,
    /// First open was done.
    pub opened: bool,
    /// The bin has been explained.
    pub bin_explained: bool,
    /// The sources, sign-ins open.
    pub accounts: Vec<Account>,
    /// Each source's library.
    pub libraries: Vec<Snapshot>,
    /// Downloaded songs.
    pub downloads: Vec<Entry>,
    /// Downloads to come: (key, by hand).
    pub pending: Vec<(String, bool)>,
    /// The play log.
    pub plays: Vec<Play>,
    /// Listen's finds.
    pub finds: Vec<Found>,
    /// Finds Plenty Connect has.
    pub sent: Vec<String>,
    /// Finds taken off here, still to take off the server.
    pub removed: Vec<String>,
    /// The queue as last kept.
    pub queue: Option<Saved>,
}

fn read(p: &Path) -> Option<String> {
    let meta = fs::metadata(p).ok()?;
    if meta.len() > music::takeover::MAX_FILE {
        return None;
    }
    fs::read(p)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Writes a file whole: to a `.tmp` first, then moved over the old one (as 0.20.4).
pub fn write_atomic(p: &Path, text: &str) -> Result<(), Problem> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    let tmp = p.with_extension(format!(
        "{}.tmp",
        p.extension().and_then(|e| e.to_str()).unwrap_or("")
    ));
    fs::write(&tmp, text)?;
    fs::rename(&tmp, p)?;
    Ok(())
}

fn vals_json(m: &BTreeMap<String, Val>) -> Value {
    Value::Object(
        m.iter()
            .map(|(k, v)| (k.clone(), Value::String(typed(v))))
            .collect(),
    )
}

fn vals_from(o: Option<&Obj>) -> BTreeMap<String, Val> {
    o.map(|o| {
        o.iter()
            .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), untyped(s))))
            .collect()
    })
    .unwrap_or_default()
}

/// Opens a locked value with the phone's Keystore (a plain one comes back as it is; "" if it can't be opened).
pub fn open_secret(phone: &dyn Phone, v: &str) -> String {
    if !is_locked(v) {
        return v.to_string();
    }
    sealed_bytes(v)
        .and_then(|b| phone.open_sealed(KEYSTORE_ALIAS, &b))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

/// Locks a value with the phone's Keystore, in 0.20.4's format (kept as it is if the Keystore can't be used, as 0.20.4).
pub fn lock_secret(phone: &dyn Phone, v: &str) -> String {
    if v.is_empty() || is_locked(v) {
        return v.to_string();
    }
    phone
        .seal(KEYSTORE_ALIAS, v.as_bytes())
        .map(|s| locked_text(&s))
        .unwrap_or_else(|| v.to_string())
}

impl Kept {
    /// Where 0.20.4's files are (`<app>/files`).
    pub fn files(&self) -> &Path {
        &self.files
    }

    /// Loads everything from the app's folder (`files` inside it), sign-ins opened.
    pub fn load(app_dir: &Path, phone: &dyn Phone) -> Kept {
        let files = app_dir.join("files");
        let mut k = Kept {
            files: files.clone(),
            ..Kept::default()
        };
        if let Some(v) = read(&files.join("rust").join(STATE_FILE)).and_then(|t| json::parse(&t)) {
            if let Some(o) = v.as_object() {
                k.prefs = Prefs(vals_from(json::o(o, "settings")));
                k.phone_only = vals_from(json::o(o, "phoneOnly"));
                k.state = vals_from(json::o(o, "state"));
                k.secrets = json::o(o, "secrets")
                    .map(|s| {
                        s.iter()
                            .filter_map(|(a, b)| b.as_str().map(|x| (a.clone(), x.to_string())))
                            .collect()
                    })
                    .unwrap_or_default();
                k.pins = o
                    .get("pins")
                    .map(|p| prefs::pins_from(&json::text(p)))
                    .unwrap_or_default();
                k.searches = json::strings(o, "recentSearches");
                k.taken_over = json::b(o, "takenOver");
                k.opened = json::b(o, "opened");
                k.bin_explained = json::b(o, "binExplained");
                k.bin = json::objs(o, "bin").map(Binned::from_json).collect();
            }
        }
        if let Some(t) = read(&files.join("accounts.json")) {
            k.accounts = model::accounts_from(&t)
                .into_iter()
                .map(|mut a| {
                    a.token = open_secret(phone, &a.token);
                    a.password = open_secret(phone, &a.password);
                    a
                })
                .collect();
        }
        if !k.accounts.iter().any(|a| a.kind == "local") {
            k.accounts.push(Account::local());
        }
        for a in &k.accounts {
            let t = read(&files.join("library").join(format!("{}.json", a.id))).unwrap_or_default();
            k.libraries.push(Snapshot::from_text(&a.id, &t));
        }
        if let Some(t) = read(&files.join("downloads.json")) {
            k.downloads = downloads::read(&t, |f| Path::new(f).exists());
        }
        k.pending = read(&files.join("downloads_pending.txt"))
            .map(|t| downloads::pending_from(&t))
            .unwrap_or_default();
        k.plays = read(&files.join("plays.jsonl"))
            .map(|t| plays::read(&t))
            .unwrap_or_default();
        k.finds = read(&files.join("listen_history.json"))
            .map(|t| listen::read(&t))
            .unwrap_or_default();
        k.sent = read(&files.join("listen_sent.txt"))
            .map(|t| listen::lines(&t))
            .unwrap_or_default();
        k.removed = read(&files.join("listen_removed.txt"))
            .map(|t| listen::lines(&t))
            .unwrap_or_default();
        k.queue = read(&files.join("queue.json")).and_then(|t| Saved::from_text(&t));
        k
    }

    /// Writes `music-app.json`.
    pub fn save_state(&self) -> Result<(), Problem> {
        let bin: Vec<Value> = self.bin.iter().map(Binned::to_json).collect();
        let v = Out::new()
            .i("version", 1)
            .v("settings", vals_json(&self.prefs.0))
            .v("phoneOnly", vals_json(&self.phone_only))
            .v("state", vals_json(&self.state))
            .v(
                "secrets",
                Value::Object(
                    self.secrets
                        .iter()
                        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                        .collect(),
                ),
            )
            .v(
                "pins",
                json::parse(&prefs::pins_text(&self.pins)).unwrap_or(Value::Array(vec![])),
            )
            .v(
                "recentSearches",
                Value::Array(
                    self.searches
                        .iter()
                        .map(|s| Value::String(s.clone()))
                        .collect(),
                ),
            )
            .v("bin", Value::Array(bin))
            .b("takenOver", self.taken_over)
            .b("opened", self.opened)
            .b("binExplained", self.bin_explained)
            .value();
        write_atomic(&self.files.join("rust").join(STATE_FILE), &json::text(&v))
    }

    /// Writes `accounts.json` with the sign-ins locked again (this phone's songs are kept too, as 0.20.4).
    pub fn save_accounts(&self, phone: &dyn Phone) -> Result<(), Problem> {
        let locked: Vec<Account> = self
            .accounts
            .iter()
            .map(|a| Account {
                token: lock_secret(phone, &a.token),
                password: lock_secret(phone, &a.password),
                ..a.clone()
            })
            .collect();
        write_atomic(
            &self.files.join("accounts.json"),
            &model::accounts_text(&locked),
        )
    }

    /// Writes one source's library.
    pub fn save_library(&self, id: &str) -> Result<(), Problem> {
        match self.libraries.iter().find(|s| s.source_id == id) {
            Some(s) => write_atomic(
                &self.files.join("library").join(format!("{id}.json")),
                &s.to_text(),
            ),
            None => Ok(()),
        }
    }

    /// Writes the downloads and what's still to come.
    pub fn save_downloads(&self) -> Result<(), Problem> {
        write_atomic(
            &self.files.join("downloads.json"),
            &downloads::write(&self.downloads),
        )?;
        write_atomic(
            &self.files.join("downloads_pending.txt"),
            &downloads::pending_text(&self.pending),
        )
    }

    /// Adds a play (a line on the end, as 0.20.4).
    pub fn add_play(&mut self, p: Play) -> Result<(), Problem> {
        use std::io::Write;
        fs::create_dir_all(&self.files)?;
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.files.join("plays.jsonl"))?;
        f.write_all(p.line().as_bytes())?;
        self.plays.push(p);
        Ok(())
    }

    /// Writes the whole play log (an import into an empty log).
    pub fn save_plays(&self) -> Result<(), Problem> {
        write_atomic(&self.files.join("plays.jsonl"), &plays::write(&self.plays))
    }

    /// Writes the finds and what's synced and removed.
    pub fn save_finds(&self) -> Result<(), Problem> {
        write_atomic(
            &self.files.join("listen_history.json"),
            &listen::write(&self.finds),
        )?;
        write_atomic(
            &self.files.join("listen_sent.txt"),
            &listen::lines_text(&self.sent, Some(1000)),
        )?;
        write_atomic(
            &self.files.join("listen_removed.txt"),
            &listen::lines_text(&self.removed, None),
        )
    }

    /// Writes the queue.
    pub fn save_queue(&self, q: &Saved) -> Result<(), Problem> {
        write_atomic(&self.files.join("queue.json"), &q.to_text())
    }

    /// Where waiting Listen clips go.
    pub fn waiting_dir(&self) -> PathBuf {
        self.files.join("listen_offline")
    }

    /// A source by id.
    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    /// A song by key.
    pub fn track(&self, key: &str) -> Option<&music::model::Track> {
        let (src, id) = key.split_once('|')?;
        self.libraries
            .iter()
            .find(|s| s.source_id == src)?
            .tracks
            .iter()
            .find(|t| t.id == id)
    }

    /// Offline mode (this phone's own).
    pub fn offline(&self) -> bool {
        matches!(
            self.phone_only.get("downloaded_only"),
            Some(Val::Bool(true))
        )
    }

    /// Whether a song plays with no connection.
    pub fn plays_offline(&self, t: &music::model::Track) -> bool {
        t.source_id == "local" || self.downloads.iter().any(|d| d.key == t.key())
    }

    /// The library as the screens show it (merged, offline mode counted, `only` one source).
    pub fn merged(&self, only: Option<&str>) -> music::library::Merged {
        let m = music::library::merge(
            &self.accounts,
            &self.libraries,
            only,
            self.prefs.on("merge"),
        );
        if self.offline() {
            music::library::offline_only(m, |t| self.plays_offline(t))
        } else {
            m
        }
    }

    /// An opened secret ("" when none).
    pub fn secret(&self, phone: &dyn Phone, key: &str) -> String {
        self.secrets
            .get(key)
            .map(|v| open_secret(phone, v))
            .unwrap_or_default()
    }

    /// Sets a secret (locked), or forgets it with "".
    pub fn set_secret(&mut self, phone: &dyn Phone, key: &str, v: &str) {
        if v.is_empty() {
            self.secrets.remove(key);
        } else {
            self.secrets.insert(key.to_string(), lock_secret(phone, v));
        }
    }

    /// A state value as text.
    pub fn state_text(&self, key: &str) -> String {
        self.state
            .get(key)
            .and_then(|v| v.as_text().map(str::to_string))
            .unwrap_or_default()
    }

    /// Puts something in the bin.
    pub fn to_bin(&mut self, b: Binned) {
        self.bin.retain(|x| x.id != b.id);
        self.bin.insert(0, b);
    }

    /// Empties what's older than 30 days.
    pub fn tidy_bin(&mut self, now: i64) {
        self.bin.retain(|b| now - b.at < BIN_DAYS * 86_400_000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;

    #[test]
    fn state_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        assert_eq!(k.accounts.len(), 1, "this phone's songs are always there");
        k.prefs.put("crossfade", Val::Int(4));
        k.phone_only
            .insert("downloaded_only".into(), Val::Bool(true));
        k.set_secret(&phone, "audd_token", "abc");
        k.searches = vec!["golden".into()];
        k.taken_over = true;
        k.to_bin(Binned {
            id: "1".into(),
            kind: "music_find".into(),
            title: "T".into(),
            line: "".into(),
            at: 5,
            data: json!({"a": 1}),
        });
        k.save_state().unwrap();
        let back = Kept::load(dir.path(), &phone);
        assert_eq!(back.prefs.int("crossfade"), 4);
        assert!(back.offline());
        assert_eq!(back.secret(&phone, "audd_token"), "abc");
        assert!(back.secrets.get("audd_token").unwrap().starts_with("ks1:"));
        assert_eq!(back.searches, vec!["golden".to_string()]);
        assert_eq!(back.bin.len(), 1);
        assert!(back.taken_over);
    }

    #[test]
    fn signins_stay_locked_on_disk() {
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
                token: "secret-token".into(),
                enabled: true,
                ..Account::default()
            },
        );
        k.save_accounts(&phone).unwrap();
        let disk = std::fs::read_to_string(dir.path().join("files/accounts.json")).unwrap();
        assert!(!disk.contains("secret-token"));
        assert!(disk.contains("\"token\":\"ks1:"));
        let back = Kept::load(dir.path(), &phone);
        assert_eq!(back.account("j").unwrap().token, "secret-token");
    }
}
