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
/// `LinkedAccounts.refusal`); None when it's the server's own trouble.
pub fn refusal(code: &str, status: u16, message: Option<&str>) -> Option<(String, bool)> {
    let msg = |d: &str| message.filter(|m| !m.is_empty()).unwrap_or(d).to_string();
    match code {
        "no-quick-connect" => Some((msg("The household's Jellyfin has Quick Connect turned off. Sign in with your password instead."), true)),
        "quick-connect-failed" => Some((msg("Jellyfin didn't sign you in. Sign in with your password instead."), true)),
        "quick-connect-off" => Some((msg("Quick Connect is off on the household's Jellyfin. Sign in with your password instead."), true)),
        "not-linked" => Some((msg("Your household admin hasn't linked you to a Jellyfin user yet."), false)),
        "taken" => Some((msg("That Jellyfin user is someone else's in your household."), false)),
        _ if status >= 500 => None,
        _ => Some((msg("Plenty Connect couldn't sign you in."), false)),
    }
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
        assert!(refusal("server", 500, None).is_none());
    }
}
