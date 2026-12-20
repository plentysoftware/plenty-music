//! What happens away from the screen's thread: a source's library fetched, a new source signed in and checked,
//! covers fetched into the cache (`files/rust/covers`), a playlist's songs, lyrics, likes, Song radio. Each hands its
//! answer back to the screen's thread, which keeps it and draws again. Nothing here holds the screen's state while
//! it waits.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use music::formats;
use music::model::{Account, Playlist, Snapshot, Track};
use music::prefs::Val;
use music_logic::keep::Kept;
use music_logic::phone::Phone;
use music_logic::sources::{self, Net};
use plenty_sync::http::Http;
use sha2::{Digest, Sha256};
use slint::ComponentHandle;

use crate::{MusicWindow, Ui};

/// The window and the state, for answers from other threads.
type Here = Option<(slint::Weak<MusicWindow>, Rc<RefCell<Ui>>)>;
/// Whether an address may be used.
type Check = fn(&str) -> bool;

thread_local! {
    static HERE: RefCell<Here> = const { RefCell::new(None) };
}

/// Remembers the window and state, so answers from other threads find them.
pub fn set(win: &MusicWindow, st: &Rc<RefCell<Ui>>) {
    HERE.with(|h| *h.borrow_mut() = Some((win.as_weak(), st.clone())));
}

/// Runs `f` on the screen's thread with the window and state, waiting its turn if the state is in use (what the deck
/// hears must never be dropped: the queue would fall behind the sound).
pub(crate) fn back_sure(f: impl FnOnce(&MusicWindow, &mut Ui) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        HERE.with(|h| {
            let Some((weak, st)) = h.borrow().clone() else {
                return;
            };
            let Some(w) = weak.upgrade() else {
                return;
            };
            let mut f = Some(f);
            if let Ok(mut u) = st.try_borrow_mut() {
                if let Some(f) = f.take() {
                    f(&w, &mut u);
                }
            }
            if let Some(f) = f {
                back_sure(f);
            }
        });
    });
}

/// Runs `f` on the screen's thread with the window and state (skipped if the state is in use: the next answer draws).
pub(crate) fn back(f: impl FnOnce(&MusicWindow, &mut Ui) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        HERE.with(|h| {
            let Some((weak, st)) = h.borrow().clone() else {
                return;
            };
            let (Some(w), Ok(mut u)) = (weak.upgrade(), st.try_borrow_mut()) else {
                return;
            };
            f(&w, &mut u);
        });
    });
}

/// The phone as a thread away from the screen sees it: the clock, random bytes, the device's names.
#[derive(Clone)]
pub struct Outside {
    dir: Option<PathBuf>,
    device_id: String,
    model: String,
    seed: Vec<u8>,
}

impl Outside {
    /// The phone as seen from another thread.
    pub(crate) fn of(p: &dyn Phone) -> Outside {
        Outside {
            dir: p.app_dir(),
            device_id: p.device_id(),
            model: p.model(),
            seed: p.seed(),
        }
    }
}

impl Phone for Outside {
    fn now(&self) -> i64 {
        crate::now_ms()
    }
    fn seed(&self) -> Vec<u8> {
        let mut s = self.seed.clone();
        s.extend_from_slice(&crate::now_ms().to_le_bytes());
        s
    }
    fn app_dir(&self) -> Option<PathBuf> {
        self.dir.clone()
    }
    fn device_id(&self) -> String {
        self.device_id.clone()
    }
    fn model(&self) -> String {
        self.model.clone()
    }
}

pub(crate) fn net_of(http: &Arc<dyn Http>) -> (Arc<dyn Http>, Check) {
    (http.clone(), music_logic::net::allowed)
}

/// Refreshes one source in the background.
pub fn refresh_source(st: &mut Ui, id: &str) {
    let Some(a) = st.k.account(id).cloned() else {
        return;
    };
    if st.refreshing.iter().any(|x| x == id) || (st.k.offline() && a.kind != "local") {
        return;
    }
    st.refreshing.push(id.to_string());
    let songs = if a.kind == "local" {
        st.phone.phone_songs()
    } else {
        Vec::new()
    };
    let outside = Outside::of(st.phone.as_ref());
    let (http, check) = net_of(&st.http);
    std::thread::spawn(move || {
        let n = Net {
            http: &http,
            check: &check,
        };
        let got = sources::fetch(&a, &outside, &n, &move || songs.clone());
        back(move |w, u| {
            u.refreshing.retain(|x| *x != a.id);
            apply(u, &a.id, got);
            crate::refresh(w, u);
        });
    });
}

