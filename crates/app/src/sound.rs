//! The sound itself: Plenty Core's deck (`plenty_player::deck`, the engine on its own thread) playing songs read by
//! `plenty-audio` (a download, a song on this phone, or one streamed from a server while it downloads), out through
//! the shell's AAudio. The queue and what's on screen stay with [`music_logic::player::Player`]: after every change
//! the app (the open screens, or the media service when Music is closed) calls [`follow`], which makes the deck play
//! what the player says; what the deck hears back ([`Heard`]) goes through [`react`], which moves the queue on.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use music::model::Track;
use music_logic::keep::Kept;
use music_logic::phone::Phone;
use music_logic::player::Player;
use music_logic::sources::Stream;
use plenty_player::deck::{Deck, OpenSpeaker, Status};
use plenty_player::engine::{Event, Song, SongInfo};
use plenty_player::source::Decoded;
use plenty_sync::http::{Body, Http, Request};

/// What the deck heard, or a song that couldn't be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// From the deck.
    Deck(Event),
    /// A song couldn't be opened (its key, why).
    OpenFailed(String, String),
}

/// What the app should do after [`react`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// Nothing changed that shows.
    Nothing,
    /// The queue or play/pause changed: keep it, tell the media session, follow.
    Changed,
    /// As Changed, and say the song couldn't play.
    CantPlay,
}

type Hand = Arc<dyn Fn(Heard) + Send + Sync>;
type OpenContent = Box<dyn Fn(&str) -> Option<std::fs::File> + Send + Sync>;

