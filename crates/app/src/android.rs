//! On Android: the app's start, the shell's hooks (the media session's buttons and Android Auto's browsing, Bluetooth
//! devices, background jobs) and the phone's side of [`music_logic::phone::Phone`] and [`crate::AppPhone`], all through
//! Plenty Core's shell.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

use music_logic::keep::Kept;
use music_logic::phone::Phone;
use plenty_shell::phone::Phone as ShellPhone;
use plenty_shell::playing::{Event, NowPlaying};
use plenty_sync::calendar_bridge::Zone as _;
use plenty_sync::http::Http;
use plenty_sync::phone::keep::Sealer;

use crate::MusicWindow;

/// Plenty Connect's client, made once.
static CLIENT: OnceLock<Option<Arc<plenty_sync::Client>>> = OnceLock::new();

/// The client: its details in a plenty-store in the app's own folder (`connect`), signing with the Keystore key
/// 0.20.4 made, the same install and phone group as 0.20.4, so a joined phone stays joined (Plenty Core's takeover
/// reads 0.20.4's join details once).
fn client(p: &ShellPhone) -> Option<Arc<plenty_sync::Client>> {
    CLIENT
        .get_or_init(|| {
            let files = p.files()?;
            let store = Arc::new(plenty_store::Store::open(&files.join("connect")).ok()?);
            if let Some(dir) = files.parent() {
                let left = plenty_store::takeover::read_left(dir, &["plenty_connect"]);
                if let Some(old) = left.prefs.get("plenty_connect") {
                    let old: std::collections::BTreeMap<String, serde_json::Value> =
                        old.iter().map(|(k, v)| (k.clone(), v.plain())).collect();
                    let n = plenty_sync::client::take_over(store.as_ref(), &old).unwrap_or(0);
                    p.log(&format!("connect: took over {n} details"));
                }
            }
            let key = plenty_shell::android::KeystoreKey::for_phone(
                p,
                &plenty_shell::key_alias(music_logic::APP),
            )
            .ok()?;
            let info = plenty_sync::AppInfo {
                app: music_logic::APP.into(),
                version: music_logic::VERSION.into(),
                group: plenty_shell::phone::group(p),
                install: plenty_shell::phone::install(p),
            };
            Some(Arc::new(plenty_sync::Client::new(
                info,
                Arc::new(plenty_sync::http::UreqHttp::new()),
                Arc::new(key),
                store,
                Arc::new(plenty_sync::SystemClock),
            )))
        })
        .clone()
}

/// The network, made once.
static HTTP: OnceLock<Arc<dyn Http>> = OnceLock::new();

fn http() -> Arc<dyn Http> {
    HTTP.get_or_init(|| Arc::new(plenty_sync::http::UreqHttp::new()))
        .clone()
}

/// Random bytes from the system.
fn random(b: &mut [u8]) {
    use std::io::Read;
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(b);
    }
}

/// The shell's phone, as Music's screens and hooks ask of it.
struct Android<'a>(&'a ShellPhone);

impl Phone for Android<'_> {
    fn now(&self) -> i64 {
        crate::now_ms()
    }
    fn zone(&self) -> String {
        plenty_shell::zone::PhoneZone::new(self.0).id()
    }
    fn seed(&self) -> Vec<u8> {
        let mut b = [0u8; 16];
        random(&mut b);
        b.to_vec()
    }
    fn app_dir(&self) -> Option<PathBuf> {
        self.0.files().and_then(|f| f.parent().map(PathBuf::from))
    }
    fn open_sealed(&self, alias: &str, sealed: &[u8]) -> Option<Vec<u8>> {
        plenty_shell::secret::KeystoreSealer::named(self.0, alias)
            .ok()?
            .open(sealed)
    }
    fn seal(&self, alias: &str, plain: &[u8]) -> Option<Vec<u8>> {
        plenty_shell::secret::KeystoreSealer::named(self.0, alias)
            .ok()?
            .seal(plain)
            .ok()
    }
    fn device_id(&self) -> String {
        // 0.20.4's Jellyfin device id, `plenty-music-<ANDROID_ID>`: Android gives the same ID to an app with the same
        // signing key, so the server sees the same device after the update
        format!(
            "plenty-music-{}",
            plenty_shell::phone::android_id(self.0).unwrap_or_else(|| "phone".into())
        )
    }
    fn on_mobile_data(&self) -> bool {
        plenty_shell::net::local_address(self.0).is_none()
    }
    fn run_job(&self, job: &str, network: bool) {
        let _ = plenty_shell::background::schedule(
            self.0,
            job,
            plenty_shell::background::When::Once(0),
            network,
        );
    }
    fn model(&self) -> String {
        plenty_shell::phone::device_name(self.0)
    }
    fn output(&self) -> String {
        plenty_shell::playing::output(self.0)
    }
    fn log(&self, line: &str) {
        self.0.log(line);
    }
    fn permission_allowed(&self, permission: &str) -> bool {
        permission_name(self.0, permission)
            .map(|p| plenty_shell::permission::has(self.0, p))
            .unwrap_or(false)
    }
}

/// Android's name for one of Music's permissions (`audio`, `notifications`, `microphone`, `nearby`).
fn permission_name(p: &ShellPhone, permission: &str) -> Option<&'static str> {
    Some(match permission {
        "notifications" => plenty_shell::permission::NOTIFICATIONS,
        "camera" => plenty_shell::permission::CAMERA,
        "microphone" => "android.permission.RECORD_AUDIO",
        "audio" if plenty_shell::phone::sdk(p) >= 33 => "android.permission.READ_MEDIA_AUDIO",
        "audio" => "android.permission.READ_EXTERNAL_STORAGE",
        "nearby" if plenty_shell::phone::sdk(p) >= 31 => "android.permission.BLUETOOTH_CONNECT",
        _ => return None,
    })
}

