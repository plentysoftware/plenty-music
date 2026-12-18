//! SMB network folders (family answer 81; 0.20.4's "Network folder (SMB)"): a share on a NAS or a PC, through Plenty
//! Core's one SMB client for Files and Music (`plenty_shell::smb`, Core 0.33.0). The phone gives the client
//! ([`set`]); the logic walks a share for its songs, as a WebDAV folder is walked, and fetches a song to play or keep.
//!
//! A source's address is the share (`smb://nas.local/media`, or `\\nas\media` as Windows writes it), its Folder the
//! folder inside it that holds the music ("" for the share's top), its user and password the share's sign-in ("" for a
//! guest). A share away from home is encrypted by the client itself.

use std::path::Path;
use std::sync::OnceLock;

use music::model::Account;
use plenty_shell::smb::Address;

/// A file or folder on a share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its path inside the share, with "/" between folders.
    pub path: String,
    /// A folder.
    pub folder: bool,
    /// When it last changed (ms since 1970).
    pub modified: i64,
}

/// What the phone's SMB client does for Music. Its calls block on the network: never on the screen's thread.
pub trait Client: Send + Sync {
    /// A folder's contents ("" for the share's top), or the problem in plain words.
    fn list(&self, a: &Account, address: &Address, folder: &str) -> Result<Vec<Entry>, String>;
    /// Copies a file from the share into `to` on the phone.
    fn download(&self, a: &Account, address: &Address, path: &str, to: &Path)
        -> Result<(), String>;
}

static CLIENT: OnceLock<Box<dyn Client>> = OnceLock::new();

/// The phone's SMB client (once, at the start; none on a computer).
pub fn set(client: Box<dyn Client>) {
    let _ = CLIENT.set(client);
}

/// The phone's SMB client, if there is one.
pub fn client() -> Option<&'static dyn Client> {
    CLIENT.get().map(|c| c.as_ref())
}

/// The share a source is on, and the folder its music is in: the address's own folder, then the source's Folder
/// under it. 0.20.4 kept `smb://host` as the address and "share/folder" as the Folder: that reads the same. None when
/// there's no server or share.
pub fn address(a: &Account) -> Option<Address> {
    let extra = a
        .path
        .trim()
        .replace('\\', "/")
        .trim_matches('/')
        .to_string();
    let mut ad = match Address::parse(&a.url) {
        Some(mut ad) => {
            if !extra.is_empty() {
                ad.folder = if ad.folder.is_empty() {
                    extra
                } else {
                    format!("{}/{extra}", ad.folder.trim_end_matches('/'))
                };
            }
            ad
        }
        // 0.20.4's way: the share is the Folder's first part
        None => Address::parse(&format!(
            "{}/{extra}",
            a.url.trim().trim_end_matches(['/', '\\'])
        ))?,
    };
    if ad.user.is_empty() {
        ad.user = a.user.clone();
    }
    Some(ad)
}

/// A song's path inside the share, from its path under the source's folder (as its id and 0.20.4's).
pub fn full_path(ad: &Address, rel: &str) -> String {
    let rel = rel.trim_matches('/');
    if ad.folder.is_empty() {
        rel.to_string()
    } else {
        format!("{}/{rel}", ad.folder.trim_matches('/'))
    }
}

/// Every file under the source's folder, its path under that folder (folders walked down, at most `max_folders`).
pub fn walk(c: &dyn Client, a: &Account, max_folders: usize) -> Result<Vec<Entry>, String> {
    let ad = address(a).ok_or_else(|| crate::w("mu_smb_bad_address"))?;
    let base = ad.folder.trim_matches('/').to_string();
    let mut folders = vec![base.clone()];
    let mut files = Vec::new();
    let mut seen = 0usize;
    while let Some(f) = folders.pop() {
        seen += 1;
        if seen > max_folders {
            break;
        }
        for e in c.list(a, &ad, &f)? {
            if e.folder {
                if e.path != f && !e.path.is_empty() {
                    folders.push(e.path);
                }
            } else {
                let rel = if base.is_empty() {
                    e.path.trim_matches('/').to_string()
                } else {
                    e.path
                        .strip_prefix(&format!("{base}/"))
                        .unwrap_or(&e.path)
                        .to_string()
                };
                files.push(Entry { path: rel, ..e });
            }
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A made-up share: folder → its entries.
    struct Share(HashMap<String, Vec<Entry>>);
    impl Client for Share {
        fn list(&self, _a: &Account, _ad: &Address, folder: &str) -> Result<Vec<Entry>, String> {
            self.0
                .get(folder)
                .cloned()
                .ok_or_else(|| "no such folder".to_string())
        }
        fn download(
            &self,
            _a: &Account,
            _ad: &Address,
            _p: &str,
            _to: &Path,
        ) -> Result<(), String> {
            Ok(())
        }
    }

    fn e(path: &str, folder: bool) -> Entry {
        Entry {
            path: path.into(),
            folder,
            modified: 5,
        }
    }

    #[test]
    fn a_sources_share_and_folder() {
        let a = Account {
            kind: "smb".into(),
            url: r"\\nas.local\media".into(),
            path: "/Music/".into(),
            user: "sam".into(),
            ..Account::default()
        };
        let ad = address(&a).unwrap();
        assert_eq!(
            (ad.host.as_str(), ad.share.as_str(), ad.folder.as_str()),
            ("nas.local", "media", "Music")
        );
        assert_eq!(ad.user, "sam");
        let b = Account {
            url: "smb://nas/media/Audio".into(),
            path: "Albums".into(),
            ..Account::default()
        };
        assert_eq!(address(&b).unwrap().folder, "Audio/Albums");
        assert!(address(&Account {
            url: "smb://nas".into(),
            ..Account::default()
        })
        .is_none());
        // 0.20.4's: the host as the address, "share/folder" as the Folder
        let old = address(&Account {
            url: "smb://nas.local".into(),
            path: "media/Music".into(),
            ..Account::default()
        })
        .unwrap();
        assert_eq!(
            (old.share.as_str(), old.folder.as_str()),
            ("media", "Music")
        );
    }

    #[test]
    fn walking_a_share() {
        let share = Share(HashMap::from([
            (
                "Music".to_string(),
                vec![e("Music/Mira", true), e("Music/cover.jpg", false)],
            ),
            ("Music/Mira".to_string(), vec![e("Music/Mira/Night", true)]),
            (
                "Music/Mira/Night".to_string(),
                vec![e("Music/Mira/Night/01 Golden Hour.flac", false)],
            ),
        ]));
        let a = Account {
            kind: "smb".into(),
            url: "smb://nas/media/Music".into(),
            ..Account::default()
        };
        let files = walk(&share, &a, 100).unwrap();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        // paths under the source's folder, as 0.20.4 kept them
        assert!(paths.contains(&"Mira/Night/01 Golden Hour.flac"));
        assert!(paths.contains(&"cover.jpg"));
        let ad = address(&a).unwrap();
        assert_eq!(
            full_path(&ad, "Mira/Night/01 Golden Hour.flac"),
            "Music/Mira/Night/01 Golden Hour.flac"
        );
        // a folder that can't be listed says why
        let gone = Account {
            url: "smb://nas/media/Gone".into(),
            ..a.clone()
        };
        assert!(walk(&share, &gone, 100).is_err());
        // the walk stops at its limit
        assert!(walk(&share, &a, 1).unwrap().len() == 1);
    }
}