static DECK: OnceLock<Deck> = OnceLock::new();
static HAND: OnceLock<Hand> = OnceLock::new();
static CONTENT: OnceLock<OpenContent> = OnceLock::new();
/// Each song asked to play now gets a number: an opening that finishes after a newer ask is dropped.
static NOW_GEN: AtomicU64 = AtomicU64::new(0);
static NEXT_GEN: AtomicU64 = AtomicU64::new(0);
/// The song being opened to play now, and the one set (or being opened) to follow.
static OPENING: Mutex<Option<String>> = Mutex::new(None);
static NEXT: Mutex<Option<String>> = Mutex::new(None);
/// Songs in a row that wouldn't play (stops after five).
static FAILS: AtomicU32 = AtomicU32::new(0);
/// The fade-in for the next song played now, ms (Plenty Clock's wake-up music).
static FADE_IN: AtomicU64 = AtomicU64::new(0);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts the deck once: `open` opens the speaker, `hand` hears what happened (on the deck's thread: hand it on),
/// `content` opens a song from Android's media library.
pub fn start(open: OpenSpeaker, hand: Hand, content: OpenContent) {
    let _ = CONTENT.set(content);
    let _ = HAND.set(hand.clone());
    DECK.get_or_init(|| Deck::start(open, Arc::new(move |e| hand(Heard::Deck(e)))));
}

/// What the deck is doing (None before it starts).
pub fn status() -> Option<Status> {
    DECK.get().map(Deck::status)
}

/// Whether the deck is playing now.
pub fn playing() -> bool {
    status().is_some_and(|s| s.playing)
}

static FOCUS_PAUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A call or another app's sound paused playing for a while (`was`: it was playing).
pub fn paused_by_focus(was: bool) {
    FOCUS_PAUSED.store(was, Ordering::SeqCst);
}

/// The sound is back after a short loss: true when playing should carry on.
pub fn back_from_focus() -> bool {
    FOCUS_PAUSED.swap(false, Ordering::SeqCst)
}

/// The next song played now comes up over this many seconds (Plenty Clock's alarm).
pub fn fade_in_next(secs: i64) {
    FADE_IN.store(secs.clamp(0, 600) as u64 * 1000, Ordering::Relaxed);
}

/// Fades out over the sleep timer's last seconds, then pauses.
pub fn fade_out(ms: i64) {
    if let Some(d) = DECK.get() {
        d.fade_out(ms.max(0) as u64);
    }
}

/// The equaliser as the settings say now (Sound's switch, preset or a custom slider), heard straight away.
pub fn apply_eq(k: &Kept, phone: &dyn Phone) {
    if let Some(deck) = DECK.get() {
        deck.set_equaliser(k.prefs.on("eq_on"), k.prefs.eq_levels(&phone.output()));
    }
}

/// Makes the deck play what the player says: the song (opened if it's another), play or pause, a jump within the
/// song, the song to follow, crossfade and the equaliser. `remote`: a speaker on the Wi-Fi plays instead.
pub fn follow(k: &Kept, p: &Player, phone: &dyn Phone, http: &Arc<dyn Http>, remote: bool) {
    let Some(deck) = DECK.get() else {
        return;
    };
    let current = p.current(k).cloned();
    let Some(t) = current.filter(|_| !remote) else {
        cancel();
        deck.stop();
        return;
    };
    deck.set_crossfade(k.prefs.int("crossfade").clamp(0, 12) as u64);
    let out = phone.output();
    deck.set_equaliser(k.prefs.on("eq_on"), k.prefs.eq_levels(&out));
    let st = deck.status();
    let key = t.key();
    let opening = lock(&OPENING).as_deref() == Some(key.as_str());
    if st.current.as_deref() != Some(key.as_str()) {
        if !p.playing {
            cancel();
            if st.current.is_some() {
                deck.stop();
            }
        } else if !opening {
            let gen = NOW_GEN.fetch_add(1, Ordering::SeqCst) + 1;
            *lock(&OPENING) = Some(key.clone());
            *lock(&NEXT) = None;
            let fade = FADE_IN.swap(0, Ordering::Relaxed);
            let info = Player::song_info(k, &t);
            let from = p.position_ms.max(0) as u64;
            open(k, phone, http, &t, move |got| {
                if NOW_GEN.load(Ordering::SeqCst) != gen {
                    return;
                }
                *lock(&OPENING) = None;
                match got {
                    Ok((song, trim)) => {
                        if let Some(d) = DECK.get() {
                            d.play_now(song, SongInfo { trim, ..info }, from, fade);
                        }
                    }
                    Err(why) => tell(Heard::OpenFailed(info.id.clone(), why)),
                }
            });
        }
        return;
    }
    if !p.playing && opening {
        cancel();
    }
    if st.playing != p.playing {
        deck.set_playing(p.playing);
    }
    let at = p.position_ms.max(0) as u64;
    if at.abs_diff(st.position_ms) > 3_000 {
        deck.seek_ms(at);
    }
    // the song to follow: what the queue says now (it may have changed since it was opened)
    let want = p.queue.peek_next().map(str::to_string);
    if *lock(&NEXT) != want {
        prepare_next(k, p, phone, http);
    }
}

/// Stops an opening on its way.
fn cancel() {
    NOW_GEN.fetch_add(1, Ordering::SeqCst);
    *lock(&OPENING) = None;
}

fn tell(h: Heard) {
    if let Some(hand) = HAND.get() {
        hand(h);
    }
}

/// Opens the song to follow the one playing, ahead of time.
fn prepare_next(k: &Kept, p: &Player, phone: &dyn Phone, http: &Arc<dyn Http>) {
    let Some(deck) = DECK.get() else {
        return;
    };
    let gen = NEXT_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let next = p.queue.peek_next().and_then(|key| k.track(key)).cloned();
    let Some(t) = next else {
        *lock(&NEXT) = None;
        deck.set_next(None);
        return;
    };
    *lock(&NEXT) = Some(t.key());
    let info = Player::song_info(k, &t);
    open(k, phone, http, &t, move |got| {
        if NEXT_GEN.load(Ordering::SeqCst) != gen {
            return;
        }
        if let (Ok((song, trim)), Some(d)) = (got, DECK.get()) {
            d.set_next(Some((song, SongInfo { trim, ..info })));
        }
    });
}

/// What the deck heard, for the player: the next song took over (the queue moves on), a play to count, the end of
/// the list, the sleep timer's fade, or a song that wouldn't play (the next one is tried, five at most).
pub fn react(
    k: &mut Kept,
    p: &mut Player,
    phone: &dyn Phone,
    http: &Arc<dyn Http>,
    h: &Heard,
) -> After {
    match h {
        Heard::Deck(Event::Started(id)) => {
            FAILS.store(0, Ordering::Relaxed);
            let was_next = {
                let mut n = lock(&NEXT);
                let hit = n.as_deref() == Some(id.as_str());
                if hit {
                    *n = None;
                }
                hit
            };
            report(k, phone, http, id, "start", 0, false);
            if was_next {
                p.queue.next(true);
                p.position_ms = 0;
                // the sleep timer's "end of this song"
                if p.sleep == Some(music_logic::player::Sleep::EndOfSong) {
                    p.playing = false;
                    p.sleep = None;
                }
                return After::Changed;
            }
            After::Nothing
        }
        Heard::Deck(Event::Ended(id, heard)) => {
            let now = phone.now();
            if let Some(play) = Player::heard(k, id, *heard as i64, now) {
                let _ = k.add_play(play);
            }
            report(k, phone, http, id, "stop", *heard as i64, true);
            After::Nothing
        }
        Heard::Deck(Event::WantNext) => {
            prepare_next(k, p, phone, http);
            After::Nothing
        }
        Heard::Deck(Event::Finished) => {
            p.playing = false;
            p.position_ms = 0;
            After::Changed
        }
        Heard::Deck(Event::FadedOut) => {
            if p.playing && p.sleep.is_some() {
                p.playing = false;
                p.sleep = None;
                return After::Changed;
            }
            After::Nothing
        }
        Heard::Deck(Event::Failed(_, _)) => After::CantPlay,
        Heard::OpenFailed(key, _) => {
            let n = FAILS.fetch_add(1, Ordering::Relaxed) + 1;
            if p.queue.current() == Some(key.as_str()) {
                if n < 5 && p.queue.next(false) {
                    p.position_ms = 0;
                } else {
                    p.playing = false;
                    FAILS.store(0, Ordering::Relaxed);
                }
            }
            After::CantPlay
        }
    }
}

/// Tells the song's server it's being played or was played (Report plays), away from the screen.
fn report(
    k: &Kept,
    phone: &dyn Phone,
    http: &Arc<dyn Http>,
    key: &str,
    what: &str,
    heard_ms: i64,
    finished: bool,
) {
    if !k.prefs.on("report_plays") || k.offline() {
        return;
    }
    let Some(t) = k.track(key) else {
        return;
    };
    let Some(a) = k.account(&t.source_id).cloned() else {
        return;
    };
    let req = match a.kind.as_str() {
        "jellyfin" | "emby" => {
            Some(music_logic::sources::jf(&a, phone).report(what, &t.id, heard_ms, false))
        }
        "subsonic" => {
            let s = music_logic::sources::sub(&a, phone);
            if what == "start" {
                Some(s.scrobble_start(&t.id))
            } else {
                s.scrobble_end(t, heard_ms, finished, phone.now())
            }
        }
        _ => None,
    };
    let Some(req) = req else {
        return;
    };
    let http = http.clone();
    let _ = std::thread::Builder::new()
        .name("music-report".into())
        .spawn(move || {
            let check: fn(&str) -> bool = music_logic::net::allowed;
            let n = music_logic::sources::Net {
                http: &http,
                check: &check,
            };
            let _ = music_logic::sources::get(&n, &a, &req);
        });
}

type Opened = Result<(Box<dyn Song>, plenty_player::gapless::Trim), String>;

/// Opens a song away from the screen: where it plays from is worked out here (it needs the phone), the waiting
/// (the network, the file's start) on a thread of its own, and `then` gets the song.
fn open(
    k: &Kept,
    phone: &dyn Phone,
    http: &Arc<dyn Http>,
    t: &Track,
    then: impl FnOnce(Opened) + Send + 'static,
) {
    let stream = music_logic::sources::stream(k, phone, t, None);
    let kind = if t.container.is_empty() {
        t.location.rsplit('.').next().unwrap_or("").to_string()
    } else {
        t.container.clone()
    };
    let cache = phone
        .app_dir()
        .map(|d| d.join("cache").join("music-play"))
        .unwrap_or_else(std::env::temp_dir);
    let http = http.clone();
    let key = t.key();
    let content = match &stream {
        Some(Stream::Content(uri)) => Some(CONTENT.get().and_then(|f| f(uri))),
        _ => None,
    };
    let account = k.account(&t.source_id).cloned();
    let _ = std::thread::Builder::new()
        .name("music-open".into())
        .spawn(move || {
            let got = match stream {
                None => Err("nowhere to play it from".to_string()),
                Some(Stream::File(path)) => Decoded::open_file(std::path::Path::new(&path)),
                Some(Stream::Content(_)) => match content.flatten() {
                    Some(f) => {
                        let len = f.metadata().ok().map(|m| m.len());
                        Decoded::open(f, len, &kind)
                    }
                    None => Err("the phone wouldn't open the song".to_string()),
                },
                Some(Stream::Url { url, headers, .. }) => {
                    streamed(&http, &cache, &key, url, headers, &kind)
                }
                // a network folder's song: copied into the cache through the SMB client, then played
                Some(Stream::Smb(path)) => from_share(account.as_ref(), &cache, &key, &path),
            };
            then(got.map(|(s, trim)| (Box::new(s) as Box<dyn Song>, trim)));
        });
}

/// A song on a network folder: fetched whole into the cache (kept for next time), then opened.
fn from_share(
    a: Option<&music::model::Account>,
    cache: &std::path::Path,
    key: &str,
    path: &str,
) -> Result<(Decoded, plenty_player::gapless::Trim), String> {
    let a = a.ok_or_else(|| "its source was removed".to_string())?;
    let c = music_logic::smb::client().ok_or_else(|| music_logic::w("mu_smb_later"))?;
    let ad = music_logic::smb::address(a).ok_or_else(|| music_logic::w("mu_smb_bad_address"))?;
    let safe: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(60)
        .collect();
    let ext = path.rsplit('.').next().unwrap_or("audio");
    let file = cache.join(format!("smb-{safe}.{ext}"));
    if !file.exists() {
        std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
        let part = cache.join(format!("smb-{safe}.part"));
        if let Err(e) = c.download(a, &ad, &music_logic::smb::full_path(&ad, path), &part) {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
        std::fs::rename(&part, &file).map_err(|e| e.to_string())?;
    }
    Decoded::open_file(&file)
}

/// Streams a song from its server into the cache, read while it arrives. A converted song is MP3 or AAC as the
/// server says; the file's own kind otherwise.
fn streamed(
    http: &Arc<dyn Http>,
    cache: &std::path::Path,
    key: &str,
    url: String,
    headers: Vec<(String, String)>,
    kind: &str,
) -> Result<(Decoded, plenty_player::gapless::Trim), String> {
    if !music_logic::net::allowed(&url) {
        return Err("plain http away from home".into());
    }
    let mut h: Vec<(&'static str, String)> = vec![("User-Agent", music_logic::net::AGENT.into())];
    for (name, v) in headers {
        let name: &'static str = match name.as_str() {
            "Authorization" => "Authorization",
            "X-Emby-Authorization" => "X-Emby-Authorization",
            "X-Emby-Token" => "X-Emby-Token",
            _ => continue,
        };
        h.push((name, v));
    }
    let n = NOW_GEN.load(Ordering::Relaxed) ^ (NEXT_GEN.load(Ordering::Relaxed) << 20);
    let safe: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(60)
        .collect();
    let path = cache.join(format!("{safe}-{n}.part"));
    let (mut w, r) = plenty_audio::growing::create(&path).map_err(|e| e.to_string())?;
    let http = http.clone();
    let _ = std::thread::Builder::new()
        .name("music-stream".into())
        .spawn(move || {
            let got = http.send(
                Request {
                    method: "GET",
                    url,
                    headers: h,
                    body: Body::Bytes(&[]),
                    connect_timeout: std::time::Duration::from_secs(15),
                },
                Some(&mut w as &mut dyn std::io::Write),
            );
            match got {
                Ok(r) if (200..300).contains(&r.status) => w.finish(),
                Ok(r) => w.fail(&format!("the server said {}", r.status)),
                Err(e) => w.fail(&e.to_string()),
            }
        });
    // a converted song comes as the server makes it: let symphonia guess from its first bytes
    let len = None;
    Decoded::open(r, len, kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heard_before_the_deck_starts_changes_nothing_odd() {
        let mut k = Kept::default();
        let mut p = Player::default();
        struct P;
        impl Phone for P {
            fn now(&self) -> i64 {
                0
            }
            fn seed(&self) -> Vec<u8> {
                vec![0; 16]
            }
            fn app_dir(&self) -> Option<std::path::PathBuf> {
                None
            }
        }
        let http: Arc<dyn Http> = Arc::new(plenty_sync::http::UreqHttp::new());
        p.playing = true;
        assert_eq!(
            react(&mut k, &mut p, &P, &http, &Heard::Deck(Event::Finished)),
            After::Changed
        );
        assert!(!p.playing);
        assert_eq!(
            react(
                &mut k,
                &mut p,
                &P,
                &http,
                &Heard::OpenFailed("a|1".into(), "x".into())
            ),
            After::CantPlay
        );
    }
}