impl crate::AppPhone for Android<'static> {
    fn genuine(&self) -> Option<bool> {
        match plenty_privacy::genuine::verdict(&plenty_shell::signer::digests(self.0)) {
            plenty_privacy::genuine::Genuine::Yes => Some(true),
            plenty_privacy::genuine::Genuine::NotOurs => Some(false),
            plenty_privacy::genuine::Genuine::Unknown => None,
        }
    }
    fn mic(&self, each: Option<crate::MicSink>) -> Result<(), String> {
        match each {
            Some(mut f) => plenty_shell::audio::start_mic(
                self.0,
                plenty_shell::audio::MicSpec {
                    rate: music::listen::RATE,
                    channels: 1,
                    device: 0,
                    call: false,
                    noise: false,
                    agc: false,
                },
                move |p| f(p),
            ),
            None => plenty_shell::audio::stop_mic(self.0),
        }
    }
    fn can_record(&self) -> bool {
        plenty_shell::permission::has(self.0, "android.permission.RECORD_AUDIO")
    }
    fn downloads_note(&self, now: Option<(usize, usize, String)>, failed: usize) {
        downloads_note(self.0, now, failed);
    }
    fn run_later(&self, job: &str, secs: i64) {
        let _ = plenty_shell::background::schedule(
            self.0,
            job,
            plenty_shell::background::When::Once(secs.max(0)),
            true,
        );
    }
    fn sync_keep(&self) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
        sync_keep(self.0)
    }
    fn other_sync(
        &self,
        listen_ms: i64,
        manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        let p = self.0;
        std::thread::spawn(move || then(other_sync_here(p, listen_ms, manual)));
    }
    fn pair(
        &self,
        scanned: Option<String>,
        show: Box<dyn Fn(String) + Send + Sync>,
        check: Box<dyn Fn(String, String) -> bool + Send + Sync>,
        stop: Arc<std::sync::atomic::AtomicBool>,
        then: crate::PairDone,
    ) {
        use plenty_sync::phone::runner::{pair_scan, pair_show, PairProblem};
        let p = self.0;
        std::thread::spawn(move || {
            let (Some(keep), Ok(wifi)) = (sync_keep(p), plenty_shell::nearby::Wifi::new(p)) else {
                then(Err(PairProblem::NoWifi));
                return;
            };
            let name = plenty_shell::phone::device_name(p);
            let ask = |n: &str, c: &str| check(n.to_string(), c.to_string());
            let now = crate::now_ms;
            let r = match scanned {
                Some(text) => pair_scan(
                    &keep,
                    music_logic::devices::APP,
                    &name,
                    &wifi,
                    &text,
                    &ask,
                    &now,
                ),
                None => pair_show(
                    &keep,
                    music_logic::devices::APP,
                    &name,
                    &wifi,
                    &|l| show(l.to_string()),
                    &ask,
                    &stop,
                    &now,
                ),
            };
            then(r);
        });
    }
    fn pair_offers(
        &self,
        mine: Vec<String>,
        then: Box<dyn FnOnce(Vec<plenty_sync::family::PairOffer>) + Send>,
    ) {
        let p = self.0;
        std::thread::spawn(move || then(plenty_shell::family::pair_offers(p, &mine)));
    }
    fn pair_used_by(&self, id: String, then: Box<dyn FnOnce(Vec<String>) + Send>) {
        let p = self.0;
        std::thread::spawn(move || then(plenty_shell::family::pair_used_by(p, &id)));
    }
    fn unpair_everywhere(&self, id: String) {
        let p = self.0;
        std::thread::spawn(move || plenty_shell::family::unpair_everywhere(p, &id));
    }
    fn app_label(&self, package: &str) -> Option<String> {
        plenty_shell::family::app_label(self.0, package)
    }
    fn http(&self) -> Arc<dyn Http> {
        http()
    }
    fn open_link(&self, url: &str) {
        let _ = plenty_shell::files::open_link(self.0, url);
    }
    fn open_system(&self, page: &str) {
        let _ = plenty_shell::files::open_system(self.0, page);
    }
    fn secure_screen(&self, on: bool) {
        let _ = plenty_shell::files::secure_screen(self.0, on);
    }
    fn copy(&self, text: &str) {
        let _ = plenty_shell::files::copy_text(self.0, "Plenty Music", text);
    }
    fn share_text(&self, title: &str, words: &str) {
        let _ = plenty_shell::files::share_text(self.0, title, words);
    }
    fn ask(&self, permission: &str) {
        let Some(p) = permission_name(self.0, permission) else {
            return;
        };
        let _ = plenty_shell::permission::ask(self.0, &[p]);
    }
    fn media(&self, now: &NowPlaying, cover: Option<&[u8]>) {
        if let Err(e) = plenty_shell::playing::update(self.0, now, cover) {
            self.0.log(&format!("media session: {} words", e.len()));
        }
    }
    fn media_stop(&self) {
        plenty_shell::playing::stop(self.0);
    }
    fn phone_songs(&self) -> Vec<plenty_shell::playing::PhoneSong> {
        plenty_shell::playing::phone_songs(self.0)
    }
    fn android(&self) -> String {
        format!("API {}", plenty_shell::phone::sdk(self.0))
    }
    fn add_widget(&self, which: &str) -> bool {
        let receiver = if which == "add_listen_widget" {
            music_logic::widgets::LISTEN
        } else {
            music_logic::widgets::NOW_PLAYING
        };
        plenty_shell::widget::can_pin(self.0) && plenty_shell::widget::request_pin(self.0, receiver)
    }
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(i32) + Send>) {
        let title = plenty_ui::words::word("plenty_core_lock_fingerprint").to_string();
        let cancel = plenty_ui::words::word("cancel").to_string();
        let _ = plenty_shell::biometric::ask(self.0, &title, &cancel, move |a| {
            then(match a {
                plenty_shell::biometric::Answer::Yes => 1,
                plenty_shell::biometric::Answer::No => 0,
                plenty_shell::biometric::Answer::NotHere => -1,
            });
        });
    }
    fn nearby(&self) -> Option<(String, String)> {
        let host = plenty_shell::net::local_address(self.0)?.to_string();
        Some((host, plenty_shell::phone::package(self.0)?))
    }
    fn scan_code(&self, prompt: &str, then: Box<dyn FnOnce(Option<String>) + Send>) {
        let _ = plenty_shell::files::pick(
            self.0,
            &plenty_shell::files::Pick::Code(prompt.into()),
            then,
        );
    }
    fn client(&self) -> Option<Arc<plenty_sync::Client>> {
        client(self.0)
    }
    fn device_name(&self) -> String {
        plenty_shell::phone::device_name(self.0)
    }
    fn join_host(
        &self,
        app: &str,
        syncs: Vec<String>,
        join: Box<dyn Fn(plenty_sync::link::JoinLink, bool) -> Result<(), String>>,
    ) -> Option<std::rc::Rc<dyn plenty_ui::join_start::Host>> {
        let p: &'static ShellPhone = self.0;
        Some(std::rc::Rc::new(
            plenty_shell::join::ShellJoin::new(
                p,
                app,
                move || client(p).is_some_and(|c| c.is_joined() && !c.needs_rejoin()),
                join,
            )
            .with_syncs(syncs),
        ))
    }
    fn feedback_details(&self) -> String {
        let a = plenty_shell::crash::about(self.0);
        plenty_ui::feedback::details(
            &a.name,
            Some(&a.version),
            None,
            &a.android,
            a.api,
            &a.maker,
            &a.model,
        )
    }
    fn every(&self, job: &str, minutes: i64) {
        if minutes > 0 {
            let _ = plenty_shell::background::schedule(
                self.0,
                &format!("{job}_every"),
                plenty_shell::background::When::Every(minutes.max(15)),
                true,
            );
        }
    }
    fn has_backup_password(&self) -> bool {
        plenty_shell::secret::has_backup_password(self.0)
    }
    fn backup_password(&self) -> Option<String> {
        plenty_shell::secret::backup_password(self.0)
    }
    fn set_backup_password(&self, password: Option<&str>) -> Result<(), String> {
        plenty_shell::secret::set_backup_password(self.0, password)
    }
    fn pick_folder(&self, then: Box<dyn FnOnce(Option<String>) + Send>) {
        let _ = plenty_shell::files::pick(self.0, &plenty_shell::files::Pick::Folder, then);
    }
    fn backup_into(
        &self,
        tree: &str,
        bytes: &[u8],
        name: &str,
        local: &str,
        keep: usize,
    ) -> Result<(), String> {
        backup_into(self.0, tree, bytes, name, local, keep)
    }
    fn schedule_smart(&self, on: bool) {
        schedule_smart(self.0, on);
    }
    fn wifi_address(&self) -> Option<std::net::IpAddr> {
        plenty_shell::net::local_address(self.0)
    }
    fn widgets_changed(&self) {
        let _ = plenty_shell::widget::refresh_all(self.0);
    }
    fn country(&self) -> String {
        plenty_shell::phone::country(self.0).unwrap_or_else(|| "AU".into())
    }
    fn save_file(
        &self,
        name: &str,
        mime: &str,
        bytes: Vec<u8>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        let p = self.0;
        let pick = plenty_shell::files::Pick::Create(mime.into(), name.into());
        let _ = plenty_shell::files::pick(p, &pick, move |got| {
            then(
                got.is_some_and(|address| plenty_shell::files::write(p, &address, &bytes).is_ok()),
            );
        });
    }
    fn pick_file(&self, mime: &str, then: Box<dyn FnOnce(Option<Vec<u8>>) + Send>) {
        let p = self.0;
        let _ = plenty_shell::files::pick(
            p,
            &plenty_shell::files::Pick::Open(mime.into()),
            move |got| {
                then(got.and_then(|address| {
                    plenty_shell::files::read(p, &address)
                        .ok()
                        .filter(|b| b.len() <= music::playlists::MAX_BYTES)
                }));
            },
        );
    }
}

