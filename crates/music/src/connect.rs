//! Plenty Connect's music parts (0.20.4's `MusicConnect`, `ServerFeatures`, `LinkedAccounts`): config, requests to
//! Lidarr, links, finds, linked Jellyfin accounts, and the server's features (never version numbers).

use serde_json::{json, Value};

use crate::json;
use crate::listen::Found;

/// Signing in to the household's Jellyfin through Plenty Connect.
pub const MUSIC_ACCOUNTS: &str = "music-accounts";
/// Carry on elsewhere.
pub const NOW_PLAYING: &str = "nowplaying";
/// "It's here" for requests (handover §6.6; the server doesn't have it yet).
pub const REQUESTS_READY: &str = "music.requests.ready";
/// Features are asked again after this long.
pub const FEATURES_EVERY_MS: i64 = 6 * 3_600_000;
/// The config is kept this long.
pub const CONFIG_EVERY_MS: i64 = 600_000;

/// What the household's server offers for music.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// Lidarr requests.
    pub requests: bool,
    /// Whole-artist requests.
    pub whole_artist: bool,
    /// An admin approves requests first.
    pub approval: bool,
    /// The household's Music Assistant: (address, token).
    pub music_assistant: Option<(String, String)>,
    /// "Open in" links.
    pub links: bool,
    /// Why not, in the server's words.
    pub why: Option<String>,
}

/// `GET /api/v1/music/config`'s answer.
pub fn config(v: &Value) -> Config {
    let Some(o) = v.as_object() else {
        return Config::default();
    };
    let ma = json::o(o, "musicAssistant").and_then(|m| {
        let (u, t) = (json::s(m, "url"), json::s(m, "token"));
        (!u.is_empty() && !t.is_empty()).then_some((u, t))
    });
    Config {
        requests: json::b(o, "requests"),
        whole_artist: json::b(o, "wholeArtist"),
        approval: json::b(o, "approval"),
        music_assistant: ma,
        links: json::b(o, "links"),
        why: Some(json::s(o, "why")).filter(|w| !w.is_empty()),
    }
}

/// A request's body: kind is song, album or artist.
pub fn request_body(kind: &str, title: &str, artist: &str, album: &str, isrc: &str) -> Value {
    json!({"kind": kind, "title": title, "artist": artist, "album": album, "isrc": isrc})
}

/// One of the person's requests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Request {
    /// Title.
    pub title: String,
    /// Artist.
    pub artist: String,
    /// song, album or artist.
    pub kind: String,
    /// Its status in the server's words (pending, approved, ready…).
    pub status: String,
    /// When asked.
    pub at: i64,
    /// When it arrived (servers with `music.requests.ready`).
    pub ready_at: i64,
}

