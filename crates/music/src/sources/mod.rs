//! The sources, as requests and answers (server APIs are facts, not code): what to ask each kind of server, and what
//! its answers mean. The app sends each request through Plenty Core's network piece (plain http only at home, checked
//! on every hop) and hands the answer back here. Nothing in here talks to the network.

pub mod jellyfin;
pub mod subsonic;
pub mod webdav;

use crate::model::Account;

/// One request to send.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Req {
    /// GET, POST, DELETE, PROPFIND.
    pub method: String,
    /// The path and query after the server's address (the app tries the home address, then the away one).
    pub path: String,
    /// Headers.
    pub headers: Vec<(String, String)>,
    /// The body (JSON or XML), if any.
    pub body: Option<Vec<u8>>,
    /// Its type.
    pub content_type: String,
}

impl Req {
    /// A GET.
    pub fn get(path: String, headers: Vec<(String, String)>) -> Req {
        Req {
            method: "GET".into(),
            path,
            headers,
            body: None,
            content_type: String::new(),
        }
    }
    /// With a JSON body.
    pub fn json(
        method: &str,
        path: String,
        headers: Vec<(String, String)>,
        body: &serde_json::Value,
    ) -> Req {
        Req {
            method: method.into(),
            path,
            headers,
            body: Some(body.to_string().into_bytes()),
            content_type: "application/json".into(),
        }
    }
}

/// What a source can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cap {
    /// Like songs (Jellyfin favourites, Subsonic stars).
    Like,
    /// Playlists.
    Playlists,
    /// Change playlists.
    EditPlaylists,
    /// Share a playlist with chosen people (Jellyfin).
    SharePlaylists,
    /// Public or private playlists (Navidrome).
    PublicPlaylists,
    /// A mix from a song.
    InstantMix,
    /// Lyrics.
    Lyrics,
    /// Plays reported.
    PlayReporting,
    /// Converting as it plays.
    Transcode,
}

/// What each kind can do (0.20.4's `caps`).
pub fn caps(kind: &str) -> Vec<Cap> {
    use Cap::*;
    match kind {
        "jellyfin" => vec![
            Like,
            Playlists,
            EditPlaylists,
            InstantMix,
            PlayReporting,
            Transcode,
            SharePlaylists,
            Lyrics,
        ],
        "emby" => vec![
            Like,
            Playlists,
            EditPlaylists,
            InstantMix,
            PlayReporting,
            Transcode,
        ],
        "subsonic" => vec![
            Like,
            Playlists,
            EditPlaylists,
            PublicPlaylists,
            InstantMix,
            Lyrics,
            PlayReporting,
            Transcode,
        ],
        _ => vec![],
    }
}

/// Why something isn't there, for the ⓘ beside it (0.20.4's `whyNot`).
pub fn why_not(kind: &str, cap: Cap) -> String {
    let server = Account::kind_name(kind);
    match cap {
        Cap::SharePlaylists if kind == "subsonic" => format!("{server} can only make a playlist public (everyone on the server sees it) or private. It can't share with chosen people."),
        Cap::SharePlaylists => format!("{server} doesn't let a playlist be shared with chosen people. Jellyfin does."),
        Cap::Lyrics => format!("{server} doesn't send lyrics."),
        Cap::InstantMix => format!("{server} can't make a mix from a song."),
        Cap::Like => format!("Liked songs are saved on the server, and {server} has nowhere to keep them."),
        Cap::Playlists | Cap::EditPlaylists => format!("Playlists are saved on the server, and {server} has nowhere to keep them. Make playlists in a server source instead."),
        _ => format!("{server} can't do that."),
    }
}

/// An ISO time as ms since 1970 (0 when it can't be read), as 0.20.4's `isoToMs`.
pub fn iso_to_ms(s: &str) -> i64 {
    let t = s.trim();
    if t.is_empty() {
        return 0;
    }
    if let Ok(ts) = t.parse::<jiff::Timestamp>() {
        return ts.as_millisecond();
    }
    // no zone: UTC, as 0.20.4 (more than 9 decimals cut)
    let cut = match t.find('.') {
        Some(dot) => {
            let digits: String = t
                .get(dot + 1..)
                .unwrap_or("")
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            format!(
                "{}.{}",
                t.get(..dot).unwrap_or(""),
                digits.chars().take(3).collect::<String>()
            )
        }
        None => t.to_string(),
    };
    format!("{cut}Z")
        .parse::<jiff::Timestamp>()
        .map(|x| x.as_millisecond())
        .unwrap_or(0)
}

/// A server's problem in plain words, from its status (0.20.4's `Library.friendly` for HTTP answers).
pub fn problem_words(status: u16) -> &'static str {
    match status {
        401 | 403 => "The server didn't accept the sign-in. Check the user name and password.",
        404 => "The server doesn't have that. Check the address.",
        500..=599 => "The server had a problem. Try again later.",
        _ => "The server said no",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(iso_to_ms("1970-01-01T00:00:01.000Z"), 1000);
        assert_eq!(iso_to_ms("1970-01-01T00:00:01.1234567"), 1123);
        assert_eq!(iso_to_ms("1970-01-01T01:00:00+01:00"), 0);
        assert_eq!(iso_to_ms(""), 0);
        assert_eq!(iso_to_ms("rubbish"), 0);
    }

    #[test]
    fn whys() {
        assert!(why_not("webdav", Cap::Playlists)
            .starts_with("Playlists are saved on the server, and WebDAV folder"));
        assert!(caps("emby").iter().all(|c| *c != Cap::Lyrics));
    }
}