/// Plenty Core's SMB client for Music's network folders (Core 0.33.0's `smb::Share`): a share opened for each call,
/// signed in as the source's user (a guest with none).
struct ShellSmb(&'static ShellPhone);

impl ShellSmb {
    fn open(
        &self,
        a: &music::model::Account,
        address: &plenty_shell::smb::Address,
    ) -> Result<plenty_shell::smb::Share<'static>, String> {
        let user = if a.user.is_empty() {
            address.user.clone()
        } else {
            a.user.clone()
        };
        plenty_shell::smb::Share::open(self.0, address, &user, &a.password, false)
            .map_err(|p| p.words().to_string())
    }
}

impl music_logic::smb::Client for ShellSmb {
    fn list(
        &self,
        a: &music::model::Account,
        address: &plenty_shell::smb::Address,
        folder: &str,
    ) -> Result<Vec<music_logic::smb::Entry>, String> {
        let share = self.open(a, address)?;
        share
            .list(folder)
            .map(|items| {
                items
                    .into_iter()
                    .map(|i| music_logic::smb::Entry {
                        path: i.path,
                        folder: i.folder,
                        modified: i.modified,
                    })
                    .collect()
            })
            .map_err(|p| p.words().to_string())
    }
    fn download(
        &self,
        a: &music::model::Account,
        address: &plenty_shell::smb::Address,
        path: &str,
        to: &std::path::Path,
    ) -> Result<(), String> {
        self.open(a, address)?
            .download(path, to)
            .map_err(|p| p.words().to_string())
    }
}

