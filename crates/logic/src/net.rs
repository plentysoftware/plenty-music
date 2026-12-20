//! Every request Music makes: https, or plain http only to the person's own network (every address a name has must be
//! on it, checked on every request, cover and download: Plenty Core's `safe_to_connect`). No redirects are followed
//! (Plenty Core's network piece never follows one; a moved server is said plainly). A source is tried at the address
//! that answered last, then its other one: either address alone is enough, and any failure at one tries the other.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use music::model::Account;
use music::sources::Req;
use plenty_sync::http::{Body, Http, Request, AWAY_TIMEOUT};
use serde_json::Value;

/// Music's agent.
pub const AGENT: &str = "PlentyMusic (+https://github.com/plentysoftware/plenty-music)";
/// The biggest answer read in memory (a whole library page): 64 MB.
pub const MAX_ANSWER: usize = 64 * 1024 * 1024;

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetProblem {
    /// No connection, or the server couldn't be reached at any of its addresses.
    Unreachable,
    /// The address is plain http away from home.
    HttpAway,
    /// The server answered with this status.
    Status(u16),
    /// A moved address (redirects aren't followed).
    Moved,
    /// The answer was too big or not what was asked for.
    Bad,
}

impl NetProblem {
    /// In plain words.
    pub fn words(&self) -> String {
        match self {
            NetProblem::Unreachable => crate::w("mu_net_unreachable"),
            NetProblem::HttpAway => crate::w("mu_http_away"),
            NetProblem::Status(s) => music::sources::problem_words(*s),
            NetProblem::Moved => crate::w("mu_net_moved"),
            NetProblem::Bad => crate::w("mu_net_bad"),
        }
    }
}

/// Whether a request may go to `url`.
pub fn allowed(url: &str) -> bool {
    plenty_sync::net::safe_to_connect(url, &plenty_sync::net::system_resolve)
}

/// Sends one request to a whole address: the answer's status and bytes.
pub fn send(
    http: &Arc<dyn Http>,
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<(&[u8], &str)>,
    check: &dyn Fn(&str) -> bool,
) -> Result<(u16, Vec<u8>), NetProblem> {
    if !check(url) {
        return Err(NetProblem::HttpAway);
    }
    let mut h: Vec<(&'static str, String)> = vec![("User-Agent", AGENT.into())];
    for (k, v) in headers {
        // the header names Music sends (the network piece takes 'static names)
        let name: &'static str = match k.as_str() {
            "Authorization" => "Authorization",
            "X-Emby-Authorization" => "X-Emby-Authorization",
            "X-Emby-Token" => "X-Emby-Token",
            "X-MediaBrowser-Token" => "X-MediaBrowser-Token",
            "Depth" => "Depth",
            "Content-Language" => "Content-Language",
            "Accept" => "Accept",
            "SOAPACTION" => "SOAPACTION",
            _ => continue,
        };
        h.push((name, v.clone()));
    }
    if let Some((_, kind)) = body {
        h.push(("Content-Type", kind.to_string()));
    }
    let r = http
        .send(
            Request {
                method,
                url: url.to_string(),
                headers: h,
                body: Body::Bytes(body.map_or(&[][..], |b| b.0)),
                connect_timeout: AWAY_TIMEOUT,
            },
            None,
        )
        .map_err(|_| NetProblem::Unreachable)?;
    if (300..400).contains(&r.status) {
        return Err(NetProblem::Moved);
    }
    if r.body.len() > MAX_ANSWER {
        return Err(NetProblem::Bad);
    }
    Ok((r.status, r.body))
}

/// An address as typed into Add a music source, made whole: `https://` added when no scheme was typed (`http://` for
/// a name or number on your own network, where servers like Jellyfin and Navidrome start out on plain http), spaces
/// and the last `/` taken off. Empty stays empty; a network folder (SMB) is left as typed.
pub fn typed_address(kind: &str, text: &str) -> String {
    let t = text.trim().trim_end_matches('/');
    if t.is_empty() || kind == "smb" || t.contains("://") {
        return t.to_string();
    }
    let host = t.split(['/', '?', '#']).next().unwrap_or(t);
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(v6),
        None => host.rsplit_once(':').map_or(host, |(h, port)| {
            if port.chars().all(|c| c.is_ascii_digit()) {
                h
            } else {
                host
            }
        }),
    };
    if plenty_sync::net::is_local(host) {
        format!("http://{t}")
    } else {
        format!("https://{t}")
    }
}

fn answered() -> &'static Mutex<HashMap<String, String>> {
    static A: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    A.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The addresses to try for a source: the one that answered last first (home or away), then the other.
pub fn bases(account: &Account) -> Vec<String> {
    let mut v = account.bases();
    let last = answered()
        .lock()
        .ok()
        .and_then(|m| m.get(&account.id).cloned());
    if let Some(at) = last.and_then(|l| v.iter().position(|b| *b == l)) {
        let b = v.remove(at);
        v.insert(0, b);
    }
    v
}

/// Notes the address a source answered at, so the next request goes there first.
pub fn remember(account: &Account, base: &str) {
    if base.is_empty() {
        return;
    }
    if let Ok(mut m) = answered().lock() {
        m.insert(account.id.clone(), base.to_string());
    }
}

