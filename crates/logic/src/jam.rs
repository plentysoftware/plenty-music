//! Jam's little web server (0.20.4's `Jam`): it listens only on the Wi-Fi address, a few guests at a time, and
//! answers from a copy of what the screen's thread shares ([`Shared`]). Songs guests add and skips go back to the
//! screen's thread through `tell`.

use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use music::jam::{self, Guests, Request};
use serde_json::json;

/// What the server answers from (kept up to date by the screen's thread).
#[derive(Debug, Clone, Default)]
pub struct Shared {
    /// The one-time key.
    pub key: String,
    /// Songs to search: (key, title, artist, album).
    pub songs: Vec<(String, String, String, String)>,
    /// Playing now ("Title · Artist").
    pub now: String,
    /// Up next: (key, title, artist).
    pub next: Vec<(String, String, String)>,
    /// Guests may skip.
    pub can_skip: bool,
    /// Songs each guest can add.
    pub max_each: i64,
    /// Who added what.
    pub guests: Guests,
    /// The last time a guest did anything.
    pub last_seen: i64,
}

/// What a guest did, for the screen's thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// A song to add (its key).
    Add(String),
    /// Skip the song playing.
    Skip,
}

/// A running Jam.
pub struct Running {
    /// Its address for guests (with the key).
    pub address: String,
    /// What it answers from.
    pub shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
}

impl Running {
    /// Ends the Jam.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

fn lock(s: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts a Jam on the Wi-Fi address `ip`. `tell` is called (on the server's thread) for each song added and skip.
pub fn start(
    ip: IpAddr,
    key: String,
    now: impl Fn() -> i64 + Send + Sync + 'static,
    tell: impl Fn(Told) + Send + Sync + 'static,
) -> Option<Running> {
    let listener = TcpListener::bind((ip, jam::PORT))
        .or_else(|_| TcpListener::bind((ip, 0)))
        .ok()?;
    let port = listener.local_addr().ok()?.port();
    let _ = listener.set_nonblocking(true);
    let shared = Arc::new(Mutex::new(Shared {
        key: key.clone(),
        max_each: 3,
        ..Shared::default()
    }));
    let stop = Arc::new(AtomicBool::new(false));
    let (s2, stop2) = (shared.clone(), stop.clone());
    let tell = Arc::new(tell);
    let now = Arc::new(now);
    let busy = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        while !stop2.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((c, _)) => {
                    // a few guests at a time is plenty: more wait their turn or are turned away
                    if busy.load(Ordering::SeqCst) >= 8 {
                        continue;
                    }
                    busy.fetch_add(1, Ordering::SeqCst);
                    let (s3, t3, n3, b3) = (s2.clone(), tell.clone(), now.clone(), busy.clone());
                    std::thread::spawn(move || {
                        handle(c, &s3, &*t3, n3());
                        b3.fetch_sub(1, Ordering::SeqCst);
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(150)),
            }
        }
    });
    Some(Running {
        address: format!("http://{ip}:{port}/?k={key}"),
        shared,
        stop,
    })
}

fn read_request(c: &mut TcpStream) -> Option<Request> {
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 2048];
    let head_end;
    loop {
        let n = c.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(chunk.get(..n)?);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            head_end = i + 4;
            break;
        }
        if buf.len() > jam::MAX_LINE * 4 {
            return None;
        }
    }
    let head = String::from_utf8_lossy(buf.get(..head_end)?).to_string();
    let (mut r, len) = jam::head(&head)?;
    if len > jam::MAX_BODY {
        let _ = c.write_all(&jam::answer(413, "text/plain", "Too much"));
        return None;
    }
    let mut body = buf.get(head_end..).unwrap_or(&[]).to_vec();
    while body.len() < len {
        let n = c.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(chunk.get(..n)?);
    }
    body.truncate(len);
    jam::add_form(&mut r, &String::from_utf8_lossy(&body));
    Some(r)
}

fn handle(mut c: TcpStream, shared: &Mutex<Shared>, tell: &dyn Fn(Told), now: i64) {
    let _ = c.set_nonblocking(false);
    let _ = c.set_read_timeout(Some(Duration::from_secs(10)));
    let Some(r) = read_request(&mut c) else {
        return;
    };
    let out = answer(&r, shared, tell, now);
    let _ = c.write_all(&out);
}