fn apply(u: &mut Ui, id: &str, got: Result<(Snapshot, Vec<String>), String>) {
    match got {
        Ok((snap, skipped)) => {
            match u.k.libraries.iter_mut().find(|s| s.source_id == id) {
                Some(s) => *s = snap,
                None => u.k.libraries.push(snap),
            }
            u.k.state
                .insert(format!("refresh_{id}"), Val::Long(crate::now_ms()));
            u.k.state.remove(&format!("problem_{id}"));
            u.k.state.insert(
                format!("skipped_{id}"),
                Val::Text(formats::skipped_text(&skipped)),
            );
            let _ = u.k.save_library(id);
        }
        Err(words) => {
            u.k.state.insert(format!("problem_{id}"), Val::Text(words));
        }
    }
    let _ = u.k.save_state();
}

/// Signs a new source in (Jellyfin and Emby: user and password for a token; the others: checked by fetching), then
/// keeps it and brings its library in.
pub fn add_source(st: &mut Ui, mut a: Account) {
    let outside = Outside::of(st.phone.as_ref());
    let (http, check) = net_of(&st.http);
    std::thread::spawn(move || {
        let n = Net {
            http: &http,
            check: &check,
        };
        let mut problem: Option<String> = None;
        // a changed source that kept its sign-in (no new password, the same username and address) isn't signed in again
        let signed_in = !a.token.is_empty() && a.password.is_empty();
        if (a.kind == "jellyfin" || a.kind == "emby") && !signed_in {
            let j = music::sources::jellyfin::Jellyfin {
                account: &a,
                device_id: outside.device_id(),
                device: outside.model(),
                version: music_logic::VERSION.into(),
            };
            let req = j.sign_in(&a.user, &a.password);
            let server = music_logic::net::json_from_source(
                &http,
                &a,
                &music::sources::jellyfin::Jellyfin::public_info(),
                &check,
            )
            .ok()
            .and_then(|(_, v)| {
                v.get("ServerName")
                    .and_then(|x| x.as_str())
                    .map(str::to_string)
            });
            match music_logic::net::json_from_source(&http, &a, &req, &check) {
                Ok((_, v)) => match music::sources::jellyfin::Jellyfin::signed_in(&v) {
                    Some((token, user_id, _)) => {
                        a.token = token;
                        a.user_id = user_id;
                        a.password = String::new();
                        a.server_name = server.unwrap_or_default();
                    }
                    None => problem = Some(music_logic::w("mu_sign_in_refused")),
                },
                Err(e) => problem = Some(e.words()),
            }
        }
        let got = if problem.is_none() {
            Some(sources::fetch(&a, &outside, &n, &Vec::new))
        } else {
            None
        };
        back(move |w, u| {
            w.set_as_busy(false);
            if let Some(p) = problem {
                w.set_as_problem(p.into());
                return;
            }
            if let Some(Err(p)) = &got {
                w.set_as_problem(p.clone().into());
                return;
            }
            let changed = u.editing_source.take().is_some();
            match u.k.accounts.iter().position(|x| x.id == a.id) {
                // Change: kept in its place
                Some(at) if changed => {
                    if let Some(x) = u.k.accounts.get_mut(at) {
                        *x = a.clone();
                    }
                }
                _ => {
                    let local =
                        u.k.accounts
                            .iter()
                            .position(|x| x.kind == "local")
                            .unwrap_or(u.k.accounts.len());
                    u.k.accounts.insert(local, a.clone());
                }
            }
            let phone = u.phone.clone();
            let _ = u.k.save_accounts(phone.as_ref());
            if let Some(g) = got {
                apply(u, &a.id, g);
            }
            crate::screen_back(w, u);
            crate::say(
                w,
                u,
                &music_logic::fill(
                    if changed {
                        "mu_changed_source"
                    } else {
                        "mu_added_source"
                    },
                    &[&a.name],
                ),
                false,
            );
            if changed {
                if w.get_screen() == 1 {
                    crate::show_settings(w, u);
                }
            } else {
                crate::glue::first_source_backup(w, u);
            }
        });
    });
}

fn cover_path(k: &Kept, key: &str) -> PathBuf {
    let mut h = Sha256::new();
    h.update(key.as_bytes());
    let name: String = h
        .finalize()
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect();
    k.files().join("rust").join("covers").join(name)
}

/// A cover already fetched.
pub fn cached_cover(k: &Kept, key: &str) -> Option<Vec<u8>> {
    std::fs::read(cover_path(k, key)).ok()
}