/// Music's network folders reach their shares through the shell (once).
fn smb_on(p: &'static ShellPhone) {
    music_logic::smb::set(Box::new(ShellSmb(p)));
}

/// What the media hook reads Android Auto's lists from (loaded again after 30 seconds: the app may have changed it).
static AUTO: Mutex<Option<(i64, Kept)>> = Mutex::new(None);

fn kept_for_auto(p: &Android<'_>) -> Option<Kept> {
    let mut g = AUTO.lock().unwrap_or_else(|e| e.into_inner());
    let now = crate::now_ms();
    let fresh = matches!(g.as_ref(), Some((at, _)) if now - at < 30_000);
    if !fresh {
        let dir = p.app_dir()?;
        *g = Some((now, Kept::load(&dir, p)));
    }
    g.as_ref().map(|(_, k)| k.clone())
}

/// The media session's buttons, Android Auto's browsing and voice, focus, unplugging and Bluetooth devices.
fn media_hook(event: &Event, p: &ShellPhone) -> Option<String> {
    start_sound(p);
    let ui = crate::UI_ALIVE.load(std::sync::atomic::Ordering::SeqCst);
    let phone = Android(p);
    match event {
        Event::Browse(id) => {
            let k = kept_for_auto(&phone)?;
            Some(plenty_shell::playing::items_json(&crate::media_items(
                &k, &phone, id,
            )))
        }
        Event::Find(q) => {
            // Android Auto's typed search: songs, albums and artists, as 0.20.4 showed them
            let k = kept_for_auto(&phone)?;
            Some(plenty_shell::playing::items_json(
                &music_logic::player::auto_search(&k, &phone, q),
            ))
        }
        Event::WakeChoices => {
            let k = Kept::load(&phone.app_dir()?, &phone);
            Some(crate::more::wake_choices(&k))
        }
        Event::WakePause => {
            if ui {
                crate::work::back_sure(crate::more::wake_pause);
            } else {
                head_send(HeadJob::Media(Event::Pause));
            }
            Some("ok".into())
        }
        Event::Wake { what, fade } => {
            if what == "stop" || what == "pause" {
                if ui {
                    crate::work::back_sure(crate::more::wake_pause);
                } else {
                    head_send(HeadJob::Media(Event::Pause));
                }
                return Some("ok".into());
            }
            let k = Kept::load(&phone.app_dir()?, &phone);
            let keys = crate::more::wake_keys(&k, &phone, &http(), what);
            if keys.is_empty() {
                return None;
            }
            // the open screens play it, or the media service by itself while Music is closed
            if ui {
                crate::sound::fade_in_next(*fade);
                crate::work::back_sure(move |w, u| crate::more::wake_play(w, u, keys));
            } else {
                head_send(HeadJob::Wake(keys, *fade));
            }
            Some("ok".into())
        }
        other => {
            let ev = other.clone();
            if ui {
                let _ = slint::invoke_from_event_loop(move || crate::work::media_event(&ev));
            } else {
                head_send(HeadJob::Media(ev));
            }
            None
        }
    }
}

/// Background jobs: downloads waiting, and smart downloads worked out again (every 6 hours while it's on).
fn background_hook(job: &str, p: &ShellPhone) -> bool {
    // offline mode, the proxy and What this app sent hold for a job run without the app open too
    crate::sent_dir(p.files());
    // (a network folder's songs download once Music has been opened since the phone started: the SMB client needs
    // the app's own phone, which a job alone doesn't have; until then they wait)
    if let Some(dir) = Android(p).app_dir() {
        let _ = crate::apply_outside(&crate::shared_of(&Kept::load(&dir, &Android(p))));
    }
    let phone = Android(p);
    let Some(dir) = phone.app_dir() else {
        return true;
    };
    let mut k = Kept::load(&dir, &phone);
    let check: fn(&str) -> bool = music_logic::net::allowed;
    let h = http();
    let n = music_logic::sources::Net {
        http: &h,
        check: &check,
    };
    if job.starts_with(music_logic::devices::JOB) {
        let ran = other_sync_here(p, plenty_sync::phone::runner::BACKGROUND_MS, false);
        if ran.changed > 0 && crate::UI_ALIVE.load(std::sync::atomic::Ordering::SeqCst) {
            crate::work::back_sure(|_, u| crate::othersync::reload(u));
        }
        // the next meeting with the paired phones, on the clock's whole interval
        if let Some(keep) = sync_keep(p) {
            let minutes = k
                .state
                .get("other_sync_every")
                .and_then(|v| v.as_int())
                .filter(|m| *m >= 15)
                .unwrap_or(60);
            if let Some(ms) = music_logic::devices::delay_ms(&phone, &keep, minutes) {
                let _ = plenty_shell::background::schedule(
                    p,
                    music_logic::devices::JOB,
                    plenty_shell::background::When::Once(ms / 1000),
                    false,
                );
            }
        }
        return true;
    }
    if job.starts_with(crate::connect::JOB) || job.starts_with(crate::glue::BACKUP_JOB) {
        let c = client(p);
        if job.starts_with(crate::connect::JOB) {
            if let Some(c) = c.as_ref() {
                let _ = crate::connect::round(&mut k, c, crate::now_ms());
            }
        }
        let joined = c.as_ref().is_some_and(|c| c.is_joined());
        if crate::glue::due(&k, joined, crate::now_ms()) {
            let password = plenty_shell::secret::backup_password(p);
            let into =
                |t: &str, b: &[u8], n: &str, l: &str, keep: usize| backup_into(p, t, b, n, l, keep);
            let _ = crate::glue::back_up(&mut k, &phone, c, password, &into);
        }
        return true;
    }
    if job.starts_with(music_logic::downloads::SMART_JOB) {
        let songs: Vec<music::model::Track> = music_logic::downloads::smart_playlists(&k)
            .iter()
            .filter_map(|pl| music_logic::sources::playlist_tracks(&k, &phone, &n, pl).ok())
            .flatten()
            .collect();
        music_logic::downloads::plan_smart(&mut k, songs, crate::now_ms());
    }
    if job.starts_with(music_logic::downloads::JOB)
        || job.starts_with(music_logic::downloads::SMART_JOB)
    {
        let folder = crate::more::download_folder(&k);
        while let Some((t, manual)) = music_logic::downloads::next(&mut k) {
            match music_logic::downloads::fetch(&k, &phone, &n, &t, &folder, None, manual) {
                Ok(e) => music_logic::downloads::done(&mut k, e),
                Err(music_logic::downloads::Stopped::Skip(_)) => {
                    music_logic::downloads::skip(&mut k, &t.key())
                }
                Err(music_logic::downloads::Stopped::Wait(_)) => break,
            }
        }
    }
    true
}

