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
    /// A signed call whose refusal keeps its HTTP status (0 when none), code and message apart.
    fn call_status(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, (u16, String, String)> {
        self.call(method, path, body)
            .map_err(|e| (0, String::new(), e))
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
                .map(str::to_string)
                .unwrap_or_else(|| crate::w("mu_requested"))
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

// ------------------------------------------------------------------ Add from Plenty Connect

/// Why the household's music servers couldn't be listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharedProblem {
    /// The server can't share music servers yet (it needs an update).
    NotOnServer,
    /// Plenty Connect couldn't be reached, in words.
    Other(String),
}

/// The music servers set up once on Plenty Connect (0.20.4's `LinkedAccounts.fetch`): the server's features are asked
/// afresh first (nothing kept is changed), and a server without `music-accounts` (or that doesn't know the address)
/// can't share them yet.
pub fn shared_servers(server: &dyn Server) -> Result<Vec<rules::SharedServer>, SharedProblem> {
    if let Some(h) = server.hello() {
        if !rules::features(&h)
            .iter()
            .any(|f| f == rules::MUSIC_ACCOUNTS)
        {
            return Err(SharedProblem::NotOnServer);
        }
    }
    match server.call_status("GET", "/api/v1/music/accounts", None) {
        Ok(v) => Ok(rules::shared_servers(&v)),
        Err((404 | 405, _, _)) => Err(SharedProblem::NotOnServer),
        Err((_, code, m)) if missing(&code) || missing(&m) => Err(SharedProblem::NotOnServer),
        Err((_, _, m)) => Err(SharedProblem::Other(if m.is_empty() {
            crate::w("mu_connect_unreachable")
        } else {
            m
        })),
    }
}

/// A sign-in through Plenty Connect that didn't happen: its words, and whether the form, filled in, needing only the
/// password, is the way on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// Why, in plain words.
    pub words: String,
    /// Typing the password once is the way on.
    pub password: bool,
}

/// How many times the phone asks Jellyfin whether Plenty Connect's approval has gone through, a second apart.
pub const QUICK_CONNECT_TRIES: usize = 15;

/// Signs this phone in to the household's Jellyfin with no password (0.20.4's `LinkedAccounts.connect`): Jellyfin's
/// Quick Connect is started at whichever of its addresses works from here, Plenty Connect approves the code for the
/// person (or the user they picked), and the phone signs in with its own key. `wait` sits between Jellyfin's
/// answers (a second on the phone). The new source, ready to keep.
pub fn sign_in_shared(
    server: &dyn Server,
    phone: &dyn Phone,
    n: &crate::sources::Net<'_>,
    s: &rules::SharedServer,
    user_id: Option<&str>,
    user_name: &str,
    wait: &dyn Fn(),
) -> Result<music::model::Account, Refused> {
    use music::sources::jellyfin::Jellyfin;
    let urls: Vec<&str> = [s.url.as_str(), s.away_url.as_str()]
        .into_iter()
        .filter(|u| !u.trim().is_empty())
        .collect();
    let mut last: Option<String> = None;
    for url in &urls {
        let a = music::model::Account {
            kind: "jellyfin".into(),
            name: s.name.clone(),
            url: url.trim_end_matches('/').to_string(),
            enabled: true,
            ..Default::default()
        };
        let j = crate::sources::jf(&a, phone);
        let started = crate::sources::get(n, &a, &j.quick_connect_start())
            .map_err(|e| e.words())
            .and_then(|v| {
                Jellyfin::quick_connect_started(&v)
                    .ok_or_else(|| crate::w("mu_jf_no_quick_connect"))
            });
        let (secret, code) = match started {
            Ok(x) => x,
            Err(e) => {
                last = Some(e);
                continue;
            }
        };
        if let Err((status, c, m)) = server.call_status(
            "POST",
            "/api/v1/music/accounts/link",
            Some(&rules::link_body(&s.id, &code, user_id)),
        ) {
            return Err(match rules::refusal(&c, status, Some(&m)) {
                Some((words, password)) => Refused { words, password },
                None => Refused {
                    words: if m.is_empty() {
                        crate::w("mu_connect_unreachable")
                    } else {
                        m
                    },
                    password: false,
                },
            });
        }
        // Jellyfin takes a moment to mark the code approved
        for i in 0..QUICK_CONNECT_TRIES {
            if let Ok(v) = crate::sources::get(n, &a, &j.quick_connect_finish(&secret)) {
                if let Some((token, id, _)) = Jellyfin::signed_in(&v) {
                    return Ok(music::model::Account {
                        id: crate::phone::uuid(phone),
                        away_url: urls
                            .iter()
                            .find(|u| *u != url)
                            .map(|u| u.trim_end_matches('/').to_string())
                            .unwrap_or_default(),
                        user: user_name.to_string(),
                        token,
                        user_id: id,
                        ..a.clone()
                    });
                }
            }
            if i + 1 < QUICK_CONNECT_TRIES {
                wait();
            }
        }
        last = Some(crate::w("mu_jf_not_in_time"));
    }
    Err(Refused {
        words: last.unwrap_or_else(|| crate::w("mu_jf_unreachable")),
        password: false,
    })
}

