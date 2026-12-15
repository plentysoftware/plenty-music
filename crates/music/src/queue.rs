//! The queue that survives the app being closed (`files/queue.json`, 0.20.4's `MusicPlayer.Saved`), and the queue's
//! own rules: play next, add, take out, move, shuffle, repeat.

use crate::json::{self, Out};

/// What's kept of the queue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saved {
    /// Each song's key, in the person's order.
    pub keys: Vec<String>,
    /// The song playing.
    pub index: i64,
    /// Where in it.
    pub position_ms: i64,
    /// Where the queue came from ("Album · Low Tide Lights").
    pub from: String,
}

impl Saved {
    /// Reads `queue.json` (None when it isn't one).
    pub fn from_text(text: &str) -> Option<Saved> {
        let v = json::parse(text)?;
        let o = v.as_object()?;
        Some(Saved {
            keys: json::strings(o, "keys"),
            index: json::i(o, "index"),
            position_ms: json::i(o, "positionMs"),
            from: json::s(o, "from"),
        })
    }
    /// As 0.20.4 writes it.
    pub fn to_text(&self) -> String {
        json::text(
            &Out::new()
                .v(
                    "keys",
                    serde_json::Value::Array(
                        self.keys
                            .iter()
                            .map(|k| serde_json::Value::String(k.clone()))
                            .collect(),
                    ),
                )
                .i("index", self.index)
                .i("positionMs", self.position_ms)
                .s("from", &self.from)
                .value(),
        )
    }
}

/// Repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Repeat {
    /// Off.
    #[default]
    Off,
    /// The whole queue.
    All,
    /// This song.
    One,
}

impl Repeat {
    /// The next one when tapped (off, all, this song).
    pub fn next(self) -> Repeat {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
}

/// A play queue: songs (by key), the order they play in (shuffled or not), and where it's at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Queue {
    /// Song keys in the person's order.
    pub keys: Vec<String>,
    /// The play order: places in `keys`.
    pub order: Vec<usize>,
    /// The place in `order` playing now.
    pub at: usize,
    /// Shuffle.
    pub shuffle: bool,
    /// Repeat.
    pub repeat: Repeat,
    /// Where it came from.
    pub from: String,
}

/// A small, steady shuffle from a seed (the same seed, the same order: testable).
fn shuffled(n: usize, first: usize, seed: u64) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).filter(|i| *i != first).collect();
    let mut s = seed | 1;
    for i in (1..v.len()).rev() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let j = (s % (i as u64 + 1)) as usize;
        v.swap(i, j);
    }
    if first < n {
        v.insert(0, first);
    }
    v
}

impl Queue {
    /// A new queue playing `start`.
    pub fn new(keys: Vec<String>, start: usize, from: &str, shuffle: bool, seed: u64) -> Queue {
        let n = keys.len();
        let start = start.min(n.saturating_sub(1));
        let order = if shuffle {
            shuffled(n, start, seed)
        } else {
            (0..n).collect()
        };
        let at = order.iter().position(|i| *i == start).unwrap_or(0);
        Queue {
            keys,
            order,
            at,
            shuffle,
            repeat: Repeat::Off,
            from: from.to_string(),
        }
    }

    /// From what was kept.
    pub fn restore(s: &Saved, available: impl Fn(&str) -> bool) -> Queue {
        let mut keys = Vec::new();
        let mut index = 0usize;
        for (i, k) in s.keys.iter().enumerate() {
            if available(k) {
                if i as i64 == s.index {
                    index = keys.len();
                }
                keys.push(k.clone());
            }
        }
        Queue::new(keys, index, &s.from, false, 0)
    }

    /// What to keep.
    pub fn save(&self, position_ms: i64) -> Saved {
        Saved {
            keys: self.keys.clone(),
            index: self.current_index().map(|i| i as i64).unwrap_or(0),
            position_ms,
            from: self.from.clone(),
        }
    }

    /// The place in `keys` playing now.
    pub fn current_index(&self) -> Option<usize> {
        self.order.get(self.at).copied()
    }

    /// The song playing now.
    pub fn current(&self) -> Option<&str> {
        self.current_index()
            .and_then(|i| self.keys.get(i))
            .map(String::as_str)
    }

    /// The song after this one (repeat counted), without moving.
    pub fn peek_next(&self) -> Option<&str> {
        let i = match self.repeat {
            Repeat::One => Some(self.at),
            _ if self.at + 1 < self.order.len() => Some(self.at + 1),
            Repeat::All if !self.order.is_empty() => Some(0),
            _ => None,
        }?;
        self.order
            .get(i)
            .and_then(|k| self.keys.get(*k))
            .map(String::as_str)
    }