/// Sends a source's request: at the address that answered last, then the other one. Any failure at one address (no
/// answer, plain http away from home, a moved address, or an answer that isn't the server's, such as another
/// network's router or a sign-in page) tries the other. The base that answered comes back too, and is remembered.
/// When neither works, the problem said is the one from the server that answered, if any did.
pub fn to_source(
    http: &Arc<dyn Http>,
    account: &Account,
    req: &Req,
    check: &dyn Fn(&str) -> bool,
) -> Result<(String, Vec<u8>), NetProblem> {
    let full = req.path.starts_with("http://") || req.path.starts_with("https://");
    let bases = if full {
        vec![String::new()]
    } else {
        bases(account)
    };
    let mut first: Option<NetProblem> = None;
    let mut last = NetProblem::Unreachable;
    for base in bases {
        let url = format!("{base}{}", req.path);
        let body = req.body.as_deref().map(|b| (b, req.content_type.as_str()));
        let problem = match send(http, &req.method, &url, &req.headers, body, check) {
            Ok((status, bytes)) if (200..300).contains(&status) || status == 207 => {
                remember(account, &base);
                return Ok((base, bytes));
            }
            Ok((status, _)) => NetProblem::Status(status),
            Err(e) => e,
        };
        if !matches!(problem, NetProblem::Unreachable | NetProblem::HttpAway) && first.is_none() {
            first = Some(problem.clone());
        }
        last = problem;
    }
    Err(first.unwrap_or(last))
}

/// The same, read as JSON (Null for an empty answer).
pub fn json_from_source(
    http: &Arc<dyn Http>,
    account: &Account,
    req: &Req,
    check: &dyn Fn(&str) -> bool,
) -> Result<(String, Value), NetProblem> {
    let (base, bytes) = to_source(http, account, req, check)?;
    if bytes.is_empty() {
        return Ok((base, Value::Null));
    }
    serde_json::from_slice(&bytes)
        .map(|v| (base, v))
        .map_err(|_| NetProblem::Bad)
}

/// A GET of JSON from a whole address (MusicBrainz, LRCLIB, Odesli).
pub fn get_json(
    http: &Arc<dyn Http>,
    url: &str,
    check: &dyn Fn(&str) -> bool,
) -> Result<Value, NetProblem> {
    let (status, bytes) = send(
        http,
        "GET",
        url,
        &[("Accept".into(), "application/json".into())],
        None,
        check,
    )?;
    if !(200..300).contains(&status) {
        return Err(NetProblem::Status(status));
    }
    serde_json::from_slice(&bytes).map_err(|_| NetProblem::Bad)
}

/// A POST to a whole address, the answer as JSON (Shazam, AudD, ACRCloud).
pub fn post(
    http: &Arc<dyn Http>,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
    kind: &str,
    check: &dyn Fn(&str) -> bool,
) -> Result<Value, NetProblem> {
    let (status, bytes) = send(http, "POST", url, headers, Some((body, kind)), check)?;
    if !(200..300).contains(&status) {
        return Err(NetProblem::Status(status));
    }
    serde_json::from_slice(&bytes).map_err(|_| NetProblem::Bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_address_is_made_whole() {
        assert_eq!(
            typed_address("jellyfin", " music.example.com/ "),
            "https://music.example.com"
        );
        assert_eq!(
            typed_address("jellyfin", "192.168.1.20:8096"),
            "http://192.168.1.20:8096"
        );
        assert_eq!(typed_address("subsonic", "nas:4533"), "http://nas:4533");
        assert_eq!(
            typed_address("webdav", "files.example.com/dav/music"),
            "https://files.example.com/dav/music"
        );
        assert_eq!(
            typed_address("emby", "http://emby.home:8096/"),
            "http://emby.home:8096"
        );
        assert_eq!(typed_address("jellyfin", "  "), "");
        assert_eq!(typed_address("smb", "nas/Music"), "nas/Music");
    }

    #[test]
    fn any_failure_at_home_tries_away() {
        let a = Account {
            id: "net-test-fallback".into(),
            url: "http://192.168.1.20:8096".into(),
            away_url: "https://music.example.com".into(),
            ..Account::default()
        };
        // something else answers at the home address while away (another network's router): away is tried
        let http: Arc<dyn Http> = crate::fake::FakeHttp::with(&[
            ("192.168.1.20:8096/System/Info/Public", 404, ""),
            (
                "music.example.com/System/Info/Public",
                200,
                r#"{"ServerName":"Home"}"#,
            ),
        ]);
        let req = Req::get("/System/Info/Public".into(), vec![]);
        let (base, v) = json_from_source(&http, &a, &req, &crate::fake::any).unwrap();
        assert_eq!(base, "https://music.example.com");
        assert_eq!(v["ServerName"], "Home");
        // only the away address typed
        let away_only = Account {
            id: "net-test-away-only".into(),
            url: String::new(),
            ..a.clone()
        };
        let (base, _) = json_from_source(&http, &away_only, &req, &crate::fake::any).unwrap();
        assert_eq!(base, "https://music.example.com");
        // neither works: the server that answered says what's wrong
        let http: Arc<dyn Http> =
            crate::fake::FakeHttp::with(&[("192.168.1.20:8096/System/Info/Public", 401, "")]);
        let e = json_from_source(&http, &a, &req, &crate::fake::any).unwrap_err();
        assert_eq!(e, NetProblem::Status(401));
    }

    #[test]
    fn the_address_that_answered_goes_first() {
        let a = Account {
            id: "net-test-order".into(),
            url: "http://192.168.1.20:8096".into(),
            away_url: "https://music.example.com".into(),
            ..Account::default()
        };
        assert_eq!(bases(&a)[0], "http://192.168.1.20:8096");
        remember(&a, "https://music.example.com");
        assert_eq!(
            bases(&a),
            vec!["https://music.example.com", "http://192.168.1.20:8096"]
        );
    }
}