/// A made-up body for checks.
pub fn ping() -> Value {
    json!({})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;
    use std::cell::{Cell, RefCell};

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

    /// What a call answers: the JSON, or (status, code, message).
    type Answer = Result<Value, (u16, String, String)>;

    /// Plenty Connect as Add from Plenty Connect sees it: its features, and what each call answers.
    struct P {
        features: Vec<&'static str>,
        answers: Vec<(&'static str, Answer)>,
        calls: RefCell<Vec<(String, Option<Value>)>>,
    }
    impl Server for P {
        fn call(&self, m: &str, p: &str, b: Option<&Value>) -> Result<Value, String> {
            self.call_status(m, p, b).map_err(|e| e.2)
        }
        fn call_status(
            &self,
            _m: &str,
            p: &str,
            b: Option<&Value>,
        ) -> Result<Value, (u16, String, String)> {
            self.calls.borrow_mut().push((p.into(), b.cloned()));
            self.answers
                .iter()
                .find(|(path, _)| *path == p)
                .map(|(_, a)| a.clone())
                .unwrap_or(Ok(json!({})))
        }
        fn hello(&self) -> Option<Value> {
            Some(json!({ "features": self.features }))
        }
    }

    fn p(features: Vec<&'static str>, answers: Vec<(&'static str, Answer)>) -> P {
        P {
            features,
            answers,
            calls: RefCell::new(vec![]),
        }
    }

    #[test]
    fn listing_the_households_servers() {
        // an older server: no music-accounts in its hello
        let old = p(vec!["nowplaying"], vec![]);
        assert_eq!(shared_servers(&old), Err(SharedProblem::NotOnServer));
        assert!(old.calls.borrow().is_empty(), "the list isn't asked for");
        // one that says it has it, but doesn't know the address
        let gone = p(
            vec!["music-accounts"],
            vec![(
                "/api/v1/music/accounts",
                Err((404, "not-found".into(), String::new())),
            )],
        );
        assert_eq!(shared_servers(&gone), Err(SharedProblem::NotOnServer));
        let down = p(
            vec!["music-accounts"],
            vec![(
                "/api/v1/music/accounts",
                Err((503, String::new(), "Down for a moment".into())),
            )],
        );
        assert_eq!(
            shared_servers(&down),
            Err(SharedProblem::Other("Down for a moment".into()))
        );
        let ok = p(
            vec!["music-accounts"],
            vec![(
                "/api/v1/music/accounts",
                Ok(
                    json!({"accounts": [{"id": "a1", "name": "Home", "url": "http://jf", "quickConnect": true}]}),
                ),
            )],
        );
        let got = shared_servers(&ok).unwrap();
        assert_eq!(got[0].name, "Home");
        assert_eq!(ok.calls.borrow()[0].0, "/api/v1/music/accounts");
    }

    fn jellyfin(s: &rules::SharedServer) -> rules::SharedServer {
        rules::SharedServer {
            id: "a1".into(),
            kind: "jellyfin".into(),
            name: "Home".into(),
            url: "http://jf.home:8096/".into(),
            away_url: "https://jf.example.org".into(),
            quick_connect: true,
            ..s.clone()
        }
    }

    #[test]
    fn signing_in_with_no_password() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let http: std::sync::Arc<dyn plenty_sync::http::Http> = crate::fake::FakeHttp::with(&[
            (
                "jf.home:8096/QuickConnect/Initiate",
                200,
                r#"{"Secret":"sec","Code":"123456"}"#,
            ),
            (
                "jf.home:8096/Users/AuthenticateWithQuickConnect",
                200,
                r#"{"AccessToken":"tok","User":{"Id":"u1","Name":"sam"}}"#,
            ),
        ]);
        let n = crate::sources::Net {
            http: &http,
            check: &crate::fake::any,
        };
        let s = jellyfin(&rules::SharedServer::default());
        let srv = p(vec!["music-accounts"], vec![]);
        let waits = Cell::new(0);
        let a = sign_in_shared(&srv, &phone, &n, &s, Some("u1"), "Sam", &|| {
            waits.set(waits.get() + 1)
        })
        .unwrap();
        assert_eq!(
            (a.kind.as_str(), a.name.as_str(), a.user.as_str()),
            ("jellyfin", "Home", "Sam")
        );
        assert_eq!((a.token.as_str(), a.user_id.as_str()), ("tok", "u1"));
        assert_eq!(a.url, "http://jf.home:8096");
        assert_eq!(a.away_url, "https://jf.example.org");
        assert!(a.password.is_empty() && a.enabled && !a.id.is_empty());
        assert_eq!(waits.get(), 0);
        let calls = srv.calls.borrow();
        assert_eq!(calls[0].0, "/api/v1/music/accounts/link");
        assert_eq!(
            calls[0].1,
            Some(json!({"account": "a1", "code": "123456", "userId": "u1"}))
        );
    }

    #[test]
    fn signing_in_tries_away_and_says_why_not() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        // home can't be reached; away answers but Jellyfin never approves
        let http: std::sync::Arc<dyn plenty_sync::http::Http> = crate::fake::FakeHttp::with(&[
            (
                "jf.example.org/QuickConnect/Initiate",
                200,
                r#"{"Secret":"sec","Code":"9"}"#,
            ),
            ("jf.example.org/Users/AuthenticateWithQuickConnect", 401, ""),
        ]);
        let n = crate::sources::Net {
            http: &http,
            check: &crate::fake::any,
        };
        let s = jellyfin(&rules::SharedServer::default());
        let waits = Cell::new(0);
        let srv = p(vec!["music-accounts"], vec![]);
        let e = sign_in_shared(&srv, &phone, &n, &s, None, "Sam", &|| {
            waits.set(waits.get() + 1)
        })
        .unwrap_err();
        assert_eq!(e.words, crate::w("mu_jf_not_in_time"));
        assert!(!e.password);
        assert_eq!(waits.get(), QUICK_CONNECT_TRIES - 1);
        assert_eq!(
            srv.calls.borrow()[0].1,
            Some(json!({"account": "a1", "code": "9"}))
        );
        // Plenty Connect refuses: its words, and whether the password is the way on
        let no_qc = p(
            vec!["music-accounts"],
            vec![(
                "/api/v1/music/accounts/link",
                Err((409, "no-quick-connect".into(), String::new())),
            )],
        );
        let e = sign_in_shared(&no_qc, &phone, &n, &s, None, "Sam", &|| ()).unwrap_err();
        assert!(e.password);
        let not_linked = p(
            vec!["music-accounts"],
            vec![(
                "/api/v1/music/accounts/link",
                Err((403, "not-linked".into(), String::new())),
            )],
        );
        let e = sign_in_shared(&not_linked, &phone, &n, &s, None, "Sam", &|| ()).unwrap_err();
        assert!(!e.password && e.words.contains("Plenty Connect web page"));
        // nothing reachable at all
        let none: std::sync::Arc<dyn plenty_sync::http::Http> = crate::fake::FakeHttp::with(&[]);
        let n = crate::sources::Net {
            http: &none,
            check: &crate::fake::any,
        };
        let e = sign_in_shared(&srv, &phone, &n, &s, None, "Sam", &|| ()).unwrap_err();
        assert!(!e.password && !e.words.is_empty());
    }
}
