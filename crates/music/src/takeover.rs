//! The takeover of 0.20.4 (handover §9.1): every file it left in the app's own folder, read once and checked. The old
//! files are only read, never changed. Sign-ins and keys come back still locked (`ks1:` + AES-GCM under the Keystore
//! key `plenty_music_secrets`); the app opens them through the shell and keeps them again in Plenty Core's store.
//! Requests live on the household's server, so there's nothing of theirs to carry.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use base64::Engine;
use quick_xml::events::Event;
use quick_xml::Reader;

use crate::downloads::{self, Entry};
use crate::listen::{self, Found};
use crate::model::{self, Account, Snapshot};
use crate::plays::{self, Play};
use crate::prefs::{self, Pin, Val};
use crate::queue::Saved;

/// 0.20.4's Keystore key for its secrets.
pub const KEYSTORE_ALIAS: &str = "plenty_music_secrets";
/// The mark on a locked value.
pub const LOCKED: &str = "ks1:";
/// The biggest file read (anything bigger isn't one of 0.20.4's).
pub const MAX_FILE: u64 = 256 * 1024 * 1024;

/// Whether a value is locked.
pub fn is_locked(v: &str) -> bool {
    v.starts_with(LOCKED)
}

/// A locked value's sealed bytes (12-byte IV then AES-GCM), for the shell's Keystore to open.
pub fn sealed_bytes(v: &str) -> Option<Vec<u8>> {
    let b = v.strip_prefix(LOCKED)?;
    base64::engine::general_purpose::STANDARD.decode(b).ok()
}

/// A value locked again in 0.20.4's format, from bytes the Keystore sealed (for files 0.20.4 must read back).
pub fn locked_text(sealed: &[u8]) -> String {
    format!(
        "{LOCKED}{}",
        base64::engine::general_purpose::STANDARD.encode(sealed)
    )
}