/// Writes a backup into the picked folder (Plenty Core's schedule: locked with the backup password, the newest kept).
fn backup_into(
    p: &ShellPhone,
    tree: &str,
    bytes: &[u8],
    name: &str,
    local: &str,
    keep: usize,
) -> Result<(), String> {
    use plenty_sync::phone::folder::Folder;
    let folder = plenty_shell::files::TreeFolder::new(p, tree);
    let password = plenty_shell::secret::backup_password(p);
    plenty_backup::schedule::run(
        bytes,
        "music",
        name,
        local,
        password.as_deref(),
        keep,
        |n| folder.write(None, n),
        || {
            folder
                .list(None)
                .map(|l| l.into_iter().map(|f| f.name).collect())
        },
        |n| folder.remove(None, n),
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// Smart downloads come round every 6 hours while they're on.
pub fn schedule_smart(p: &ShellPhone, on: bool) {
    let job = format!("{}_every", music_logic::downloads::SMART_JOB);
    if on {
        let _ = plenty_shell::background::schedule(
            p,
            &job,
            plenty_shell::background::When::Every(360),
            true,
        );
    } else {
        let _ = plenty_shell::background::cancel(p, &job);
    }
}

/// The widgets: Now playing (a tap on its buttons goes to the player) and Listen.
fn widget_hook(
    widget: i32,
    tap: Option<&str>,
    p: &ShellPhone,
) -> Option<plenty_shell::widget::WidgetView> {
    start_sound(p);
    let phone = Android(p);
    let mut k = Kept::load(&phone.app_dir()?, &phone);
    let provider = plenty_shell::widget::provider_of(p, widget).unwrap_or_default();
    if provider.ends_with("ListenWidget") {
        return Some(music_logic::widgets::listen(&mut k, &phone));
    }
    if let Some(t) = tap {
        let ev = match t {
            "play" => Some(Event::Play),
            "next" => Some(Event::Next),
            "previous" => Some(Event::Previous),
            _ => None,
        };
        if let Some(ev) = ev {
            if crate::UI_ALIVE.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = slint::invoke_from_event_loop(move || crate::work::media_event(&ev));
            } else {
                head_send(HeadJob::Media(ev));
            }
        }
    }
    let playing = crate::PLAYING.load(std::sync::atomic::Ordering::Relaxed);
    Some(music_logic::widgets::now_playing(&k, playing))
}

/// Where the app was asked to open (the widgets, the tile, Android's app-settings button), or None.
fn opened_place(phone: &ShellPhone) -> Option<String> {
    plenty_shell::widget::opened_at(phone, &[])
        .or_else(|| {
            plenty_shell::widget::opened_link(phone, "plentyconnect").map(|l| format!("join:{l}"))
        })
        .or_else(|| {
            (plenty_shell::widget::opened_action(phone).as_deref()
                == Some(plenty_shell::widget::SETTINGS_ACTION))
            .then(|| "settings".to_string())
        })
}

/// A playlist shared in as text, or an M3U or XSPF file opened with Music.
fn opened_file(phone: &ShellPhone) -> Option<(Vec<u8>, Option<String>)> {
    if let Some(f) = plenty_shell::inbound::handed(phone).into_iter().next() {
        let bytes =
            plenty_shell::inbound::read_handed(phone, &f, music::playlists::MAX_BYTES as u64)
                .ok()?;
        return Some((bytes, Some(f.name)));
    }
    plenty_shell::widget::opened_text(phone).map(|t| (t.into_bytes(), None))
}

/// Hands where the app was opened to the screens (once the window runs).
fn hand_opened(phone: &'static ShellPhone) {
    if let Some(place) = opened_place(phone) {
        let _ = slint::invoke_from_event_loop(move || {
            crate::work::back(move |w, u| crate::more::open_at(w, u, &place))
        });
    }
    if let Some((bytes, name)) = opened_file(phone) {
        let _ = slint::invoke_from_event_loop(move || {
            crate::work::back(move |w, u| crate::more::import_bytes(w, u, &bytes, name.as_deref()))
        });
    }
}

/// The downloads notification's number.
const DOWNLOADS_NOTE: i32 = 4_101;

/// The downloads notification (handover §6.5): "Downloading 12 of 40", the song, a bar and Pause; afterwards, if
/// some failed, "3 songs couldn't download" with Try again; otherwise it goes.
fn downloads_note(p: &ShellPhone, now: Option<(usize, usize, String)>, failed: usize) {
    use plenty_shell::notify;
    let w = music_logic::w;
    let fill = |key: &str, a: &[&str]| music::words::fill(key, a);
    match now {
        Some((done, total, song)) => {
            let note = notify::Notice {
                id: DOWNLOADS_NOTE,
                channel: "music_downloads".into(),
                title: fill(
                    "mu_downloading_n",
                    &[&(done + 1).min(total).to_string(), &total.to_string()],
                ),
                text: song,
                actions: vec![("dl_pause".into(), w("mu_pause"))],
                ongoing: true,
                silent: true,
                ..notify::Notice::default()
            };
            let _ = notify::show_progress(p, &note, done as i32, total as i32);
        }
        None if failed > 0 => {
            let note = notify::Notice {
                id: DOWNLOADS_NOTE,
                channel: "music_downloads".into(),
                title: music::words::count("mu_couldnt_download", failed as i64),
                text: w("mu_check_connection"),
                actions: vec![("dl_retry".into(), w("mu_try_again"))],
                silent: true,
                ..notify::Notice::default()
            };
            let _ = notify::show_notice(p, &note);
        }
        None => {
            let _ = notify::cancel(p, DOWNLOADS_NOTE);
        }
    }
}

/// The downloads notification's buttons: Pause stops after the song in hand; Try again starts the waiting ones.
fn notification_hook(action: &str, _note: i32, p: &ShellPhone) {
    match action {
        "dl_pause" => {
            crate::more::DL_PAUSE.store(true, std::sync::atomic::Ordering::SeqCst);
            downloads_note(p, None, 0);
        }
        "dl_retry" => {
            downloads_note(p, None, 0);
            if crate::UI_ALIVE.load(std::sync::atomic::Ordering::SeqCst) {
                crate::work::back_sure(crate::more::start_downloads);
            } else {
                Android(p).run_job(music_logic::downloads::JOB, true);
            }
        }
        _ => {}
    }
}

/// Other ways to sync's place (0.20.4's `<no-backup>/plenty_sync`), made once, 0.20.4's status taken over.
fn sync_keep(p: &ShellPhone) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
    static KEEP: OnceLock<Arc<plenty_sync::phone::keep::Keep>> = OnceLock::new();
    if let Some(k) = KEEP.get() {
        return Some(k.clone());
    }
    let dir = p.no_backup()?.join("plenty_sync");
    let sealer = plenty_shell::secret::KeystoreSealer::sync(p).ok()?;
    let keep = plenty_sync::phone::keep::Keep::new(dir, Box::new(sealer));
    if !keep.has_status() {
        let xml = p
            .files()
            .and_then(|f| {
                f.parent()
                    .map(|d| d.join("shared_prefs/plenty_connect_othersync.xml"))
            })
            .and_then(|f| std::fs::read_to_string(f).ok());
        let prefs: serde_json::Map<String, serde_json::Value> = xml
            .and_then(|x| plenty_store::takeover::read_prefs(&x).ok())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.plain())).collect())
            .unwrap_or_default();
        keep.take_over(&prefs);
    }
    Some(KEEP.get_or_init(|| Arc::new(keep)).clone())
}

