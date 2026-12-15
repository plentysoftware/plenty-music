//! Play on over the network (0.20.4's `Remote`): finding Music Assistant's speakers and DLNA speakers and TVs on the
//! Wi-Fi, and sending them songs. The song goes from the person's server to the speaker; the phone is the remote.

use std::sync::Arc;
use std::time::{Duration, Instant};

use music::model::Track;
use music::playon::{self, Speaker};
use plenty_sync::http::Http;
use serde_json::{json, Map, Value};

use crate::keep::Kept;
use crate::net;
use crate::phone::Phone;
use crate::sources::{self, Stream};

/// How long DLNA speakers are looked for.
pub const LOOK_MS: u64 = 3_500;

fn ma(
    http: &Arc<dyn Http>,
    check: &dyn Fn(&str) -> bool,
    url: &str,
    token: &str,
    command: &str,
    args: Map<String, Value>,
    id: &str,
) -> Result<Value, String> {
    let body = playon::ma_body(command, id, args).to_string();
    let (status, bytes) = net::send(
        http,
        "POST",
        &format!("{}/api", url.trim_end_matches('/')),
        &[("Authorization".into(), format!("Bearer {token}"))],
        Some((body.as_bytes(), "application/json")),
        check,
    )
    .map_err(|e| e.words())?;
    if !(200..300).contains(&status) {
        return Err(net::NetProblem::Status(status).words());
    }
    if bytes.is_empty() {
        return Ok(Value::Null);
    }
    let v: Value = serde_json::from_slice(&bytes).map_err(|_| net::NetProblem::Bad.words())?;
    Ok(playon::ma_result(&v).clone())
}

/// Music Assistant's address and token, when set up.
pub fn ma_setup(k: &Kept, phone: &dyn Phone) -> Option<(String, String)> {
    let url = k.prefs.text("ma_url");
    let token = k.secret(phone, "ma_token");
    (!url.is_empty() && !token.is_empty()).then_some((url, token))
}

/// Music Assistant's speakers.
pub fn ma_speakers(
    http: &Arc<dyn Http>,
    check: &dyn Fn(&str) -> bool,
    url: &str,
    token: &str,
) -> Result<Vec<Speaker>, String> {
    let v = ma(
        http,
        check,
        url,
        token,
        "players/all",
        Map::new(),
        "plenty-music",
    )?;
    Ok(playon::ma_speakers(&json!({"result": v}), url, token))
}

/// DLNA speakers on the Wi-Fi (looked for for a few seconds). Only answers from this network are kept.
pub fn dlna_speakers(http: &Arc<dyn Http>, check: &dyn Fn(&str) -> bool) -> Vec<Speaker> {
    let mut found: Vec<Speaker> = Vec::new();
    let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") else {
        return found;
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(1_200)));
    let msg = playon::ssdp_search();
    for _ in 0..2 {
        let _ = sock.send_to(msg.as_bytes(), playon::SSDP_ADDRESS);
    }
    let until = Instant::now() + Duration::from_millis(LOOK_MS);
    let mut buf = [0u8; 4096];
    let mut seen: Vec<String> = Vec::new();
    while Instant::now() < until {
        let Ok((n, from)) = sock.recv_from(&mut buf) else {
            continue;
        };
        let private = match from.ip() {
            std::net::IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
            std::net::IpAddr::V6(_) => false,
        };
        let text = String::from_utf8_lossy(buf.get(..n).unwrap_or(&[])).to_string();
        let Some(loc) = playon::location(&text) else {
            continue;
        };
        if !private || seen.contains(&loc) || !loc.contains(&from.ip().to_string()) {
            continue;
        }
        seen.push(loc.clone());
        if let Ok((200, xml)) = net::send(http, "GET", &loc, &[], None, check) {
            if let Some(s) = playon::describe(&String::from_utf8_lossy(&xml), &loc) {
                if !found.iter().any(|f| f.id == s.id) {
                    found.push(s);
                }
            }
        }
    }
    found
}

