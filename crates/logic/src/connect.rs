//! Plenty Connect's round for Music (0.20.4's `MusicConnect.syncFinds`, `CarryOn`, `ServerFeatures`): finds the server
//! hasn't got go up, finds taken off here come off, the person's finds from their other devices come down; the
//! household's config and the person's requests are read; what's playing goes up for Carry on (at most every 15
//! seconds, only while it's on). Features come from the server's hello only, never its version.

use music::carry::{self, Item, Session};
use music::connect::{self as rules, Config, Request};
use music::listen::{self, Found};
use music::prefs::Val;
use serde_json::{json, Value};

use crate::keep::Kept;
use crate::phone::Phone;
use crate::player::Player;

/// The server, as a round needs it (plenty-sync's client on the phone, a fake in tests).
pub trait Server {
    /// A signed call. An error's text starts with its status or code when the server gave one.
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String>;
    /// What the server says about itself (`hello`).
    fn hello(&self) -> Option<Value> {
        None
    }
}

fn missing(e: &str) -> bool {
    e.starts_with("404") || e.starts_with("405") || e.contains("not-found")
}

/// The server's features: asked again after 6 hours, else what it said last.
pub fn features(k: &mut Kept, server: &dyn Server, now: i64) -> Vec<String> {
    let at = k
        .state
        .get("server_features_at")
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    let known: Vec<String> = k
        .state
        .get("server_features")
        .and_then(|v| v.as_set().map(|s| s.iter().cloned().collect()))
        .unwrap_or_default();
    if now - at < rules::FEATURES_EVERY_MS && at > 0 {
        return known;
    }
    match server.hello() {
        Some(h) => {
            let f = rules::features(&h);
            k.state.insert(
                "server_features".into(),
                Val::Set(f.iter().cloned().collect()),
            );
            k.state.insert("server_features_at".into(), Val::Long(now));
            let _ = k.save_state();
            f
        }
        None => known,
    }
}

/// Keeps the person's finds the same here and on the server. A problem to show, or None.
pub fn sync_finds(k: &mut Kept, server: &dyn Server) -> Option<String> {
    if !k.prefs.on("listen_history") {
        return None;
    }
    // 1. what this phone found that the server hasn't got, oldest first
    let unsent: Vec<Found> = k
        .finds
        .iter()
        .rev()
        .filter(|f| !k.sent.contains(&f.key()))
        .take(500)
        .cloned()
        .collect();
    for f in unsent {
        if let Err(e) = server.call(
            "POST",
            "/api/v1/music/finds",
            Some(&Value::Object(f.to_json())),
        ) {
            let _ = k.save_finds();
            return Some(e);
        }
        k.sent.push(f.key());
    }
    // 2. finds taken off here (kept aside, so a server that still lists them doesn't bring them back)
    let gone = k.removed.clone();
    if !k.removed.is_empty() {
        match server.call(
            "POST",
            "/api/v1/music/finds/remove",
            Some(&listen::remove_body(&k.removed)),
        ) {
            Ok(_) => k.removed.clear(),
            Err(e) if missing(&e) => {}
            Err(e) => {
                let _ = k.save_finds();
                return Some(e);
            }
        }
    }
    // 3. the person's finds from the server
    match server.call("GET", "/api/v1/music/finds", None) {
        Ok(v) => {
            let incoming = rules::finds(&v);
            let add = listen::to_merge(&k.finds, &incoming, &gone);
            for f in &incoming {
                if !k.sent.contains(&f.key()) {
                    k.sent.push(f.key());
                }
            }
            k.finds.extend(add);
        }
        Err(e) if missing(&e) => {}
        Err(e) => {
            let _ = k.save_finds();
            return Some(e);
        }
    }
    k.save_finds().err().map(|e| e.0)
}

/// The household's music config (Lidarr, Music Assistant, links).
pub fn config(server: &dyn Server) -> Option<Config> {
    server
        .call("GET", "/api/v1/music/config", None)
        .ok()
        .map(|v| rules::config(&v))
}

