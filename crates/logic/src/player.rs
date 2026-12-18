//! The player's state, apart from the sound itself (which is Plenty Core's `plenty-player` with its decoder and
//! speaker): the queue (kept in `queue.json`), the song playing and where in it, the sleep timer, plays counted after
//! 10 seconds, what the lock screen and notification show, and Android Auto's tree (handover §8.7) with its ids.

use music::devices::{auto_top, AutoId};
use music::model::Track;
use music::plays::Play;
use music::queue::{Queue, Repeat, Saved};
use plenty_player::engine::SongInfo;
use plenty_player::eq::levelling_db;
use plenty_shell::playing::{Item, NowPlaying};

use crate::keep::Kept;
use crate::phone::Phone;
use crate::{sources, w};

/// The sleep timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sleep {
    /// Stops at this moment (ms), fading over the last 10 seconds.
    At(i64),
    /// Stops at the end of this song.
    EndOfSong,
}

/// The sleep timer's choices, in minutes (0: the end of this song).
pub const SLEEP_CHOICES: [(i64, &str); 6] = [
    (15, "mu_sleep_15"),
    (30, "mu_sleep_30"),
    (45, "mu_sleep_45"),
    (60, "mu_sleep_60"),
    (90, "mu_sleep_90"),
    (0, "mu_sleep_end"),
];
/// The fade at the end of a sleep timer.
pub const SLEEP_FADE_MS: i64 = 10_000;

/// The player's state.
#[derive(Debug, Clone, Default)]
pub struct Player {
    /// The queue.
    pub queue: Queue,
    /// Playing (not paused).
    pub playing: bool,
    /// Where in the song (ms), as the engine last said.
    pub position_ms: i64,
    /// The sleep timer.
    pub sleep: Option<Sleep>,
    /// The last problem playing, in words.
    pub problem: Option<String>,
    /// Shown as converted or direct.
    pub converted: bool,
}

impl Player {
    /// The player as it was left (the queue from `queue.json`; paused).
    pub fn restore(k: &Kept) -> Player {
        let mut p = Player::default();
        if let Some(s) = &k.queue {
            p.queue = Queue::restore(s, |key| k.track(key).is_some());
            p.position_ms = s.position_ms;
        }
        p
    }

    /// What to keep.
    pub fn save(&self) -> Saved {
        self.queue.save(self.position_ms)
    }