/// One sync with your other devices, here and now (the sources and pins read from the phone, written back).
fn other_sync_here(
    p: &ShellPhone,
    listen_ms: i64,
    manual: bool,
) -> plenty_sync::phone::runner::Ran {
    let (Some(keep), Ok(wifi)) = (sync_keep(p), plenty_shell::nearby::Wifi::new(p)) else {
        return plenty_sync::phone::runner::Ran::default();
    };
    let phone = Android(p);
    let Some(dir) = phone.app_dir() else {
        return plenty_sync::phone::runner::Ran::default();
    };
    let k = Mutex::new(Kept::load(&dir, &phone));
    let open = |_tree: &str| -> Option<Box<dyn plenty_sync::phone::folder::Folder + '_>> { None };
    let password = || plenty_shell::secret::backup_password(p);
    let name = plenty_shell::phone::device_name(p);
    let ran = music_logic::devices::run(
        &phone, &k, &keep, &wifi, &open, &password, &name, listen_ms, manual,
    );
    if ran.changed > 0 {
        let _ = plenty_shell::widget::refresh_all(p);
    }
    ran
}

/// Music's family door: other Plenty apps here ask whether it's joined, ask it to sync, for a join code, to join
/// and to leave, and for this app's phone-to-phone pairings (Sync with another device).
struct MusicDoor<'a>(&'a ShellPhone);

