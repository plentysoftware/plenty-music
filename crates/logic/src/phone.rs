//! What Music's logic asks of the phone. On Android the app's `android.rs` answers through Plenty Core's shell; in
//! tests, `fake` answers. Everything has a harmless default.

use std::path::PathBuf;

/// The phone, as Music's logic sees it.
pub trait Phone {
    /// Now, ms since 1970.
    fn now(&self) -> i64;
    /// The phone's time zone (IANA name).
    fn zone(&self) -> String {
        "UTC".into()
    }
    /// Random bytes (new ids, Subsonic's salt).
    fn seed(&self) -> Vec<u8>;
    /// The app's own folder (holding 0.20.4's `files/` and `shared_prefs/`), or None on a computer.
    fn app_dir(&self) -> Option<PathBuf>;
    /// Opens bytes sealed by a Keystore key (0.20.4's `plenty_music_secrets`).
    fn open_sealed(&self, _alias: &str, _sealed: &[u8]) -> Option<Vec<u8>> {
        None
    }
    /// Seals bytes with a Keystore key.
    fn seal(&self, _alias: &str, _plain: &[u8]) -> Option<Vec<u8>> {
        None
    }
    /// `plenty-music-<Android id>` (Jellyfin's device id, as 0.20.4).
    fn device_id(&self) -> String {
        "plenty-music-phone".into()
    }
    /// The phone's model ("Pixel 9a").
    fn model(&self) -> String {
        "Phone".into()
    }
    /// The phone's maker ("Google").
    fn maker(&self) -> String {
        String::new()
    }
    /// On mobile data now (not Wi-Fi).
    fn on_mobile_data(&self) -> bool {
        false
    }
    /// What's playing out of the phone ("This phone", "Headphones", a Bluetooth name).
    fn output(&self) -> String {
        "This phone".into()
    }
    /// Runs a background job soon.
    fn run_job(&self, _job: &str, _network: bool) {}
    /// A line in the phone's log: ids and counts only.
    fn log(&self, _line: &str) {}
    /// Whether the person has allowed a permission now (`audio`, `notifications`, `microphone`, `nearby`).
    fn permission_allowed(&self, _permission: &str) -> bool {
        false
    }
}

/// The phone's time zone, as jiff knows it.
pub fn tz(phone: &dyn Phone) -> jiff::tz::TimeZone {
    jiff::tz::TimeZone::get(&phone.zone()).unwrap_or(jiff::tz::TimeZone::UTC)
}

/// A moment's hour of the day on the phone.
pub fn hour_of(phone: &dyn Phone, ms: i64) -> usize {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.to_zoned(tz(phone)).hour() as usize)
        .unwrap_or(0)
}

/// The start of this month, this year, on the phone (ms).
pub fn period_start(phone: &dyn Phone, period: Period) -> i64 {
    let Ok(now) = jiff::Timestamp::from_millisecond(phone.now()) else {
        return 0;
    };
    let z = now.to_zoned(tz(phone));
    let date = match period {
        Period::Month => z.date().first_of_month(),
        Period::Year => jiff::civil::date(z.year(), 1, 1),
        Period::All => return 0,
    };
    date.to_zoned(tz(phone))
        .map(|d| d.timestamp().as_millisecond())
        .unwrap_or(0)
}

/// The listening story's periods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    /// This month.
    Month,
    /// This year.
    Year,
    /// All time.
    All,
}

/// A new UUID from the phone's random bytes.
pub fn uuid(phone: &dyn Phone) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(phone.seed());
    h.update(phone.now().to_le_bytes());
    let d = h.finalize();
    let mut b = [0u8; 16];
    for (o, i) in b.iter_mut().zip(d.iter()) {
        *o = *i;
    }
    if let Some(x) = b.get_mut(6) {
        *x = (*x & 0x0f) | 0x40;
    }
    if let Some(x) = b.get_mut(8) {
        *x = (*x & 0x3f) | 0x80;
    }
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let part = |a: usize, b: usize| hex.get(a..b).unwrap_or("");
    format!(
        "{}-{}-{}-{}-{}",
        part(0, 8),
        part(8, 12),
        part(12, 16),
        part(16, 20),
        part(20, 32)
    )
}

/// Eight random bytes (Subsonic's salt).
pub fn salt(phone: &dyn Phone) -> [u8; 8] {
    let s = phone.seed();
    let mut b = [0u8; 8];
    for (o, i) in b
        .iter_mut()
        .zip(s.iter().chain(phone.now().to_le_bytes().iter()))
    {
        *o = *i;
    }
    b
}

/// The background jobs.
pub mod jobs {
    /// Plenty Connect's sync.
    pub const SYNC: &str = "sync";
    /// A scheduled backup.
    pub const BACKUP: &str = "backup";
    /// Refreshing sources that are old.
    pub const REFRESH: &str = "refresh";
    /// Downloads (and smart downloads).
    pub const DOWNLOADS: &str = "downloads";
}