    /// The song playing.
    pub fn current<'a>(&self, k: &'a Kept) -> Option<&'a Track> {
        self.queue.current().and_then(|key| k.track(key))
    }

    /// Plays a list from `start`.
    pub fn play(&mut self, keys: Vec<String>, start: usize, from: &str, shuffle: bool, seed: u64) {
        let repeat = self.queue.repeat;
        self.queue = Queue::new(keys, start, from, shuffle, seed);
        self.queue.repeat = repeat;
        self.playing = !self.queue.keys.is_empty();
        self.position_ms = 0;
        self.problem = None;
    }

    /// Repeat: off, all, this song.
    pub fn cycle_repeat(&mut self) {
        self.queue.repeat = self.queue.repeat.next();
    }

    /// Repeat's words for the button.
    pub fn repeat_words(&self) -> String {
        w(match self.queue.repeat {
            Repeat::Off => "mu_repeat_off",
            Repeat::All => "mu_repeat_all",
            Repeat::One => "mu_repeat_one",
        })
    }

    /// Sets the sleep timer (minutes; 0 for the end of this song; None turns it off).
    pub fn set_sleep(&mut self, minutes: Option<i64>, now: i64) {
        self.sleep = minutes.map(|m| {
            if m == 0 {
                Sleep::EndOfSong
            } else {
                Sleep::At(now + m * 60_000)
            }
        });
    }

    /// "Sleep timer: stops in 25 min" while a timer runs.
    pub fn sleep_words(&self, now: i64) -> Option<String> {
        match self.sleep? {
            Sleep::At(at) => {
                let mins = ((at - now).max(0) + 59_999) / 60_000;
                Some(crate::fill("mu_sleep_stops_in", &[&format!("{mins} min")]))
            }
            Sleep::EndOfSong => Some(w("mu_sleep_end")),
        }
    }

    /// Whether the sleep timer's fade should start now.
    pub fn sleep_fade_due(&self, now: i64) -> bool {
        matches!(self.sleep, Some(Sleep::At(at)) if now >= at - SLEEP_FADE_MS)
    }

    /// What the engine needs to play a song: its id, album (crossfade never splits one) and levelling.
    pub fn song_info(k: &Kept, t: &Track) -> SongInfo {
        SongInfo {
            id: t.key(),
            album: if t.album_id.is_empty() {
                String::new()
            } else {
                format!("{}|{}", t.source_id, t.album_id)
            },
            gain_db: levelling_db(&k.prefs.text("levelling"), t.gain(), t.album_gain()),
            trim: Default::default(),
        }
    }

    /// A song ended by itself or was skipped after `heard_ms`: the play, if it counts (10 seconds).
    pub fn heard(k: &Kept, key: &str, heard_ms: i64, now: i64) -> Option<Play> {
        k.track(key).and_then(|t| Play::of(t, heard_ms, now))
    }

    /// What the lock screen, notification and watches show.
    pub fn now_playing(&self, k: &Kept) -> NowPlaying {
        let Some(t) = self.current(k) else {
            return NowPlaying {
                no_art: true,
                ..NowPlaying::default()
            };
        };
        let titles: Vec<String> = self
            .queue
            .order
            .iter()
            .take(200)
            .filter_map(|i| self.queue.keys.get(*i))
            .map(|key| k.track(key).map(|t| t.title.clone()).unwrap_or_default())
            .collect();
        NowPlaying {
            id: t.key(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            from: self.queue.from.clone(),
            duration_ms: t.duration_ms,
            position_ms: self.position_ms,
            playing: self.playing,
            can_next: self.queue.peek_next().is_some(),
            can_previous: true,
            queue: titles,
            queue_at: self.queue.at as i64,
            no_art: t.cover.is_none(),
        }
    }

    /// The small label under the seek bar: "Jellyfin · FLAC · Direct play".
    pub fn source_label(&self, k: &Kept) -> String {
        let Some(t) = self.current(k) else {
            return String::new();
        };
        let src = k
            .account(&t.source_id)
            .map(|a| a.name.clone())
            .unwrap_or_default();
        let how = if k.downloads.iter().any(|d| d.key == t.key()) {
            w("mu_downloaded")
        } else if self.converted {
            w("mu_converted")
        } else {
            w("mu_direct")
        };
        [src, t.container.to_uppercase(), how]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

// ------------------------------------------------------------------ Android Auto

/// Android Auto's list for a place.
pub fn auto_children(k: &Kept, phone: &dyn Phone, id: &str) -> Vec<Item> {
    let m = k.merged(None);
    let art = |src: &str, c: &Option<String>| {
        sources::cover_url(k, phone, src, c.as_deref(), 300).unwrap_or_default()
    };
    let folder =
        |id: AutoId, title: &str, sub: &str, art: String, playable: bool, grid: bool| Item {
            id: id.id(),
            title: title.into(),
            sub: sub.into(),
            art,
            playable,
            browsable: !playable,
            grid,
        };
    match AutoId::parse(id) {
        Some(AutoId::Root) => auto_top(k.offline())
            .into_iter()
            .map(|(i, t)| folder(i, t, "", String::new(), false, false))
            .collect(),
        Some(AutoId::Home) => {
            let mut v: Vec<Item> = k
                .pins
                .iter()
                .map(|p| {
                    folder(
                        AutoId::Pin(p.kind.clone(), p.source_id.clone(), p.id.clone()),
                        &p.name,
                        &w("mu_pinned"),
                        art(&p.source_id, &p.cover),
                        true,
                        false,
                    )
                })
                .collect();
            v.push(folder(
                AutoId::Liked,
                &w("mu_liked_songs"),
                "",
                String::new(),
                true,
                false,
            ));
            v.push(folder(
                AutoId::Recent,
                &w("mu_recently_played"),
                "",
                String::new(),
                true,
                false,
            ));
            v.push(folder(
                AutoId::Mix,
                &w("mu_shuffle_everything"),
                "",
                String::new(),
                true,
                false,
            ));
            v
        }
        Some(AutoId::Playlists) => {
            let mut v = vec![folder(
                AutoId::Liked,
                &w("mu_liked_songs"),
                "",
                String::new(),
                true,
                false,
            )];
            v.extend(m.playlists.iter().map(|p| {
                folder(
                    AutoId::Playlist(p.key()),
                    &p.name,
                    &crate::count("mu_songs_n", p.track_count),
                    art(&p.source_id, &p.cover),
                    true,
                    false,
                )
            }));
            v
        }
        Some(AutoId::Albums) => m
            .albums
            .iter()
            .take(1000)
            .map(|a| {
                folder(
                    AutoId::Album(a.key()),
                    &a.title,
                    &a.artist,
                    art(&a.source_id, &a.cover),
                    true,
                    true,
                )
            })
            .collect(),
        Some(AutoId::Artists) => m
            .artists
            .iter()
            .take(1000)
            .map(|a| {
                folder(
                    AutoId::Artist(a.key()),
                    &a.name,
                    "",
                    art(&a.source_id, &a.image),
                    false,
                    true,
                )
            })
            .collect(),
        Some(AutoId::Artist(key)) => {
            let Some(ar) = m.artists.iter().find(|a| a.key() == key) else {
                return vec![];
            };
            music::library::artist_albums(&m, ar)
                .iter()
                .map(|a| {
                    folder(
                        AutoId::Album(a.key()),
                        &a.title,
                        &if a.year > 0 {
                            a.year.to_string()
                        } else {
                            String::new()
                        },
                        art(&a.source_id, &a.cover),
                        true,
                        true,
                    )
                })
                .collect()
        }
        Some(AutoId::Downloads) => k
            .downloads
            .iter()
            .filter_map(|d| k.track(&d.key))
            .map(|t| Item {
                id: format!("song:{}", t.key()),
                title: t.title.clone(),
                sub: t.artist.clone(),
                art: art(&t.source_id, &t.cover),
                playable: true,
                browsable: false,
                grid: false,
            })
            .collect(),
        _ => vec![],
    }
}

/// Where a song found by Android Auto's typed search sits: its list is the search's songs, played from it.
const FOUND: &str = "find:";

/// Android Auto's typed search (0.20.4's `AutoLibrary.search`): up to 30 songs (each plays the songs found, from it),
/// then 10 albums (playable) and 5 artists (opened).
pub fn auto_search(k: &Kept, phone: &dyn Phone, query: &str) -> Vec<Item> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let r = music::library::search(&k.merged(None), q);
    let art = |src: &str, c: &Option<String>| {
        sources::cover_url(k, phone, src, c.as_deref(), 300).unwrap_or_default()
    };
    let songs = r.tracks.iter().take(30).map(|t| Item {
        id: format!("{FOUND}{q}\n{}", t.key()),
        title: t.title.clone(),
        sub: t.artist.clone(),
        art: art(&t.source_id, &t.cover),
        playable: true,
        browsable: false,
        grid: false,
    });
    let albums = r.albums.iter().take(10).map(|a| Item {
        id: AutoId::Album(a.key()).id(),
        title: a.title.clone(),
        sub: a.artist.clone(),
        art: art(&a.source_id, &a.cover),
        playable: true,
        browsable: false,
        grid: true,
    });
    let artists = r.artists.iter().take(5).map(|a| Item {
        id: AutoId::Artist(a.key()).id(),
        title: a.name.clone(),
        sub: w("mu_artist"),
        art: art(&a.source_id, &a.image),
        playable: false,
        browsable: true,
        grid: true,
    });
    songs.chain(albums).chain(artists).collect()
}

/// Where in what [`auto_tracks`] gives a picked place starts: the song picked from a search, else the start.
pub fn auto_start(id: &str, keys: &[String]) -> usize {
    id.strip_prefix(FOUND)
        .and_then(|rest| rest.rsplit_once('\n'))
        .and_then(|(_, key)| keys.iter().position(|k| k == key))
        .unwrap_or(0)
}

/// What Now playing says a place Android Auto picked came from (a typed search: what was typed).
pub fn auto_from(id: &str) -> String {
    match id.strip_prefix(FOUND) {
        Some(rest) => rest
            .rsplit_once('\n')
            .map(|(q, _)| q.to_string())
            .unwrap_or_default(),
        None => AutoId::parse(id)
            .map(|a| a.from_label().to_string())
            .unwrap_or_default(),
    }
}

/// The songs a playable place plays (playlists' songs come from their server, so the app fetches those).
pub fn auto_tracks(k: &Kept, id: &str, now: i64, seed: u64) -> Vec<String> {
    let m = k.merged(None);
    let liked = || {
        let mut v: Vec<&Track> = m.tracks.iter().filter(|t| t.liked).collect();
        v.sort_by_key(|t| std::cmp::Reverse(t.added));
        v.into_iter().map(Track::key).collect::<Vec<_>>()
    };
    let album = |key: &str| -> Vec<String> {
        m.albums
            .iter()
            .find(|a| a.key() == key)
            .map(|al| {
                music::library::album_tracks(&m, al)
                    .iter()
                    .map(Track::key)
                    .collect()
            })
            .unwrap_or_default()
    };
    match AutoId::parse(id) {
        Some(AutoId::Liked) => liked(),
        Some(AutoId::Recent) => music::plays::recent_keys(&k.plays, now - 30 * 86_400_000, 100)
            .into_iter()
            .filter(|key| k.track(key).is_some())
            .collect(),
        Some(AutoId::Mix) => {
            let keys: Vec<String> = m.tracks.iter().map(Track::key).collect();
            let q = Queue::new(keys, 0, "", true, seed);
            q.order
                .iter()
                .take(300)
                .filter_map(|i| q.keys.get(*i).cloned())
                .collect()
        }
        Some(AutoId::Downloads) => k.downloads.iter().map(|d| d.key.clone()).collect(),
        Some(AutoId::Album(key)) => album(&key),
        Some(AutoId::Pin(kind, src, pid)) => match kind.as_str() {
            "liked" => liked(),
            "album" => album(&format!("{src}|{pid}")),
            "artist" => m
                .tracks
                .iter()
                .filter(|t| t.source_id == src && t.artist_id == pid)
                .map(Track::key)
                .collect(),
            _ => vec![],
        },
        // a song from a typed search: the songs that search finds, as the car showed them
        _ if id.starts_with(FOUND) => id
            .strip_prefix(FOUND)
            .and_then(|rest| rest.rsplit_once('\n'))
            .map(|(q, _)| {
                music::library::search(&m, q)
                    .tracks
                    .iter()
                    .take(30)
                    .map(Track::key)
                    .collect()
            })
            .unwrap_or_default(),
        _ => id
            .strip_prefix("song:")
            .map(|k| vec![k.to_string()])
            .unwrap_or_default(),
    }
}

/// "Hey Google, play …": songs first, then whole albums and artists ("" plays everything shuffled).
pub fn voice(k: &Kept, said: &str, seed: u64) -> (Vec<String>, String) {
    let m = k.merged(None);
    if said.trim().is_empty() {
        return (auto_tracks(k, "mix", 0, seed), w("mu_everything"));
    }
    let r = music::library::search(&m, said);
    if let Some(al) = r
        .albums
        .iter()
        .find(|a| music::matching::norm(&a.title) == music::matching::norm(said))
    {
        return (
            music::library::album_tracks(&m, al)
                .iter()
                .map(Track::key)
                .collect(),
            al.title.clone(),
        );
    }
    if let Some(ar) = r
        .artists
        .iter()
        .find(|a| music::matching::norm(&a.name) == music::matching::norm(said))
    {
        let keys = m
            .tracks
            .iter()
            .filter(|t| music::matching::norm(&t.artist).contains(&music::matching::norm(&ar.name)))
            .map(Track::key)
            .collect();
        return (keys, ar.name.clone());
    }
    if !r.tracks.is_empty() {
        return (r.tracks.iter().map(Track::key).collect(), said.to_string());
    }
    if let Some(al) = r.albums.first() {
        return (
            music::library::album_tracks(&m, al)
                .iter()
                .map(Track::key)
                .collect(),
            al.title.clone(),
        );
    }
    (vec![], String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;
    use music::model::{Account, Album, Snapshot};

    fn kept(dir: &std::path::Path, phone: &FakePhone) -> Kept {
        let mut k = Kept::load(dir, phone);
        k.accounts.insert(
            0,
            Account {
                id: "a".into(),
                kind: "jellyfin".into(),
                name: "Home".into(),
                enabled: true,
                ..Account::default()
            },
        );
        let t = |id: &str, title: &str, liked: bool| Track {
            source_id: "a".into(),
            id: id.into(),
            title: title.into(),
            artist: "Mira".into(),
            album: "Night".into(),
            album_id: "al".into(),
            track_no: id.parse().unwrap(),
            liked,
            duration_ms: 200_000,
            ..Track::default()
        };
        k.libraries.push(Snapshot {
            source_id: "a".into(),
            at: 1,
            albums: vec![Album {
                source_id: "a".into(),
                id: "al".into(),
                title: "Night".into(),
                artist: "Mira".into(),
                ..Album::default()
            }],
            tracks: vec![t("1", "Golden Hour", true), t("2", "Low Tide", false)],
            ..Snapshot::default()
        });
        k
    }

    #[test]
    fn queue_and_now_playing() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let k = kept(dir.path(), &phone);
        let mut p = Player::default();
        p.play(
            vec!["a|1".into(), "a|2".into()],
            0,
            "Album · Night",
            false,
            1,
        );
        let n = p.now_playing(&k);
        assert_eq!(n.title, "Golden Hour");
        assert!(n.can_next && n.playing);
        assert_eq!(
            n.queue,
            vec!["Golden Hour".to_string(), "Low Tide".to_string()]
        );
        assert!(Player::heard(&k, "a|1", 9_000, 0).is_none());
        assert_eq!(Player::heard(&k, "a|1", 10_000, 5).unwrap().key, "a|1");
        assert_eq!(p.save().keys.len(), 2);
        assert_eq!(Player::song_info(&k, p.current(&k).unwrap()).album, "a|al");
    }

    #[test]
    fn sleep_timer() {
        let mut p = Player::default();
        p.set_sleep(Some(25), 0);
        assert_eq!(p.sleep_words(0).unwrap(), "Sleep timer: stops in 25 min");
        assert!(!p.sleep_fade_due(0));
        assert!(p.sleep_fade_due(25 * 60_000 - 10_000));
        p.set_sleep(None, 0);
        assert!(p.sleep_words(0).is_none());
    }

    #[test]
    fn android_auto() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let k = kept(dir.path(), &phone);
        let top: Vec<String> = auto_children(&k, &phone, "root")
            .iter()
            .map(|i| i.id.clone())
            .collect();
        assert_eq!(
            top,
            vec!["home", "playlists", "albums", "artists", "downloads"]
        );
        let home = auto_children(&k, &phone, "home");
        assert_eq!(home.last().unwrap().id, "mix");
        assert_eq!(auto_children(&k, &phone, "albums")[0].id, "al:a|al");
        assert_eq!(
            auto_tracks(&k, "al:a|al", 0, 1),
            vec!["a|1".to_string(), "a|2".to_string()]
        );
        assert_eq!(auto_tracks(&k, "liked", 0, 1), vec!["a|1".to_string()]);
        assert_eq!(voice(&k, "night", 1).0.len(), 2);
        // typed search: the songs, each playing the songs found from it, then the albums
        let found = auto_search(&k, &phone, "  mira ");
        let ids: Vec<&str> = found.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["find:mira\na|1", "find:mira\na|2", "al:a|al"]);
        assert!(found[0].playable && !found[0].browsable);
        assert!(found[2].playable && found[2].grid);
        let keys = auto_tracks(&k, &found[1].id, 0, 1);
        assert_eq!(keys, vec!["a|1".to_string(), "a|2".to_string()]);
        assert_eq!(auto_start(&found[1].id, &keys), 1);
        assert_eq!(auto_start("al:a|al", &keys), 0);
        assert_eq!(auto_from(&found[1].id), "mira");
        assert_eq!(auto_from("al:a|al"), "Album");
        assert!(auto_search(&k, &phone, " ").is_empty());
        assert!(auto_search(&k, &phone, "nothing like it").is_empty());
        assert_eq!(voice(&k, "golden", 1).0, vec!["a|1".to_string()]);
    }
}