/// The answer to a guest's request (no network: tested on its own).
pub fn answer(r: &Request, shared: &Mutex<Shared>, tell: &dyn Fn(Told), now: i64) -> Vec<u8> {
    let mut s = lock(shared);
    if !jam::key_ok(r, &s.key) {
        return jam::answer(403, "text/plain", jam::ENDED);
    }
    s.last_seen = now;
    match (r.path.as_str(), r.method.as_str()) {
        ("/", "GET") => jam::answer(200, "text/html; charset=utf-8", &jam::page(&s.key)),
        ("/search", _) => {
            let q = r
                .values
                .get("q")
                .map(|q| q.to_lowercase())
                .unwrap_or_default();
            let found: Vec<serde_json::Value> = if q.trim().is_empty() {
                Vec::new()
            } else {
                s.songs
                    .iter()
                    .filter(|(_, t, a, al)| {
                        t.to_lowercase().contains(&q)
                            || a.to_lowercase().contains(&q)
                            || al.to_lowercase().contains(&q)
                    })
                    .take(40)
                    .map(|(k, t, a, al)| json!({"key": k, "title": t, "artist": a, "album": al}))
                    .collect()
            };
            jam::answer(
                200,
                "application/json",
                &serde_json::Value::Array(found).to_string(),
            )
        }
        ("/queue", _) => {
            let next: Vec<serde_json::Value> = s
                .next
                .iter()
                .take(20)
                .map(|(k, t, a)| {
                    json!({"title": t, "artist": a, "by": s.guests.added_by.get(k).cloned().unwrap_or_default()})
                })
                .collect();
            let o = json!({"now": s.now, "canSkip": s.can_skip, "next": next});
            jam::answer(200, "application/json", &o.to_string())
        }
        ("/add", "POST") => {
            let guest = Guests::name(r.values.get("name"));
            let key = r.values.get("key").cloned().unwrap_or_default();
            let Some(title) = s.songs.iter().find(|x| x.0 == key).map(|x| x.1.clone()) else {
                return jam::answer(404, "text/plain", "That song isn't there any more");
            };
            let max = s.max_each;
            match s.guests.add(&guest, &key, max) {
                Ok(()) => {
                    drop(s);
                    tell(Told::Add(key));
                    jam::answer(200, "text/plain", &format!("Added {title}"))
                }
                Err(e) => jam::answer(429, "text/plain", &e),
            }
        }
        ("/skip", "POST") => {
            if !s.can_skip {
                return jam::answer(403, "text/plain", "The host turned skipping off");
            }
            drop(s);
            tell(Told::Skip);
            jam::answer(200, "text/plain", "Skipped")
        }
        _ => jam::answer(404, "text/plain", "Not found"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guests_add_and_skip() {
        let shared = Mutex::new(Shared {
            key: "k1".into(),
            songs: vec![(
                "s|1".into(),
                "Song One".into(),
                "Band".into(),
                "Album".into(),
            )],
            max_each: 1,
            ..Shared::default()
        });
        let told = Mutex::new(Vec::new());
        let tell = |t: Told| told.lock().unwrap().push(t);
        let (mut r, _) = jam::head("POST /add HTTP/1.1\r\n\r\n").unwrap();
        jam::add_form(&mut r, "k=k1&key=s%7C1&name=Sam");
        let a = String::from_utf8(answer(&r, &shared, &tell, 1)).unwrap();
        assert!(a.ends_with("Added Song One"));
        let a = String::from_utf8(answer(&r, &shared, &tell, 2)).unwrap();
        assert!(a.starts_with("HTTP/1.1 429"));
        let (mut sk, _) = jam::head("POST /skip HTTP/1.1\r\n\r\n").unwrap();
        jam::add_form(&mut sk, "k=k1");
        assert!(String::from_utf8(answer(&sk, &shared, &tell, 3))
            .unwrap()
            .starts_with("HTTP/1.1 403"));
        let (q, _) = jam::head("GET /search?k=k1&q=band HTTP/1.1\r\n\r\n").unwrap();
        assert!(String::from_utf8(answer(&q, &shared, &tell, 4))
            .unwrap()
            .contains("Song One"));
        let (bad, _) = jam::head("GET /?k=nope HTTP/1.1\r\n\r\n").unwrap();
        assert!(String::from_utf8(answer(&bad, &shared, &tell, 5))
            .unwrap()
            .starts_with("HTTP/1.1 403"));
        assert_eq!(*told.lock().unwrap(), vec![Told::Add("s|1".into())]);
    }
}