    /// Moves on to the next song (`auto`: the song ended by itself, so repeat-one plays it again). False at the end.
    pub fn next(&mut self, auto: bool) -> bool {
        if auto && self.repeat == Repeat::One {
            return !self.order.is_empty();
        }
        if self.at + 1 < self.order.len() {
            self.at += 1;
            true
        } else if self.repeat != Repeat::Off && !self.order.is_empty() {
            self.at = 0;
            true
        } else {
            false
        }
    }

    /// Back a song (previous). False at the start.
    pub fn previous(&mut self) -> bool {
        if self.at > 0 {
            self.at -= 1;
            true
        } else if self.repeat == Repeat::All && !self.order.is_empty() {
            self.at = self.order.len() - 1;
            true
        } else {
            false
        }
    }

    /// Jumps to a place in the play order.
    pub fn jump(&mut self, at: usize) {
        if at < self.order.len() {
            self.at = at;
        }
    }

    /// Songs to play straight after this one.
    pub fn play_next(&mut self, keys: Vec<String>) {
        let mut pos = self.at + 1;
        for k in keys {
            self.keys.push(k);
            let idx = self.keys.len() - 1;
            if self.order.is_empty() {
                self.order.push(idx);
                pos = 1;
            } else {
                self.order.insert(pos.min(self.order.len()), idx);
                pos += 1;
            }
        }
    }

    /// Songs at the end.
    pub fn add(&mut self, keys: Vec<String>) {
        for k in keys {
            self.keys.push(k);
            self.order.push(self.keys.len() - 1);
        }
    }

    /// Takes one out (a place in the play order); the song playing can't be taken out.
    pub fn remove(&mut self, at: usize) -> bool {
        if at == self.at || at >= self.order.len() {
            return false;
        }
        let Some(idx) = self.order.get(at).copied() else {
            return false;
        };
        self.order.remove(at);
        if at < self.at {
            self.at -= 1;
        }
        self.keys.remove(idx);
        for o in self.order.iter_mut() {
            if *o > idx {
                *o -= 1;
            }
        }
        true
    }

    /// Shuffle on or off, keeping the song playing.
    pub fn set_shuffle(&mut self, on: bool, seed: u64) {
        let cur = self.current_index().unwrap_or(0);
        self.shuffle = on;
        self.order = if on {
            shuffled(self.keys.len(), cur, seed)
        } else {
            (0..self.keys.len()).collect()
        };
        self.at = self.order.iter().position(|i| *i == cur).unwrap_or(0);
    }

    /// Up next: (place in the play order, key) after the song playing.
    pub fn up_next(&self) -> Vec<(usize, String)> {
        self.order
            .iter()
            .enumerate()
            .skip(self.at + 1)
            .filter_map(|(p, i)| self.keys.get(*i).map(|k| (p, k.clone())))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("a|{i}")).collect()
    }

    #[test]
    fn saved_round_trip() {
        let t = r#"{"keys":["a|1","b|2"],"index":1,"positionMs":61000,"from":"Album · Night"}"#;
        assert_eq!(Saved::from_text(t).unwrap().to_text(), t);
        assert!(Saved::from_text("x").is_none());
    }

    #[test]
    fn restore_skips_missing_songs() {
        let s = Saved {
            keys: keys(4),
            index: 2,
            position_ms: 0,
            from: String::new(),
        };
        let q = Queue::restore(&s, |k| k != "a|0");
        assert_eq!(q.current(), Some("a|2"));
        assert_eq!(q.keys.len(), 3);
    }

    #[test]
    fn next_previous_repeat() {
        let mut q = Queue::new(keys(3), 0, "", false, 1);
        assert!(q.next(true));
        assert!(q.next(true));
        assert!(!q.next(true));
        q.repeat = Repeat::All;
        assert!(q.next(false));
        assert_eq!(q.current(), Some("a|0"));
        q.repeat = Repeat::One;
        assert!(q.next(true));
        assert_eq!(q.current(), Some("a|0"));
        assert_eq!(q.peek_next(), Some("a|0"));
    }

    #[test]
    fn play_next_and_remove() {
        let mut q = Queue::new(keys(3), 0, "", false, 1);
        q.play_next(vec!["b|9".into()]);
        assert_eq!(q.up_next()[0].1, "b|9");
        assert!(!q.remove(0));
        assert!(q.remove(1));
        assert_eq!(q.up_next()[0].1, "a|1");
    }

    #[test]
    fn shuffle_keeps_the_song_and_every_song() {
        let mut q = Queue::new(keys(20), 5, "", false, 1);
        q.set_shuffle(true, 42);
        assert_eq!(q.current(), Some("a|5"));
        let mut o = q.order.clone();
        o.sort_unstable();
        assert_eq!(o, (0..20).collect::<Vec<_>>());
        q.set_shuffle(false, 0);
        assert_eq!(q.current(), Some("a|5"));
    }
}
