//! WebDAV folders, as 0.20.4 reads them: PROPFIND with depth 1 folder by folder, every audio file listed (the ones a
//! phone can't play counted as skipped), songs named from their tags, else from their folders and file names.

use base64::Engine;
use quick_xml::events::Event;
use quick_xml::Reader;

use super::Req;
use crate::formats;
use crate::listen::enc;
use crate::model::Account;

/// One thing in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its path under the source's folder (decoded).
    pub path: String,
    /// A folder.
    pub folder: bool,
    /// Its size.
    pub size: i64,
    /// When it last changed (ms).
    pub modified: i64,
}

/// The source's folder address.
pub fn root(a: &Account) -> String {
    let p = a.path.trim_matches('/');
    let base = a.address().trim_end_matches('/');
    if p.is_empty() {
        format!("{base}/")
    } else {
        format!(
            "{base}/{}/",
            p.split('/').map(enc).collect::<Vec<_>>().join("/")
        )
    }
}

/// A file's address under the folder.
pub fn file_url(a: &Account, path: &str) -> String {
    format!(
        "{}{}",
        root(a),
        path.trim_matches('/')
            .split('/')
            .map(enc)
            .collect::<Vec<_>>()
            .join("/")
    )
}

/// The sign-in header (Basic), when there's a user.
pub fn auth(a: &Account) -> Vec<(String, String)> {
    if a.user.is_empty() {
        return vec![];
    }
    let b = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", a.user, a.password));
    vec![("Authorization".into(), format!("Basic {b}"))]
}

/// PROPFIND for one folder (path under the source's folder; the request's path is the full address).
pub fn list(a: &Account, folder: &str) -> Req {
    let url = if folder.trim_matches('/').is_empty() {
        root(a)
    } else {
        format!("{}/", file_url(a, folder))
    };
    let mut headers = auth(a);
    headers.push(("Depth".into(), "1".into()));
    Req {
        method: "PROPFIND".into(),
        path: url,
        headers,
        body: Some(br#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontentlength/><d:getlastmodified/></d:prop></d:propfind>"#.to_vec()),
        content_type: "application/xml".into(),
    }
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b.get(i) == Some(&b'%') {
            if let Some(h) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(h);
                i += 3;
                continue;
            }
        }
        out.push(b.get(i).copied().unwrap_or(b'?'));
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn http_date(s: &str) -> i64 {
    jiff::fmt::rfc2822::parse(s.trim())
        .map(|z| z.timestamp().as_millisecond())
        .unwrap_or(0)
}

/// The folder's answer: what's in it (the folder itself left out). Entities are refused: a crafted answer can't expand
/// itself.
pub fn entries(a: &Account, xml: &str) -> Vec<Entry> {
    if xml.to_ascii_lowercase().contains("<!entity") {
        return vec![];
    }
    let root_path = {
        let r = root(a);
        let after_scheme = r.split_once("://").map(|(_, x)| x).unwrap_or(&r);
        pct_decode(after_scheme.split_once('/').map(|(_, p)| p).unwrap_or(""))
    };
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    let (mut href, mut folder, mut size, mut modified) = (String::new(), false, 0i64, 0i64);
    let mut field = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_lowercase();
                match name.as_str() {
                    "response" => {
                        href.clear();
                        folder = false;
                        size = 0;
                        modified = 0;
                    }
                    "collection" => folder = true,
                    _ => {}
                }
                field = name;
            }
            Ok(Event::Text(t)) => {
                let text = t.unescape().map(|c| c.into_owned()).unwrap_or_default();
                match field.as_str() {
                    "href" => href.push_str(&text),
                    "getcontentlength" => size = text.trim().parse().unwrap_or(0),
                    "getlastmodified" => modified = http_date(&text),
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                if String::from_utf8_lossy(e.local_name().as_ref()).eq_ignore_ascii_case("response")
                {
                    let full = pct_decode(href.trim());
                    let path_only = full
                        .split_once("://")
                        .map(|(_, x)| x.split_once('/').map(|(_, p)| p).unwrap_or(""))
                        .unwrap_or(full.trim_start_matches('/'));
                    let rel = path_only
                        .trim_start_matches('/')
                        .strip_prefix(root_path.trim_start_matches('/'))
                        .unwrap_or(path_only)
                        .trim_matches('/');
                    if !rel.is_empty() {
                        out.push(Entry {
                            path: rel.to_string(),
                            folder,
                            size,
                            modified,
                        });
                    }
                }
                field.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// A song's names from where it sits when it has no tags: (artist, album, track number, title) from
/// `Artist/Album/01 Title.flac`.
pub fn names_from_path(path: &str) -> (String, String, i64, String) {
    let parts: Vec<&str> = path.split('/').collect();
    let file = parts.last().copied().unwrap_or("");
    let stem = file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file);
    let (n, title) = formats::split_name(stem);
    let album = if parts.len() >= 2 {
        parts.get(parts.len() - 2).copied().unwrap_or("")
    } else {
        ""
    };
    let artist = if parts.len() >= 3 {
        parts.get(parts.len() - 3).copied().unwrap_or("")
    } else {
        ""
    };
    (artist.to_string(), album.to_string(), n, title)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc() -> Account {
        Account {
            url: "https://nas.example.com/dav/".into(),
            path: "/Music/".into(),
            user: "me".into(),
            password: "pw".into(),
            ..Account::default()
        }
    }

    #[test]
    fn addresses() {
        let a = acc();
        assert_eq!(root(&a), "https://nas.example.com/dav/Music/");
        assert_eq!(
            file_url(&a, "A B/01 x.flac"),
            "https://nas.example.com/dav/Music/A%20B/01%20x.flac"
        );
        assert_eq!(auth(&a)[0].1, "Basic bWU6cHc=");
        assert_eq!(list(&a, "").method, "PROPFIND");
    }

    #[test]
    fn a_recorded_listing() {
        let xml = r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:">
<d:response><d:href>/dav/Music/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>
<d:response><d:href>/dav/Music/Mira%20Vale/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>
<d:response><d:href>https://nas.example.com/dav/Music/01%20Song.flac</d:href><d:propstat><d:prop><d:resourcetype/><d:getcontentlength>1234</d:getcontentlength><d:getlastmodified>Tue, 02 Jan 2024 03:04:05 GMT</d:getlastmodified></d:prop></d:propstat></d:response>
</d:multistatus>"#;
        let e = entries(&acc(), xml);
        assert_eq!(e.len(), 2);
        assert_eq!(
            e[0],
            Entry {
                path: "Mira Vale".into(),
                folder: true,
                size: 0,
                modified: 0
            }
        );
        assert_eq!(e[1].path, "01 Song.flac");
        assert_eq!(e[1].size, 1234);
        assert_eq!(e[1].modified, 1_704_164_645_000);
        assert!(entries(&acc(), "<!DOCTYPE x [<!ENTITY a \"b\">]><x/>").is_empty());
    }

    #[test]
    fn names() {
        assert_eq!(
            names_from_path("Mira Vale/Night/01 Golden Hour.flac"),
            ("Mira Vale".into(), "Night".into(), 1, "Golden Hour".into())
        );
    }
}