impl plenty_sync::family::Door for MusicDoor<'_> {
    fn status(&self) -> plenty_sync::family::Status {
        let c = client(self.0);
        let phone = Android(self.0);
        let k = phone.app_dir().map(|d| Kept::load(&d, &phone));
        plenty_sync::family::Status {
            joined: c.as_ref().is_some_and(|c| c.is_joined()),
            server: c.as_ref().and_then(|c| c.server_id()),
            house: c.as_ref().and_then(|c| c.server_name()),
            person: c.as_ref().and_then(|c| c.person_name()),
            device: c.as_ref().and_then(|c| c.device_name()),
            last_sync: k
                .as_ref()
                .and_then(|k| k.state.get("connect_last_sync").and_then(|v| v.as_int()))
                .unwrap_or(0),
            problem: k
                .as_ref()
                .map(|k| k.state_text("connect_problem"))
                .filter(|p| !p.is_empty()),
            can: Vec::new(),
            group: plenty_shell::phone::group(self.0),
        }
    }
    fn can_sync_now(&self) -> bool {
        true
    }
    fn sync(&self, _resync: bool) {
        Android(self.0).run_job(crate::connect::JOB, true);
    }
    fn code(&self, app: &str) -> Result<Option<String>, String> {
        let c = client(self.0).ok_or_else(|| "not joined".to_string())?;
        let codes = c.join_codes(&[app]).map_err(|e| e.message)?;
        Ok(codes.into_iter().find(|(a, _)| a == app).map(|(_, l)| l))
    }
    fn join(
        &self,
        link: &plenty_sync::link::JoinLink,
        device: &str,
        interval: Option<i32>,
    ) -> Result<(), String> {
        let c = client(self.0).ok_or_else(|| "no client".to_string())?;
        let name = if device.is_empty() {
            plenty_shell::phone::device_name(self.0)
        } else {
            device.to_string()
        };
        c.join(link, &name, None).map_err(|e| e.message)?;
        if let Some(m) = interval {
            self.interval(m);
        }
        Android(self.0).run_job(crate::connect::JOB, true);
        Ok(())
    }
    fn leave(&self) {
        if let Some(c) = client(self.0) {
            let _ = c.leave(false);
        }
        let phone = Android(self.0);
        if let Some(d) = phone.app_dir() {
            let mut k = Kept::load(&d, &phone);
            music_logic::connect::left(&mut k);
        }
    }
    fn pairings(&self) -> Vec<plenty_sync::family::Pairing> {
        sync_keep(self.0)
            .map(|k| plenty_sync::phone::runner::pairings(&k, crate::now_ms()))
            .unwrap_or_default()
    }
    fn unpair(&self, id: &str) -> bool {
        sync_keep(self.0)
            .and_then(|k| k.remove_pair(id, true, crate::now_ms()))
            .is_some()
    }
    fn interval(&self, minutes: i32) {
        let phone = Android(self.0);
        if let Some(d) = phone.app_dir() {
            let mut k = Kept::load(&d, &phone);
            k.state.insert(
                "connect_every".into(),
                music::prefs::Val::Long(i64::from(minutes)),
            );
            let _ = k.save_state();
        }
        let _ = plenty_shell::background::schedule(
            self.0,
            &format!("{}_every", crate::connect::JOB),
            plenty_shell::background::When::Every(i64::from(minutes).max(15)),
            true,
        );
    }
}

fn door_hook(p: &ShellPhone) -> Option<Box<dyn plenty_sync::family::Door + '_>> {
    Some(Box::new(MusicDoor(p)))
}

// The name android-activity's NativeActivity looks for (reviewed: it only starts the app).
#[allow(unsafe_code)]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let app2 = app.clone();
    let listened = slint::android::init_with_event_listener(app, |e| {
        use slint::android::android_activity::{MainEvent, PollEvent};
        match e {
            PollEvent::Main(MainEvent::Stop) => crate::lifecycle(false),
            PollEvent::Main(MainEvent::Start) | PollEvent::Main(MainEvent::Resume { .. }) => {
                crate::lifecycle(true)
            }
            _ => {}
        }
    });
    if listened.is_err() {
        return;
    }
    let Ok(phone) = ShellPhone::kept(&app2) else {
        return;
    };
    crate::sent_dir(phone.files());
    smb_on(phone);
    let _ = plenty_shell::notify::channel(
        phone,
        "music_downloads",
        &music_logic::w("mu_notif_downloads"),
        false,
    );
    start_sound(phone);
    if let Ok(w) = MusicWindow::new() {
        crate::run(&w, Rc::new(Android(phone)));
        hand_opened(phone);
        let _ = slint::ComponentHandle::run(&w);
    }
    // the screens are gone: the media service carries on with what's playing
    crate::UI_ALIVE.store(false, std::sync::atomic::Ordering::SeqCst);
    crate::UI_EPOCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

plenty_shell::app_hooks! {
    background: background_hook,
    door: door_hook,
    notification: notification_hook,
    widget: widget_hook,
    media: media_hook,
}

// ------------------------------------------------------------------ the sound, with or without the screens

/// The phone kept for the sound (no screen: the media service, the deck's threads).
static BG: OnceLock<ShellPhone> = OnceLock::new();

/// The shell's AAudio as Plenty Core's deck wants it: 16-bit, two channels.
struct Speaker {
    out: plenty_shell::audio::Output,
    pcm: Vec<i16>,
}

impl plenty_player::deck::Speaker for Speaker {
    fn rate(&self) -> u32 {
        self.out.rate()
    }
    fn start(&mut self) -> Result<(), String> {
        // audio focus and unplugging are the media service's (PlentyPlaying), asked for when it shows playing
        self.out.start()
    }
    fn pause(&mut self) -> Result<(), String> {
        let r = self.out.pause();
        let _ = self.out.flush();
        r
    }
    fn write(&mut self, stereo: &[f32]) -> Result<(), String> {
        self.pcm.clear();
        self.pcm.extend(
            stereo
                .iter()
                .map(|x| (x.clamp(-1.0, 1.0) * 32_767.0) as i16),
        );
        let mut at = 0usize;
        // waits for room (the speaker keeps the deck's time); gives up after a second without any
        let mut tries = 0;
        while at < self.pcm.len() && tries < 10 {
            let n = self.out.write(
                self.pcm.get(at..).unwrap_or(&[]),
                std::time::Duration::from_millis(100),
            )?;
            if n == 0 {
                tries += 1;
            }
            at += n;
        }
        Ok(())
    }
}

/// Starts the deck once, with a phone of its own (made from whichever phone comes first).
fn start_sound(p: &ShellPhone) {
    if BG.get().is_none() {
        if let Ok(bg) = p.without_screen() {
            let _ = BG.set(bg);
        }
    }
    let Some(bg) = BG.get() else {
        return;
    };
    crate::sound::start(
        Box::new(|| {
            let out = plenty_shell::audio::Output::open(plenty_player::deck::RATE, 2)?;
            Ok(Box::new(Speaker {
                out,
                pcm: Vec::new(),
            }) as Box<dyn plenty_player::deck::Speaker>)
        }),
        Arc::new(route),
        Box::new(move |uri| plenty_shell::files::open_read(bg, uri).ok()),
    );
}

