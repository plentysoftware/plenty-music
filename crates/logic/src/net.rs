//! Every request Music makes: https, or plain http only to the person's own network (every address a name has must be
//! on it, checked on every request, cover and download: Plenty Core's `safe_to_connect`). No redirects are followed
//! (Plenty Core's network piece never follows one; a moved server is said plainly). A source is tried at its home
//! address first, then its away one.

use std::sync::Arc;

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
            NetProblem::Unreachable => "Can't reach the server right now".into(),
            NetProblem::HttpAway => crate::w("mu_http_away"),
            NetProblem::Status(s) => music::sources::problem_words(*s).into(),
            NetProblem::Moved => {
                "The server's address has moved. Check it in Music sources.".into()
            }
            NetProblem::Bad => "The server sent something that isn't music".into(),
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

/// Sends a source's request: its home address, then its away one when the home one can't be reached. An answer that
/// isn't 2xx is the server's problem (not tried again elsewhere). The base that answered comes back too.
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
        account.bases()
    };
    let mut last = NetProblem::Unreachable;
    for base in bases {
        let url = format!("{base}{}", req.path);
        let body = req.body.as_deref().map(|b| (b, req.content_type.as_str()));
        match send(http, &req.method, &url, &req.headers, body, check) {
            Ok((status, bytes)) if (200..300).contains(&status) || status == 207 => {
                return Ok((base, bytes))
            }
            Ok((status, _)) => return Err(NetProblem::Status(status)),
            Err(e @ NetProblem::Unreachable) | Err(e @ NetProblem::HttpAway) => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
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