/// Fetches the covers the screens asked for (a few at a time), then draws again.
pub fn fetch_covers(st: &mut Ui) {
    if st.wanted_covers.is_empty() {
        return;
    }
    let jobs: Vec<(String, String, PathBuf, Option<Account>)> = st
        .wanted_covers
        .drain(..)
        .take(24)
        .map(|(key, url, src)| {
            let p = cover_path(&st.k, &key);
            let a = st.k.account(&src).cloned();
            (url, src, p, a)
        })
        .collect();
    let http = st.http.clone();
    std::thread::spawn(move || {
        let mut any = false;
        for (url, _src, path, a) in jobs {
            let headers: Vec<(String, String)> = a
                .as_ref()
                .filter(|a| a.kind == "jellyfin" || a.kind == "emby")
                .map(|a| vec![("X-MediaBrowser-Token".to_string(), a.token.clone())])
                .unwrap_or_default();
            if let Ok((200, bytes)) = music_logic::net::send(
                &http,
                "GET",
                &url,
                &headers,
                None,
                &music_logic::net::allowed,
            ) {
                if !bytes.is_empty() && bytes.len() < 8 * 1024 * 1024 {
                    if let Some(d) = path.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    if std::fs::write(&path, &bytes).is_ok() {
                        any = true;
                    }
                }
            }
        }
        if any {
            back(crate::refresh);
        }
    });
}

/// Fetches a playlist's songs from its server.
pub fn fetch_playlist(st: &mut Ui, p: Playlist) {
    let k = st.k.clone();
    let outside = Outside::of(st.phone.as_ref());
    let (http, check) = net_of(&st.http);
    std::thread::spawn(move || {
        let n = Net {
            http: &http,
            check: &check,
        };
        let got = sources::playlist_tracks(&k, &outside, &n, &p);
        back(move |w, u| match got {
            Ok(songs) => {
                u.playlist_songs.insert(p.key(), songs);
                crate::refresh(w, u);
            }
            Err(e) => crate::say(w, u, &e, false),
        });
    });
}

/// Fetches lyrics: the server's (Jellyfin, OpenSubsonic), else LRCLIB.
pub fn fetch_lyrics(st: &mut Ui, t: &Track) {
    st.lyrics.clear();
    if st.k.offline() {
        return;
    }
    let k = st.k.clone();
    let outside = Outside::of(st.phone.as_ref());
    let (http, check) = net_of(&st.http);
    let url = music::carry::lrclib_url(&t.title, &t.artist, &t.album, t.duration_ms);
    let t = t.clone();
    std::thread::spawn(move || {
        let n = Net {
            http: &http,
            check: &check,
        };
        let mut lines = music_logic::playlists::server_lyrics(&k, &outside, &n, &t);
        if lines.is_empty() {
            lines = music_logic::net::get_json(&http, &url, &check)
                .map(|v| music::carry::lrclib_answer(&v))
                .unwrap_or_default();
        }
        back(move |w, u| {
            u.lyrics = lines;
            if w.get_screen() == 11 {
                crate::show_now_playing(w, u);
            }
        });
    });
}

/// Likes or unlikes a song on its server.
pub fn like(st: &mut Ui, t: Track) {
    let mut k = st.k.clone();
    let outside = Outside::of(st.phone.as_ref());
    let (http, check) = net_of(&st.http);
    let liked = !t.liked;
    std::thread::spawn(move || {
        let n = Net {
            http: &http,
            check: &check,
        };
        let got = sources::set_liked(&mut k, &outside, &n, &t, liked);
        back(move |w, u| match got {
            Ok(()) => {
                if let Some(s) =
                    u.k.libraries
                        .iter_mut()
                        .find(|s| s.source_id == t.source_id)
                {
                    if let Some(x) = s.tracks.iter_mut().find(|x| x.id == t.id) {
                        x.liked = liked;
                    }
                }
                let _ = u.k.save_library(&t.source_id);
                crate::refresh(w, u);
            }
            Err(e) => crate::say(w, u, &e, false),
        });
    });
}