/// The person's requests.
pub fn requests(server: &dyn Server) -> Vec<Request> {
    server
        .call("GET", "/api/v1/music/requests", None)
        .map(|v| rules::requests(&v))
        .unwrap_or_default()
}

/// Asks for a song, an album or a whole artist: the server's words.
pub fn request(
    server: &dyn Server,
    kind: &str,
    title: &str,
    artist: &str,
    album: &str,
    isrc: &str,
) -> Result<String, String> {
    server
        .call(
            "POST",
            "/api/v1/music/requests",
            Some(&rules::request_body(kind, title, artist, album, isrc)),
        )
        .map(|v| {
            v.get("message")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or("Requested")
                .to_string()
        })
}

/// This phone's Carry on id (made once; never goes to another phone).
pub fn device_id(k: &mut Kept, phone: &dyn Phone) -> String {
    let have = k.state_text("carry_device");
    if carry::is_device_id(&have) {
        return have;
    }
    let id = crate::phone::uuid(phone);
    k.state.insert("carry_device".into(), Val::Text(id.clone()));
    let _ = k.save_state();
    id
}

/// What's playing, as the server keeps it (the songs around the one playing, at most 400).
pub fn session(k: &mut Kept, phone: &dyn Phone, p: &Player) -> Option<Session> {
    if !k.prefs.on("carry_on") || k.offline() || p.queue.keys.is_empty() {
        return None;
    }
    let keys: Vec<String> = p
        .queue
        .order
        .iter()
        .filter_map(|i| p.queue.keys.get(*i).cloned())
        .collect();
    let range = carry::window(keys.len(), p.queue.at);
    let index = p.queue.at.saturating_sub(range.start) as i64;
    let items: Vec<Item> = keys
        .get(range)
        .unwrap_or(&[])
        .iter()
        .filter_map(|key| {
            let t = k.track(key)?;
            Some(Item {
                server: carry::server_key(k.account(&t.source_id)),
                id: t.id.clone(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                duration_ms: t.duration_ms,
            })
        })
        .collect();
    Some(Session {
        device_id: device_id(k, phone),
        device: carry::device_name(&phone.maker(), &phone.model()),
        items,
        index,
        position_ms: p.position_ms,
        at: phone.now(),
        from: p.queue.from.clone(),
    })
}

/// Sends what's playing (when Carry on is on and the server has it).
pub fn report(server: &dyn Server, s: &Session) -> Result<(), String> {
    server
        .call("PUT", "/api/v1/music/nowplaying", Some(&s.to_json()))
        .map(|_| ())
}

/// Another device's session to carry on from, with its songs found in this phone's library: (device, keys, index,
/// position, from), the newest one that isn't this phone's.
pub fn elsewhere(
    k: &mut Kept,
    phone: &dyn Phone,
    server: &dyn Server,
) -> Option<(String, Vec<String>, usize, i64, String)> {
    if !k.prefs.on("carry_on") {
        return None;
    }
    let me = device_id(k, phone);
    let v = server.call("GET", "/api/v1/music/nowplaying", None).ok()?;
    let mut list = carry::sessions(&v);
    list.retain(|s| s.device_id != me && !s.items.is_empty());
    list.sort_by_key(|s| std::cmp::Reverse(s.at));
    let s = list.into_iter().next()?;
    let keys: Vec<String> = s
        .items
        .iter()
        .filter_map(|i| {
            let a = k
                .accounts
                .iter()
                .find(|a| carry::server_key(Some(a)) == i.server)?;
            k.libraries
                .iter()
                .find(|l| l.source_id == a.id)?
                .tracks
                .iter()
                .find(|t| t.id == i.id)
                .map(|t| t.key())
        })
        .collect();
    (!keys.is_empty()).then(|| {
        (
            s.device,
            keys,
            s.index.max(0) as usize,
            s.position_ms,
            s.from,
        )
    })
}

/// Leaving Plenty Connect: what was sent no longer counts, so joining again sends everything.
pub fn left(k: &mut Kept) {
    k.sent.clear();
    k.removed.clear();
    k.state.remove("server_features");
    k.state.remove("server_features_at");
    let _ = k.save_finds();
    let _ = k.save_state();
}

/// The words Plenty Connect's page shows for what Music keeps there.
pub fn kinds() -> Vec<String> {
    vec![
        crate::w("mu_connect_finds"),
        crate::w("mu_connect_np"),
        crate::w("mu_connect_settings"),
    ]
}

/// One round with Plenty Connect: the server's features, then the finds both ways. Keeps when it ran and its
/// problem in words (`connect_last_sync`, `connect_problem`); gives the problem, if any.
pub fn round(k: &mut Kept, server: &dyn Server, now: i64) -> Option<String> {
    features(k, server, now);
    let problem = if k.prefs.on("listen_history") || !k.finds.is_empty() {
        sync_finds(k, server)
    } else {
        None
    };
    k.state.insert("connect_last_sync".into(), Val::Long(now));
    match &problem {
        Some(p) => {
            k.state
                .insert("connect_problem".into(), Val::Text(p.clone()));
        }
        None => {
            k.state.remove("connect_problem");
        }
    }
    let _ = k.save_state();
    problem
}

/// A made-up body for checks.
pub fn ping() -> Value {
    json!({})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;
    use std::cell::RefCell;

    struct S {
        calls: RefCell<Vec<(String, String)>>,
        finds: Value,
    }
    impl Server for S {
        fn call(&self, m: &str, p: &str, _b: Option<&Value>) -> Result<Value, String> {
            self.calls.borrow_mut().push((m.into(), p.into()));
            if p == "/api/v1/music/finds" && m == "GET" {
                return Ok(self.finds.clone());
            }
            Ok(json!({}))
        }
        fn hello(&self) -> Option<Value> {
            Some(json!({"features": ["nowplaying", "music-accounts"]}))
        }
    }

    #[test]
    fn finds_both_ways() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        k.finds.push(Found {
            title: "Mine".into(),
            artist: "A".into(),
            at: 1000,
            ..Found::default()
        });
        k.removed.push("5|Gone".into());
        let s = S {
            calls: RefCell::new(vec![]),
            finds: json!({"finds": [{"title": "Theirs", "artist": "B", "at": "2000000"}, {"title": "Gone", "at": "5"}]}),
        };
        assert!(sync_finds(&mut k, &s).is_none());
        let calls = s.calls.borrow();
        assert_eq!(
            calls[0],
            ("POST".to_string(), "/api/v1/music/finds".to_string())
        );
        assert_eq!(calls[1].1, "/api/v1/music/finds/remove");
        assert_eq!(k.finds.len(), 2, "Theirs came down; Gone stayed gone");
        assert!(k.removed.is_empty());
        assert!(k.sent.contains(&"1000|Mine".to_string()));
        assert_eq!(
            features(&mut k, &s, 1),
            vec!["nowplaying".to_string(), "music-accounts".to_string()]
        );
    }

    #[test]
    fn carry_on_session() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        k.libraries.retain(|l| l.source_id != "local");
        k.libraries.push(music::model::Snapshot {
            source_id: "local".into(),
            at: 1,
            tracks: vec![music::model::Track {
                source_id: "local".into(),
                id: "1".into(),
                title: "T".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let mut p = Player::default();
        p.play(vec!["local|1".into()], 0, "Album", false, 0);
        let s = session(&mut k, &phone, &p).unwrap();
        assert_eq!(s.items[0].server, "phone");
        assert!(carry::is_device_id(&s.device_id));
        k.prefs.put("carry_on", Val::Bool(false));
        assert!(session(&mut k, &phone, &p).is_none());
    }
}
