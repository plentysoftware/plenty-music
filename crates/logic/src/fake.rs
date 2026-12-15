//! A made-up phone for the logic's tests: a fixed clock, fixed random bytes, a Keystore that "seals" by turning the
//! bytes around behind a mark (so tests see locked values are locked and open again), and a network of recorded
//! answers.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use plenty_sync::http::{Http, NetError, Request, Response};

use crate::phone::Phone;

/// The made-up phone.
pub struct FakePhone {
    dir: PathBuf,
    /// Now.
    pub now: Cell<i64>,
}

impl FakePhone {
    /// A phone whose app folder is `dir`.
    pub fn new(dir: &Path) -> FakePhone {
        FakePhone {
            dir: dir.to_path_buf(),
            now: Cell::new(1_765_000_000_000),
        }
    }
}

impl Phone for FakePhone {
    fn now(&self) -> i64 {
        self.now.get()
    }
    fn seed(&self) -> Vec<u8> {
        vec![7; 32]
    }
    fn app_dir(&self) -> Option<PathBuf> {
        Some(self.dir.clone())
    }
    fn open_sealed(&self, alias: &str, sealed: &[u8]) -> Option<Vec<u8>> {
        let rest = sealed.strip_prefix(alias.as_bytes())?;
        Some(rest.iter().rev().copied().collect())
    }
    fn seal(&self, alias: &str, plain: &[u8]) -> Option<Vec<u8>> {
        let mut v = alias.as_bytes().to_vec();
        v.extend(plain.iter().rev());
        Some(v)
    }
}

/// A network of recorded answers: the first answer whose address contains a key.
#[derive(Default)]
pub struct FakeHttp {
    /// (part of the address, status, body).
    pub answers: Vec<(String, u16, Vec<u8>)>,
    /// What was asked: (method, address).
    pub asked: Mutex<Vec<(String, String)>>,
}

impl FakeHttp {
    /// With these answers.
    pub fn with(answers: &[(&str, u16, &str)]) -> Arc<FakeHttp> {
        Arc::new(FakeHttp {
            answers: answers
                .iter()
                .map(|(a, s, b)| (a.to_string(), *s, b.as_bytes().to_vec()))
                .collect(),
            asked: Mutex::new(Vec::new()),
        })
    }
    /// The addresses asked.
    pub fn urls(&self) -> Vec<String> {
        self.asked
            .lock()
            .map(|v| v.iter().map(|(_, u)| u.clone()).collect())
            .unwrap_or_default()
    }
}

impl Http for FakeHttp {
    fn send(
        &self,
        request: Request<'_>,
        _sink: Option<&mut dyn std::io::Write>,
    ) -> Result<Response, NetError> {
        if let Ok(mut a) = self.asked.lock() {
            a.push((request.method.to_string(), request.url.clone()));
        }
        let hit = self
            .answers
            .iter()
            .find(|(k, _, _)| request.url.contains(k.as_str()));
        match hit {
            Some((_, status, body)) => Ok(Response {
                status: *status,
                length: Some(body.len() as u64),
                body: body.clone(),
                ..Response::default()
            }),
            None => Err(NetError::Unreachable),
        }
    }
}

/// Everything is allowed (tests have no network to check).
pub fn any(_url: &str) -> bool {
    true
}