fn soap(
    http: &Arc<dyn Http>,
    check: &dyn Fn(&str) -> bool,
    control: &str,
    action: &str,
    args: &str,
    service: &str,
) -> Result<String, String> {
    let (body, header) = playon::soap(action, args, service);
    let (status, bytes) = net::send(
        http,
        "POST",
        control,
        &[("SOAPACTION".into(), header)],
        Some((body.as_bytes(), "text/xml; charset=\"utf-8\"")),
        check,
    )
    .map_err(|e| e.words())?;
    if !(200..300).contains(&status) {
        return Err(net::NetProblem::Status(status).words());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The address a speaker fetches a song from (None when it can't reach it).
pub fn song_url(k: &Kept, phone: &dyn Phone, t: &Track) -> Option<String> {
    if !playon::can_send(k.account(&t.source_id)) {
        return None;
    }
    let mut k2 = k.clone();
    k2.downloads.clear();
    match sources::stream(&k2, phone, t, None)? {
        Stream::Url { url, .. } => Some(url),
        _ => None,
    }
}

/// Sends songs to a speaker, from the first: Music Assistant takes the whole list (up to 200), a DLNA speaker one
/// song at a time.
pub fn play(
    http: &Arc<dyn Http>,
    check: &dyn Fn(&str) -> bool,
    s: &Speaker,
    songs: &[(Track, String)],
    start_ms: i64,
) -> Result<(), String> {
    let Some((first, url)) = songs.first() else {
        return Err(crate::w("mu_cant_reach_song"));
    };
    if s.kind == "ma" {
        let mut args = Map::new();
        args.insert("queue_id".into(), json!(s.id));
        args.insert(
            "media".into(),
            json!(songs
                .iter()
                .take(200)
                .map(|(_, u)| u.clone())
                .collect::<Vec<_>>()),
        );
        args.insert("option".into(), json!("replace"));
        ma(
            http,
            check,
            &s.url,
            &s.control,
            "player_queues/play_media",
            args,
            "plenty-music",
        )?;
        if start_ms > 5_000 {
            let mut a = Map::new();
            a.insert("queue_id".into(), json!(s.id));
            a.insert("position".into(), json!(start_ms / 1000));
            let _ = ma(
                http,
                check,
                &s.url,
                &s.control,
                "player_queues/seek",
                a,
                "plenty-music",
            );
        }
        return Ok(());
    }
    soap(
        http,
        check,
        &s.control,
        "SetAVTransportURI",
        &playon::set_uri_args(first, url),
        "AVTransport",
    )?;
    soap(
        http,
        check,
        &s.control,
        "Play",
        "<Speed>1</Speed>",
        "AVTransport",
    )
    .map(|_| ())
}

/// Play, pause, stop or next on a speaker.
pub fn command(
    http: &Arc<dyn Http>,
    check: &dyn Fn(&str) -> bool,
    s: &Speaker,
    cmd: &str,
) -> Result<(), String> {
    if s.kind == "ma" {
        let mut args = Map::new();
        args.insert("player_id".into(), json!(s.id));
        return ma(
            http,
            check,
            &s.url,
            &s.control,
            &format!("players/cmd/{cmd}"),
            args,
            "plenty-music",
        )
        .map(|_| ());
    }
    let (action, args) = match cmd {
        "play" => ("Play", "<Speed>1</Speed>"),
        "pause" => ("Pause", ""),
        _ => ("Stop", ""),
    };
    soap(http, check, &s.control, action, args, "AVTransport").map(|_| ())
}

/// A speaker's volume (0 to 100).
pub fn volume(
    http: &Arc<dyn Http>,
    check: &dyn Fn(&str) -> bool,
    s: &Speaker,
    v: i64,
) -> Result<(), String> {
    if s.kind == "ma" {
        let mut args = Map::new();
        args.insert("player_id".into(), json!(s.id));
        args.insert("volume_level".into(), json!(v.clamp(0, 100)));
        return ma(
            http,
            check,
            &s.url,
            &s.control,
            "players/cmd/volume_set",
            args,
            "plenty-music",
        )
        .map(|_| ());
    }
    soap(
        http,
        check,
        &playon::rendering_control(&s.control),
        "SetVolume",
        &playon::volume_args(v),
        "RenderingControl",
    )
    .map(|_| ())
}

/// A DLNA speaker's state ("PLAYING", "STOPPED").
pub fn dlna_state(
    http: &Arc<dyn Http>,
    check: &dyn Fn(&str) -> bool,
    s: &Speaker,
) -> Option<String> {
    soap(
        http,
        check,
        &s.control,
        "GetTransportInfo",
        "",
        "AVTransport",
    )
    .ok()
    .and_then(|x| playon::transport_state(&x))
}