/// Reads an Android `shared_prefs` file. Anything not in Android's shape is left out, never a crash.
pub fn read_prefs(xml: &str) -> BTreeMap<String, Val> {
    let mut out = BTreeMap::new();
    if xml.to_ascii_lowercase().contains("<!entity") {
        return out;
    }
    let mut r = Reader::from_str(xml);
    let mut in_set: Option<(String, BTreeSet<String>)> = None;
    let mut in_string: Option<String> = None;
    let mut text = String::new();
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                let mut name = None;
                let mut value = None;
                for a in e.attributes().flatten() {
                    let v = a
                        .unescape_value()
                        .map(|c| c.into_owned())
                        .unwrap_or_default();
                    match a.key.as_ref() {
                        b"name" => name = Some(v),
                        b"value" => value = Some(v),
                        _ => {}
                    }
                }
                match (tag.as_str(), name, value) {
                    ("boolean", Some(n), Some(v)) => {
                        out.insert(n, Val::Bool(v == "true"));
                    }
                    ("int", Some(n), Some(v)) => {
                        if let Ok(i) = v.parse() {
                            out.insert(n, Val::Int(i));
                        }
                    }
                    ("long", Some(n), Some(v)) => {
                        if let Ok(i) = v.parse() {
                            out.insert(n, Val::Long(i));
                        }
                    }
                    ("float", Some(n), Some(v)) => {
                        if let Ok(f) = v.parse() {
                            out.insert(n, Val::Float(f));
                        }
                    }
                    ("set", Some(n), _) => in_set = Some((n, BTreeSet::new())),
                    ("string", n, _) => {
                        in_string = n.or(Some(String::new()));
                        text.clear();
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(t)) => {
                if in_string.is_some() {
                    text.push_str(&t.unescape().map(|c| c.into_owned()).unwrap_or_default());
                }
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"string" => {
                    if let Some(n) = in_string.take() {
                        match &mut in_set {
                            Some((_, s)) => {
                                s.insert(std::mem::take(&mut text));
                            }
                            None if !n.is_empty() => {
                                out.insert(n, Val::Text(std::mem::take(&mut text)));
                            }
                            None => {}
                        }
                    }
                }
                b"set" => {
                    if let Some((n, s)) = in_set.take() {
                        out.insert(n, Val::Set(s));
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// Everything 0.20.4 left.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Taken {
    /// Music's settings (without secrets, state or dropped keys): every one checked.
    pub settings: BTreeMap<String, Val>,
    /// This phone's own settings (`outputs`, `downloaded_only`), as they were.
    pub phone_only: BTreeMap<String, Val>,
    /// Secrets, still locked: key → `ks1:…` (or plain, from before they were locked).
    pub secrets: BTreeMap<String, String>,
    /// This phone's state (`music_state`, plus any left in `music` from before 0.20.0).
    pub state: BTreeMap<String, Val>,
    /// The pins.
    pub pins: Vec<Pin>,
    /// The sources, sign-ins still locked.
    pub accounts: Vec<Account>,
    /// Each source's library.
    pub libraries: Vec<Snapshot>,
    /// Downloaded songs whose files are still there.
    pub downloads: Vec<Entry>,
    /// Downloads still to come.
    pub pending: Vec<(String, bool)>,
    /// The play log.
    pub plays: Vec<Play>,
    /// Listen's finds.
    pub finds: Vec<Found>,
    /// Finds Plenty Connect has.
    pub sent: Vec<String>,
    /// Finds taken off here, still to take off the server.
    pub removed: Vec<String>,
    /// Clips waiting for a connection: (file name, its path).
    pub waiting: Vec<(String, String)>,
    /// The queue.
    pub queue: Option<Saved>,
    /// Files that were there but couldn't be read, and why.
    pub problems: Vec<(String, String)>,
}

fn read(path: &Path, problems: &mut Vec<(String, String)>) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if meta.len() > MAX_FILE {
        problems.push((name, "too big".into()));
        return None;
    }
    match fs::read(path) {
        Ok(b) => Some(String::from_utf8_lossy(&b).into_owned()),
        Err(_) => {
            problems.push((name, "couldn't be opened".into()));
            None
        }
    }
}

/// Reads everything from 0.20.4's folder (`/data/data/org.plentysoftware.music`).
pub fn read_all(app_dir: &Path) -> Taken {
    let mut t = Taken::default();
    let files = app_dir.join("files");
    let sp = app_dir.join("shared_prefs");
    let p = &mut t.problems;
    let music = read(&sp.join(format!("{}.xml", prefs::FILE)), p)
        .map(|x| read_prefs(&x))
        .unwrap_or_default();
    let state = read(&sp.join(format!("{}.xml", prefs::STATE_FILE)), p)
        .map(|x| read_prefs(&x))
        .unwrap_or_default();
    for (k, v) in music {
        if prefs::SECRETS.contains(&k.as_str()) {
            if let Val::Text(s) = v {
                if !s.is_empty() {
                    t.secrets.insert(k, s);
                }
            }
        } else if prefs::is_state(&k) {
            t.state.entry(k).or_insert(v);
        } else if k == "pins" {
            t.pins = prefs::pins_from(v.as_text().unwrap_or("[]"));
        } else if prefs::DROPPED.contains(&k.as_str()) {
        } else if prefs::PHONE_ONLY.contains(&k.as_str()) {
            t.phone_only.insert(k, v);
        } else if let Some(ok) = check_own(&k, &v) {
            t.settings.insert(k, ok);
        }
    }
    for (k, v) in state {
        t.state.insert(k, v);
    }
    if let Some(x) = read(&files.join("accounts.json"), p) {
        t.accounts = model::accounts_from(&x);
    }
    for a in &t.accounts {
        let f = files.join("library").join(format!("{}.json", a.id));
        if let Some(x) = read(&f, p) {
            t.libraries.push(Snapshot::from_text(&a.id, &x));
        }
    }
    if let Some(x) = read(&files.join("downloads.json"), p) {
        t.downloads = downloads::read(&x, |f| Path::new(f).exists());
    }
    if let Some(x) = read(&files.join("downloads_pending.txt"), p) {
        t.pending = downloads::pending_from(&x);
    }
    if let Some(x) = read(&files.join("plays.jsonl"), p) {
        t.plays = plays::read(&x);
    }
    if let Some(x) = read(&files.join("listen_history.json"), p) {
        t.finds = listen::read(&x);
    }
    if let Some(x) = read(&files.join("listen_sent.txt"), p) {
        t.sent = listen::lines(&x);
    }
    if let Some(x) = read(&files.join("listen_removed.txt"), p) {
        t.removed = listen::lines(&x);
    }
    if let Ok(dir) = fs::read_dir(files.join("listen_offline")) {
        let mut v: Vec<(String, String)> = dir
            .flatten()
            .map(|e| {
                (
                    e.file_name().to_string_lossy().into_owned(),
                    e.path().to_string_lossy().into_owned(),
                )
            })
            .filter(|(n, _)| n.ends_with(".wav"))
            .collect();
        v.sort();
        t.waiting = v;
    }
    if let Some(x) = read(&files.join("queue.json"), p) {
        t.queue = Saved::from_text(&x);
    }
    t
}

/// A setting of Music's own, kept if it passes its rule (the person's own phone: protected switches keep their value).
fn check_own(k: &str, v: &Val) -> Option<Val> {
    let is_speaker = prefs::PER_OUTPUT.iter().any(|p| k.starts_with(p));
    if is_speaker {
        return v
            .as_text()
            .filter(|s| prefs::speaker_value_ok(k, s))
            .map(|_| v.clone());
    }
    let d = prefs::default_of(k)?;
    match (&d, v) {
        (Val::Bool(_), Val::Bool(_)) | (Val::Set(_), Val::Set(_)) => Some(v.clone()),
        (Val::Int(_), Val::Int(i)) => prefs::int_ok(k, *i).then(|| v.clone()),
        (Val::Text(_), Val::Text(s)) => prefs::text_rule(k, s).unwrap_or(true).then(|| v.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/takeover-0.20.4")
    }

    #[test]
    fn prefs_as_android_writes_them() {
        let x = r#"<?xml version='1.0' encoding='utf-8' standalone='yes' ?>
<map>
    <boolean name="merge" value="false" />
    <int name="crossfade" value="4" />
    <long name="refresh_a" value="1700000000000" />
    <string name="wifi_quality">320</string>
    <string name="pins">[{&quot;kind&quot;:&quot;liked&quot;,&quot;sourceId&quot;:&quot;&quot;,&quot;id&quot;:&quot;&quot;,&quot;name&quot;:&quot;Liked songs&quot;}]</string>
    <set name="link_services"><string>spotify</string><string>tidal</string></set>
</map>"#;
        let p = read_prefs(x);
        assert_eq!(p.get("merge"), Some(&Val::Bool(false)));
        assert_eq!(p.get("crossfade"), Some(&Val::Int(4)));
        assert_eq!(p.get("refresh_a"), Some(&Val::Long(1_700_000_000_000)));
        assert_eq!(p.get("wifi_quality"), Some(&Val::Text("320".into())));
        assert!(p
            .get("pins")
            .and_then(|v| v.as_text())
            .unwrap()
            .starts_with("[{\"kind\":\"liked\""));
        assert_eq!(
            p.get("link_services")
                .and_then(|v| v.as_set())
                .map(|s| s.len()),
            Some(2)
        );
    }

    #[test]
    fn locked_values() {
        let v = locked_text(&[1, 2, 3]);
        assert!(is_locked(&v));
        assert_eq!(sealed_bytes(&v), Some(vec![1, 2, 3]));
        assert_eq!(sealed_bytes("plain"), None);
    }

    #[test]
    fn everything_from_0204() {
        let t = read_all(&dir());
        assert!(t.problems.is_empty(), "{:?}", t.problems);
        // settings: kept and checked; secrets kept locked; state apart; leftovers dropped
        assert_eq!(t.settings.get("crossfade"), Some(&Val::Int(4)));
        assert_eq!(t.settings.get("carry_on"), Some(&Val::Bool(true)));
        assert_eq!(
            t.settings.get("eq_preset_Pixel Buds"),
            Some(&Val::Text("Custom".into()))
        );
        assert!(
            !t.settings.contains_key("album_colours")
                && !t.settings.contains_key("listen_location")
        );
        assert!(
            !t.settings.contains_key("wifi_quality"),
            "a bad value is left out"
        );
        assert!(t
            .secrets
            .get("audd_token")
            .map(|s| is_locked(s))
            .unwrap_or(false));
        assert_eq!(
            t.state.get("carry_device"),
            Some(&Val::Text("0f8fad5b-d9cb-469f-a165-70867728950e".into()))
        );
        assert!(t.state.contains_key("refresh_jf1"));
        assert_eq!(t.phone_only.get("downloaded_only"), Some(&Val::Bool(true)));
        assert_eq!(t.pins.len(), 2);
        // sources and their libraries
        assert_eq!(t.accounts.len(), 3);
        assert!(is_locked(&t.accounts[0].token));
        assert_eq!(t.libraries.len(), 2);
        assert_eq!(t.libraries[0].tracks.len(), 2);
        // the rest
        assert_eq!(
            t.downloads.len(),
            0,
            "the test's download points at a file that isn't there"
        );
        assert_eq!(t.pending, vec![("jf1|t2".to_string(), true)]);
        assert_eq!(t.plays.len(), 2);
        assert_eq!(t.finds.len(), 1);
        assert_eq!(t.sent.len(), 1);
        assert_eq!(t.removed, vec!["1690000000000|Old song".to_string()]);
        assert_eq!(t.waiting.len(), 1);
        assert_eq!(t.queue.as_ref().map(|q| q.index), Some(1));
    }

    /// Each file written back is byte for byte what 0.20.4 wrote (so Export, and 0.20.4 reading back, stay exact).
    #[test]
    fn byte_for_byte() {
        let d = dir().join("files");
        let same = |name: &str, made: String| {
            let was = std::fs::read_to_string(d.join(name)).unwrap();
            assert_eq!(made, was, "{name}");
        };
        let t = read_all(&dir());
        same("accounts.json", model::accounts_text(&t.accounts));
        same("library/jf1.json", t.libraries[0].to_text());
        same("library/nd1.json", t.libraries[1].to_text());
        same("plays.jsonl", plays::write(&t.plays));
        same("listen_history.json", listen::write(&t.finds));
        same("listen_sent.txt", listen::lines_text(&t.sent, Some(1000)));
        same("listen_removed.txt", listen::lines_text(&t.removed, None));
        same("downloads_pending.txt", downloads::pending_text(&t.pending));
        same("queue.json", t.queue.unwrap().to_text());
        let dl = std::fs::read_to_string(d.join("downloads.json")).unwrap();
        assert_eq!(downloads::write(&downloads::read(&dl, |_| true)), dl);
    }
}