/// `GET /api/v1/music/requests`'s answer.
pub fn requests(v: &Value) -> Vec<Request> {
    v.as_object()
        .map(|o| {
            json::objs(o, "requests")
                .map(|r| Request {
                    title: json::s(r, "title"),
                    artist: json::s(r, "artist"),
                    kind: json::s(r, "kind"),
                    status: json::s(r, "status"),
                    at: json::s(r, "at")
                        .parse()
                        .unwrap_or_else(|_| json::i(r, "at")),
                    ready_at: json::i(r, "readyAt"),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Requests that arrived since `since` (for "It's here").
pub fn arrived_since(list: &[Request], since: i64) -> Vec<&Request> {
    list.iter()
        .filter(|r| r.status == "ready" && r.ready_at > since)
        .collect()
}

/// A links lookup's body.
pub fn links_body(f: &Found) -> Value {
    let link = |k: &str| {
        f.links
            .iter()
            .find(|(x, _)| x == k)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    json!({"title": f.title, "artist": f.artist, "isrc": f.isrc, "appleMusic": link("appleMusic"), "spotify": link("spotify")})
}

/// A links lookup's answer.
pub fn links_answer(v: &Value) -> Vec<(String, String)> {
    v.as_object()
        .and_then(|o| json::o(o, "links"))
        .map(|l| {
            l.iter()
                .filter_map(|(k, v)| {
                    v.as_str()
                        .filter(|s| !s.is_empty())
                        .map(|s| (k.clone(), s.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The finds in `GET /api/v1/music/finds`.
pub fn finds(v: &Value) -> Vec<Found> {
    v.as_object()
        .map(|o| json::objs(o, "finds").map(Found::from_server).collect())
        .unwrap_or_default()
}

/// The features in the server's hello.
pub fn features(hello: &Value) -> Vec<String> {
    hello
        .as_object()
        .map(|o| json::strings(o, "features"))
        .unwrap_or_default()
}

/// A sign-in refusal through Plenty Connect, in words, and whether typing a password is the way on (0.20.4's
/// `LinkedAccounts.refusal`, its words); None when it's the server's own trouble.
pub fn refusal(code: &str, status: u16, message: Option<&str>) -> Option<(String, bool)> {
    let msg = |d: &str| message.filter(|m| !m.is_empty()).unwrap_or(d).to_string();
    match code {
        "no-quick-connect" => Some((msg("This music server has no Quick Connect: type your password once."), true)),
        "quick-connect-failed" => Some((msg("Jellyfin didn't approve the sign-in. Type your password once instead (the rest is filled in)."), true)),
        "quick-connect-off" => Some(("Quick Connect is off on Jellyfin, so you can't sign in without a password. An admin can turn it on (Jellyfin › Dashboard › General), or type your password once.".into(), true)),
        "not-linked" => Some(("An admin hasn't said which user you are on this music server yet. Ask them to, on the Plenty Connect web page (Music tab › People).".into(), false)),
        "taken" => Some(("Someone else in your household is already that user. Ask an admin if that's wrong.".into(), false)),
        _ if status == 429 => Some(("Too many tries. Wait a minute and try again.".into(), false)),
        _ => None,
    }
}

/// Someone on a music server (a Jellyfin or Emby user).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerUser {
    /// The server's id for them.
    pub id: String,
    /// Their name there.
    pub name: String,
}

/// A music server set up once on Plenty Connect (0.20.4's `LinkedAccounts.Shared`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedServer {
    /// Plenty Connect's id for it.
    pub id: String,
    /// jellyfin or emby.
    pub kind: String,
    /// Its name.
    pub name: String,
    /// The home address.
    pub url: String,
    /// The away address.
    pub away_url: String,
    /// The user this person is linked to, when an admin (or they) chose already.
    pub me: Option<ServerUser>,
    /// The users a person may pick from, when the admin allows it.
    pub users: Vec<ServerUser>,
    /// People may pick which user they are.
    pub self_pick: bool,
    /// The server has Quick Connect turned on.
    pub quick_connect: bool,
}

impl SharedServer {
    /// Whether this phone signs in with no password: Jellyfin with Quick Connect (Emby has none).
    pub fn no_password(&self) -> bool {
        self.kind == "jellyfin" && self.quick_connect
    }

    /// Whether `a` is this server already (its home or away address, either way round).
    pub fn is(&self, a: &crate::model::Account) -> bool {
        let same = |x: &str, y: &str| {
            !x.is_empty()
                && x.trim_end_matches('/')
                    .eq_ignore_ascii_case(y.trim_end_matches('/'))
        };
        a.kind == self.kind
            && (same(a.url.as_str(), self.url.as_str())
                || same(a.away_url.as_str(), self.url.as_str()))
    }
}

/// `GET /api/v1/music/accounts`'s answer.
pub fn shared_servers(v: &Value) -> Vec<SharedServer> {
    let user = |u: &json::Obj| ServerUser {
        id: json::s(u, "id"),
        name: json::s(u, "name"),
    };
    v.as_object()
        .map(|o| {
            json::objs(o, "accounts")
                .map(|a| {
                    let kind = json::s(a, "kind");
                    let name = json::s(a, "name");
                    SharedServer {
                        id: json::s(a, "id"),
                        kind: if kind.is_empty() {
                            "jellyfin".into()
                        } else {
                            kind
                        },
                        name: if name.is_empty() {
                            "Jellyfin".into()
                        } else {
                            name
                        },
                        url: json::s(a, "url"),
                        away_url: json::s(a, "awayUrl"),
                        me: json::o(a, "me").map(user).filter(|u| !u.id.is_empty()),
                        users: json::objs(a, "users").map(user).collect(),
                        self_pick: json::b(a, "selfPick"),
                        quick_connect: json::b(a, "quickConnect"),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `POST /api/v1/music/accounts/link`'s body: approve this Quick Connect code for the person (or the user they
/// picked).
pub fn link_body(account: &str, code: &str, user_id: Option<&str>) -> Value {
    let mut b = serde_json::Map::new();
    b.insert("account".into(), json!(account));
    b.insert("code".into(), json!(code));
    if let Some(u) = user_id {
        b.insert("userId".into(), json!(u));
    }
    Value::Object(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config() {
        let c = config(
            &json!({"requests":true,"approval":true,"musicAssistant":{"url":"http://ma:8095","token":"t"},"links":true}),
        );
        assert!(c.requests && c.approval && c.links && !c.whole_artist);
        assert_eq!(
            c.music_assistant,
            Some(("http://ma:8095".into(), "t".into()))
        );
        assert_eq!(config(&json!(null)), Config::default());
    }

    #[test]
    fn requests_and_ready() {
        let r = requests(
            &json!({"requests":[{"title":"A","artist":"B","kind":"album","status":"ready","at":"5","readyAt":10},{"title":"C","status":"pending","at":7}]}),
        );
        assert_eq!(r[0].at, 5);
        assert_eq!(r[1].at, 7);
        assert_eq!(arrived_since(&r, 9).len(), 1);
        assert!(arrived_since(&r, 10).is_empty());
    }

    #[test]
    fn sign_in_words() {
        assert!(refusal("no-quick-connect", 409, None).unwrap().1);
        assert_eq!(
            refusal("quick-connect-failed", 409, Some("Jellyfin said no"))
                .unwrap()
                .0,
            "Jellyfin said no"
        );
        assert!(!refusal("not-linked", 403, None).unwrap().1);
        assert!(!refusal("taken", 403, None).unwrap().1);
        assert!(refusal("quick-connect-off", 403, None).unwrap().1);
        assert!(refusal("", 429, None)
            .unwrap()
            .0
            .starts_with("Too many tries"));
        assert!(refusal("server", 500, None).is_none());
        assert!(refusal("", 0, None).is_none());
    }

    #[test]
    fn shared_servers_read() {
        let v = json!({"accounts": [
            {"id": "a1", "kind": "jellyfin", "name": "Home", "url": "http://jf.home:8096/", "awayUrl": "https://jf.example.org",
             "me": {"id": "u1", "name": "Sam"}, "users": [], "selfPick": false, "quickConnect": true},
            {"id": "a2", "kind": "emby", "url": "http://emby.home", "me": {"id": ""},
             "users": [{"id": "u2", "name": "Alex"}, {"id": "u3", "name": "Jo"}], "selfPick": true},
            {"id": "a3"}
        ]});
        let s = shared_servers(&v);
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].me.as_ref().map(|u| u.name.as_str()), Some("Sam"));
        assert!(s[0].no_password());
        assert_eq!(s[1].me, None);
        assert_eq!(s[1].users.len(), 2);
        assert!(s[1].self_pick && !s[1].no_password());
        assert_eq!(
            (s[2].kind.as_str(), s[2].name.as_str()),
            ("jellyfin", "Jellyfin")
        );
        assert!(shared_servers(&json!(null)).is_empty());
        let mut a = crate::model::Account {
            kind: "jellyfin".into(),
            url: "http://JF.home:8096".into(),
            ..Default::default()
        };
        assert!(s[0].is(&a));
        a.url = "http://other".into();
        a.away_url = "http://jf.home:8096".into();
        assert!(s[0].is(&a));
        a.kind = "emby".into();
        assert!(!s[0].is(&a));
    }

    #[test]
    fn the_link_body() {
        assert_eq!(
            link_body("a1", "123456", None),
            json!({"account": "a1", "code": "123456"})
        );
        assert_eq!(
            link_body("a1", "123456", Some("u2")),
            json!({"account": "a1", "code": "123456", "userId": "u2"})
        );
    }
}