/// What the deck heard: to the screens when they're open, else to the media service's own player.
fn route(h: crate::sound::Heard) {
    if crate::UI_ALIVE.load(std::sync::atomic::Ordering::SeqCst) {
        crate::work::back_sure(move |w, u| crate::heard(w, u, &h));
    } else {
        head_send(HeadJob::Heard(h));
    }
}

/// Work for the player while the screens are closed, one at a time in order.
enum HeadJob {
    Heard(crate::sound::Heard),
    Media(Event),
    Wake(Vec<String>, i64),
}

static HEAD_TX: OnceLock<Mutex<std::sync::mpsc::Sender<HeadJob>>> = OnceLock::new();

fn head_send(job: HeadJob) {
    let tx = HEAD_TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<HeadJob>();
        let _ = std::thread::Builder::new()
            .name("music-head".into())
            .spawn(move || {
                for job in rx {
                    head_run(job);
                }
            });
        Mutex::new(tx)
    });
    if let Ok(tx) = tx.lock() {
        let _ = tx.send(job);
    }
}

/// The queue and settings as kept on the phone, read again whenever the screens opened or closed since.
struct Head {
    epoch: u64,
    k: Kept,
    player: music_logic::player::Player,
}

static HEAD: Mutex<Option<Head>> = Mutex::new(None);

fn head_run(job: HeadJob) {
    let Some(bg) = BG.get() else {
        return;
    };
    let phone = Android(bg);
    let Some(dir) = phone.app_dir() else {
        return;
    };
    let epoch = crate::UI_EPOCH.load(std::sync::atomic::Ordering::SeqCst);
    let mut g = HEAD.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_ref().is_none_or(|h| h.epoch != epoch) {
        let k = Kept::load(&dir, &phone);
        let mut player = music_logic::player::Player::restore(&k);
        if let Some(d) = crate::sound::status() {
            if d.current.is_some() && d.current.as_deref() == player.queue.current() {
                player.playing = d.playing;
                player.position_ms = d.position_ms as i64;
            }
        }
        *g = Some(Head { epoch, k, player });
    }
    let Some(h) = g.as_mut() else {
        return;
    };
    let h_http = http();
    // where the deck is now, so a button doesn't jump back to where the queue was kept
    if let Some(d) = crate::sound::status() {
        if d.current.is_some() && d.current.as_deref() == h.player.queue.current() {
            h.player.position_ms = d.position_ms as i64;
        }
    }
    let changed = match job {
        HeadJob::Heard(heard) => !matches!(
            crate::sound::react(&mut h.k, &mut h.player, &phone, &h_http, &heard),
            crate::sound::After::Nothing
        ),
        HeadJob::Wake(keys, fade) => {
            h.player.play(
                keys,
                0,
                &music_logic::w("mu_wake_music"),
                true,
                crate::now_ms() as u64,
            );
            h.player.playing = true;
            crate::sound::fade_in_next(fade);
            true
        }
        HeadJob::Media(ev) => head_media(h, &phone, ev),
    };
    if changed {
        let _ = h.k.save_queue(&h.player.save());
        crate::sound::follow(&h.k, &h.player, &phone, &h_http, false);
        let now = h.player.now_playing(&h.k);
        let _ = plenty_shell::playing::update(bg, &now, None);
        crate::PLAYING.store(h.player.playing, std::sync::atomic::Ordering::Relaxed);
        let _ = plenty_shell::widget::refresh_all(bg);
    }
}

/// The media session's buttons with the screens closed (the same rules as the screens' `work::media_event`).
fn head_media(h: &mut Head, phone: &Android<'_>, ev: Event) -> bool {
    let p = &mut h.player;
    match ev {
        Event::Play => p.playing = !p.queue.keys.is_empty(),
        Event::Pause | Event::Stop | Event::Noisy => p.playing = false,
        Event::Focus(f) if f == "loss" => p.playing = false,
        Event::Focus(f) if f == "pause" => {
            crate::sound::paused_by_focus(p.playing);
            p.playing = false;
        }
        Event::Focus(f) if f == "gain" => {
            if !crate::sound::back_from_focus() {
                return false;
            }
            p.playing = !p.queue.keys.is_empty();
        }
        Event::Next => {
            if p.queue.next(false) {
                p.position_ms = 0;
            }
        }
        Event::Previous => {
            let at = crate::sound::status()
                .map(|d| d.position_ms as i64)
                .unwrap_or(p.position_ms);
            if at <= 3_000 {
                p.queue.previous();
            }
            p.position_ms = 0;
        }
        Event::Seek(ms) => p.position_ms = ms.max(0),
        Event::SkipTo(at) => {
            p.queue.jump(at.max(0) as usize);
            p.position_ms = 0;
        }
        Event::PlayId(id) => {
            let now = crate::now_ms();
            let keys = music_logic::player::auto_tracks(&h.k, &id, now, now as u64);
            if keys.is_empty() {
                return false;
            }
            let from = music_logic::player::auto_from(&id);
            let start = music_logic::player::auto_start(&id, &keys);
            p.play(keys, start, &from, false, now as u64);
            p.playing = true;
        }
        Event::Search(said) => {
            let (keys, from) = music_logic::player::voice(&h.k, &said, crate::now_ms() as u64);
            if keys.is_empty() {
                return false;
            }
            p.play(keys, 0, &from, false, crate::now_ms() as u64);
            p.playing = true;
        }
        Event::Shuffle(on) => p.queue.set_shuffle(on != 0, crate::now_ms() as u64),
        Event::Repeat(n) => {
            p.queue.repeat = match n {
                1 => music::queue::Repeat::One,
                2 => music::queue::Repeat::All,
                _ => music::queue::Repeat::Off,
            }
        }
        _ => return false,
    }
    let _ = phone;
    true
}