/// Song radio: the server's mix from a song, played.
pub fn song_radio(st: &mut Ui, t: Track) {
    let k = st.k.clone();
    let outside = Outside::of(st.phone.as_ref());
    let (http, check) = net_of(&st.http);
    std::thread::spawn(move || {
        let n = Net {
            http: &http,
            check: &check,
        };
        let got = sources::song_radio(&k, &outside, &n, &t);
        back(move |w, u| match got {
            Ok(songs) if !songs.is_empty() => {
                // the mix's songs join the library's copy so they can be found while they play
                if let Some(lib) =
                    u.k.libraries
                        .iter_mut()
                        .find(|l| l.source_id == t.source_id)
                {
                    for s in &songs {
                        if !lib.tracks.iter().any(|x| x.id == s.id) {
                            lib.tracks.push(s.clone());
                        }
                    }
                }
                let keys = songs.iter().map(Track::key).collect();
                crate::play_keys(
                    w,
                    u,
                    keys,
                    0,
                    &music_logic::fill("mu_songs_like", &[&t.title]),
                    false,
                );
            }
            Ok(_) => crate::say(w, u, &music_logic::w("mu_no_mix"), false),
            Err(e) => crate::say(w, u, &e, false),
        });
    });
}

/// Every half second while playing: the sleep timer, the media session.
pub fn tick(win: &MusicWindow, st: &mut Ui) {
    let now = crate::now_ms();
    // where the deck is in the song
    if let Some(d) = crate::sound::status() {
        if d.current.is_some() && d.current.as_deref() == st.player.queue.current() {
            st.player.position_ms = d.position_ms as i64;
        }
    }
    if st.player.sleep_fade_due(now) {
        if st.more.speaker.is_none() && crate::sound::playing() {
            // the deck fades over the last 10 seconds, then says so (FadedOut pauses the player)
            if !st.sleep_fading {
                st.sleep_fading = true;
                crate::sound::fade_out(music_logic::player::SLEEP_FADE_MS);
            }
            return;
        }
        st.sleep_fading = false;
        st.player.playing = false;
        st.player.sleep = None;
        crate::started(win, st);
        return;
    }
    st.sleep_fading = false;
    if win.get_screen() == 11 {
        crate::show_now_playing(win, st);
    }
}

/// The media session's buttons and Android Auto's choices, on the screen's thread.
pub fn media_event(ev: &plenty_shell::playing::Event) {
    use plenty_shell::playing::Event;
    let ev = ev.clone();
    HERE.with(|h| {
        let Some((weak, st)) = h.borrow().clone() else {
            return;
        };
        let (Some(w), Ok(mut guard)) = (weak.upgrade(), st.try_borrow_mut()) else {
            return;
        };
        let u: &mut Ui = &mut guard;
        match ev {
            Event::Play => u.player.playing = !u.player.queue.keys.is_empty(),
            Event::Pause | Event::Stop | Event::Noisy => u.player.playing = false,
            Event::Focus(f) if f == "loss" => u.player.playing = false,
            Event::Focus(f) if f == "pause" => {
                crate::sound::paused_by_focus(u.player.playing);
                u.player.playing = false;
            }
            Event::Focus(f) if f == "gain" => {
                if !crate::sound::back_from_focus() {
                    return;
                }
                u.player.playing = !u.player.queue.keys.is_empty();
            }
            Event::Next => {
                if u.player.queue.next(false) {
                    u.player.position_ms = 0;
                }
            }
            Event::Previous => {
                if u.player.position_ms <= 3_000 {
                    u.player.queue.previous();
                }
                u.player.position_ms = 0;
            }
            Event::Seek(ms) => u.player.position_ms = ms.max(0),
            Event::SkipTo(at) => {
                u.player.queue.jump(at.max(0) as usize);
                u.player.position_ms = 0;
            }
            Event::PlayId(id) => {
                let keys = music_logic::player::auto_tracks(
                    &u.k,
                    &id,
                    crate::now_ms(),
                    crate::now_ms() as u64,
                );
                let from = music_logic::player::auto_from(&id);
                let start = music_logic::player::auto_start(&id, &keys);
                crate::play_keys(&w, u, keys, start, &from, false);
                return;
            }
            Event::Search(said) => {
                let (keys, from) = music_logic::player::voice(&u.k, &said, crate::now_ms() as u64);
                crate::play_keys(&w, u, keys, 0, &from, false);
                return;
            }
            Event::Shuffle(on) => u.player.queue.set_shuffle(on != 0, crate::now_ms() as u64),
            Event::Bluetooth {
                name,
                connected,
                car,
            } => {
                crate::more::bluetooth(&w, u, &name, connected, car);
                return;
            }
            Event::Repeat(n) => {
                u.player.queue.repeat = match n {
                    1 => music::queue::Repeat::One,
                    2 => music::queue::Repeat::All,
                    _ => music::queue::Repeat::Off,
                }
            }
            _ => return,
        }
        crate::started(&w, u);
    });
}
