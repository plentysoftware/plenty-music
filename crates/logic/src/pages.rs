//! Music's own Settings pages (handover §7) and what Plenty Core's shared pages need from Music: the main page's three
//! labels (Your music · Playing · Finding music), Music sources, Home and Library, Streaming and downloads, Sound (each
//! output's own equaliser), Speakers and Music Assistant, In the car, Listen and Requests; the permissions' reasons, the
//! widgets, the credits.

use music::listen::SERVICES;
use music::prefs::{self, Val, PRESETS};
use plenty_ui::settings::{make, App, Need, NeedGroup, Page, Row, Section, Value};

use crate::keep::Kept;
use crate::phone::Phone;
use crate::{count, fill, w};

/// Music sources.
pub const SOURCES: &str = "mu_sources";
/// Home and Library.
pub const HOME: &str = "mu_home";
/// Streaming and downloads.
pub const STREAMING: &str = "mu_streaming";
/// Sound.
pub const SOUND: &str = "mu_sound";
/// Speakers and Music Assistant.
pub const SPEAKERS: &str = "mu_speakers";
/// In the car.
pub const CAR: &str = "mu_car";
/// Listen.
pub const LISTEN: &str = "mu_listen";
/// Requests.
pub const REQUESTS: &str = "mu_requests";

/// Row ids for each source (a tap opens its menu).
pub const SOURCE_IDS: [&str; 16] = [
    "source_0",
    "source_1",
    "source_2",
    "source_3",
    "source_4",
    "source_5",
    "source_6",
    "source_7",
    "source_8",
    "source_9",
    "source_10",
    "source_11",
    "source_12",
    "source_13",
    "source_14",
    "source_15",
];
/// Keys for each Listen service's switch.
pub const LINK_KEYS: [&str; 9] = [
    "link_appleMusic",
    "link_spotify",
    "link_youtubeMusic",
    "link_qobuz",
    "link_tidal",
    "link_deezer",
    "link_amazonMusic",
    "link_soundcloud",
    "link_bandcamp",
];
/// Keys for Home's sections' switches.
pub const SECTION_KEYS: [&str; 6] = [
    "section_pinned",
    "section_jump",
    "section_mixes",
    "section_added",
    "section_played",
    "section_carry",
];

/// The app's Settings description.
pub fn app() -> App {
    App {
        name: w("app_home_name"),
        description: w("mu_settings_line"),
        connect: true,
        other_sync: true,
        backups: true,
        bin: true,
        own: vec![
            make::section(
                Some(&w("mu_label_your_music")),
                vec![
                    make::opens(&w("mu_music_sources"), "mu-server", SOURCES),
                    make::opens(&w("mu_home_library"), "mu-home-layout", HOME),
                    make::opens(&w("mu_streaming"), "download", STREAMING),
                ],
            ),
            make::section(
                Some(&w("mu_label_playing")),
                vec![
                    make::opens(&w("mu_sound"), "mu-eq", SOUND),
                    make::opens(&w("mu_speakers"), "speaker", SPEAKERS),
                    make::opens(&w("mu_in_car"), "mu-car", CAR),
                ],
            ),
            make::section(
                Some(&w("mu_label_finding")),
                vec![
                    make::opens(&w("mu_listen"), "mu-listen", LISTEN),
                    make::opens(&w("mu_requests"), "mu-request", REQUESTS),
                ],
            ),
        ],
        notifications: true,
        permissions: true,
        advanced: false,
        help_page: Some(
            "https://github.com/plentysoftware/plenty-music/blob/main/docs/help.md".into(),
        ),
        version: crate::VERSION.into(),
        home_assistant: false,
        widgets: vec![
            make::action(&w("mu_add_np_widget"), None, "add_np_widget", None, false),
            make::action(
                &w("mu_add_listen_widget"),
                None,
                "add_listen_widget",
                None,
                false,
            ),
            make::action(&w("mu_add_listen_tile"), None, "add_tile", None, false),
        ],
        bottom_bar: true,
        export: Default::default(),
    }
}

/// Privacy and security's "Going online": every service the app can reach, and what for.
pub fn online() -> Vec<Row> {
    vec![
        make::note(&w("mu_online_servers")),
        make::note(&w("mu_online_extras")),
        make::note(&w("mu_online_listen")),
        make::note(&w("mu_online_connect")),
    ]
}

/// About's credits: the crates and services.
pub fn credits() -> Vec<String> {
    vec![
        "symphonia (MPL-2.0): reading songs, through Plenty Core".into(),
        "serde_json, quick-xml, md-5, sha1, hmac, crc32fast, base64, unicode-normalization, jiff (MIT or Apache-2.0)".into(),
        "Slint (GPL-3.0) for the screens, through Plenty Core".into(),
        "Services: MusicBrainz, Cover Art Archive, LRCLIB, Odesli, Shazam".into(),
        "Ideas from Finamp, Audile and SongRec".into(),
    ]
}

fn quality_options() -> Vec<(Value, String)> {
    ["original", "320", "192", "128", "96"]
        .iter()
        .map(|q| {
            (
                Value::Text(q.to_string()),
                if *q == "original" {
                    w("mu_original")
                } else {
                    fill("mu_kbps", &[q])
                },
            )
        })
        .collect()
}

fn text_choice(
    k: &Kept,
    title: &str,
    info: Option<&str>,
    key: &'static str,
    options: Vec<(Value, String)>,
) -> Row {
    make::choice(title, info, key, options, Value::Text(k.prefs.text(key)))
}

fn source_value(k: &Kept, id: &str, enabled: bool) -> String {
    if !enabled {
        return w("mu_off");
    }
    if let Some(p) = k
        .state
        .get(&format!("problem_{id}"))
        .and_then(|v| v.as_text().map(str::to_string))
    {
        return format!("Problem: {p}");
    }
    let n = k
        .libraries
        .iter()
        .find(|s| s.source_id == id)
        .map(|s| s.tracks.len())
        .unwrap_or(0);
    let skipped: i64 = music::formats::skipped_from(&k.state_text(&format!("skipped_{id}")))
        .values()
        .sum();
    let songs = count("mu_songs_n", n as i64);
    if skipped > 0 {
        format!("{songs} · {skipped} skipped")
    } else {
        songs
    }
}

/// One of Music's pages. `joined`: Plenty Connect; `output`: what's playing out now.
pub fn page(k: &Kept, phone: &dyn Phone, id: &str, joined: bool) -> Option<Page> {
    let output = phone.output();
    Some(match id {
        SOURCES => {
            let mut rows: Vec<Row> = k
                .accounts
                .iter()
                .zip(SOURCE_IDS.iter())
                .map(|(a, rid)| {
                    let info = format!(
                        "{} · {}",
                        music::model::Account::kind_name(&a.kind),
                        if a.address().is_empty() {
                            w("mu_this_phone")
                        } else {
                            a.address().to_string()
                        }
                    );
                    make::action(
                        &a.name,
                        Some(&info),
                        rid,
                        Some(&source_value(k, &a.id, a.enabled)),
                        false,
                    )
                })
                .collect();
            // the household's Jellyfin or Emby, set up once on Plenty Connect (0.20.4's LinkedAccounts)
            if joined {
                rows.push(make::action(
                    &w("mu_add_from_connect"),
                    Some(&w("mu_add_from_connect_line")),
                    "add_from_connect",
                    None,
                    false,
                ));
            }
            rows.push(make::action(
                &w("mu_add_a_source"),
                None,
                "add_source",
                None,
                false,
            ));
            make::page(
                id,
                &w("mu_music_sources"),
                &w("mu_sources_line"),
                vec![
                    make::section(None, rows),
                    make::section(
                        Some(&w("mu_sec_library")),
                        vec![
                            make::toggle(&w("mu_merge"), None, "merge", k.prefs.on("merge"), None),
                            make::action(&w("mu_refresh_all"), None, "refresh_all", None, false),
                        ],
                    ),
                    make::section(
                        Some(&w("mu_file_types")),
                        vec![make::note(music::formats::SUMMARY)],
                    ),
                ],
            )
        }
        HOME => {
            let tabs: Vec<(Value, String)> = prefs::TABS
                .iter()
                .map(|(v, n)| (Value::Text(v.to_string()), n.to_string()))
                .collect();
            let sections = prefs::home_sections(&k.prefs.text("home_sections"));
            let section_rows: Vec<Row> = sections
                .iter()
                .filter_map(|(sid, on)| {
                    let (_, name, about) = prefs::SECTIONS.iter().find(|(s, _, _)| s == sid)?;
                    let key = SECTION_KEYS.iter().find(|k| k.ends_with(sid.as_str()))?;
                    Some(make::toggle(name, None, key, *on, Some(about)))
                })
                .collect();
            let needs = w("mu_needs_connect");
            let pins: Vec<Row> = if k.pins.is_empty() {
                vec![make::note(&w("mu_nothing_pinned"))]
            } else {
                k.pins.iter().map(|p| make::note(&p.name)).collect()
            };
            make::page(
                id,
                &w("mu_home_library"),
                &w("mu_home_line"),
                vec![
                    make::section(
                        None,
                        vec![text_choice(k, &w("mu_opens_on"), None, "start_tab", tabs)],
                    ),
                    make::section(Some(&w("mu_home_shows")), section_rows),
                    make::section(Some(&w("mu_pinned")), pins),
                    make::section(
                        Some(&w("mu_sec_library")),
                        vec![make::toggle(
                            &w("mu_library_top"),
                            None,
                            "library_top",
                            k.prefs.on("library_top"),
                            None,
                        )],
                    ),
                    make::section(
                        Some(&w("mu_sec_carry")),
                        vec![make::toggle(
                            &w("mu_carry_between"),
                            Some(&w("mu_carry_info")),
                            "carry_on",
                            k.prefs.on("carry_on"),
                            if joined { None } else { Some(needs.as_str()) },
                        )],
                    ),
                    make::section(
                        None,
                        vec![make::action(
                            &w("mu_home_reset"),
                            None,
                            "home_reset",
                            None,
                            true,
                        )],
                    ),
                ],
            )
        }
        STREAMING => {
            let limits: Vec<(Value, String)> = [
                ("25", "25 songs"),
                ("50", "50 songs"),
                ("100", "100 songs"),
                ("250", "250 songs"),
                ("1g", "1 GB"),
                ("2g", "2 GB"),
                ("5g", "5 GB"),
                ("10g", "10 GB"),
            ]
            .iter()
            .map(|(v, n)| (Value::Text(v.to_string()), n.to_string()))
            .collect();
            let mut smart = vec![make::toggle(
                &w("mu_smart"),
                Some(&w("mu_smart_info")),
                "smart_on",
                k.prefs.on("smart_on"),
                None,
            )];
            if k.prefs.on("smart_on") {
                smart.push(text_choice(k, &w("mu_limit"), None, "smart_limit", limits));
                smart.push(make::toggle(
                    &w("mu_liked_songs"),
                    None,
                    "smart_liked",
                    k.prefs.on("smart_liked"),
                    Some(&w("mu_smart_liked_line")),
                ));
                smart.push(make::toggle(
                    &w("mu_smart_most"),
                    None,
                    "smart_most",
                    k.prefs.on("smart_most"),
                    Some(&w("mu_smart_most_line")),
                ));
                smart.push(make::toggle(
                    &w("mu_smart_new"),
                    None,
                    "smart_new",
                    k.prefs.on("smart_new"),
                    Some(&w("mu_smart_new_line")),
                ));
                let chosen = k.prefs.set("smart_playlists").len();
                smart.push(make::action(
                    &w("mu_chosen_playlists"),
                    None,
                    "smart_playlists",
                    Some(&if chosen == 0 {
                        w("mu_none")
                    } else {
                        fill("mu_n_chosen", &[&chosen.to_string()])
                    }),
                    false,
                ));
                smart.push(make::toggle(
                    &w("mu_only_wifi"),
                    None,
                    "smart_wifi",
                    k.prefs.on("smart_wifi"),
                    None,
                ));
                smart.push(make::toggle(
                    &w("mu_only_charging"),
                    None,
                    "smart_charging",
                    k.prefs.on("smart_charging"),
                    None,
                ));
            }
            let used: i64 = k.downloads.iter().map(|d| d.size).sum();
            make::page(
                id,
                &w("mu_streaming"),
                &w("mu_streaming_line"),
                vec![
                    make::section(
                        None,
                        vec![make::toggle(
                            &w("mu_offline_mode"),
                            Some(&w("mu_offline_info")),
                            "downloaded_only",
                            k.offline(),
                            None,
                        )],
                    ),
                    make::section(
                        Some(&w("mu_sec_streaming")),
                        vec![
                            text_choice(
                                k,
                                &w("mu_on_wifi"),
                                None,
                                "wifi_quality",
                                quality_options(),
                            ),
                            text_choice(
                                k,
                                &w("mu_on_mobile"),
                                None,
                                "mobile_quality",
                                quality_options(),
                            ),
                            text_choice(
                                k,
                                &w("mu_download_quality"),
                                None,
                                "download_quality",
                                quality_options(),
                            ),
                            make::toggle(
                                &w("mu_downloads_wifi"),
                                None,
                                "downloads_wifi",
                                k.prefs.on("downloads_wifi"),
                                None,
                            ),
                        ],
                    ),
                    make::section(Some(&w("mu_smart")), smart),
                    make::section(
                        Some(&w("mu_sec_on_phone")),
                        vec![
                            make::action(
                                &w("mu_space_used"),
                                None,
                                "space_used",
                                Some(&format!(
                                    "{} · {}",
                                    music::downloads::size_words(used),
                                    count("mu_songs_n", k.downloads.len() as i64)
                                )),
                                false,
                            ),
                            make::action(
                                &w("mu_remove_all_downloads"),
                                None,
                                "remove_downloads",
                                None,
                                true,
                            ),
                        ],
                    ),
                ],
            )
        }
        SOUND => {
            let presets: Vec<(Value, String)> = PRESETS
                .iter()
                .map(|(n, _)| (Value::Text(n.to_string()), n.to_string()))
                .collect();
            let crossfade: Vec<(Value, String)> = [0, 2, 4, 6, 8, 10, 12]
                .iter()
                .map(|s| {
                    (
                        Value::Int(*s),
                        if *s == 0 {
                            w("mu_off")
                        } else {
                            fill("mu_seconds", &[&s.to_string()])
                        },
                    )
                })
                .collect();
            let levelling = vec![
                (Value::Text("album".into()), w("mu_by_album")),
                (Value::Text("track".into()), w("mu_by_song")),
                (Value::Text("off".into()), w("mu_off")),
            ];
            let mut eq = vec![make::toggle(
                &w("mu_equaliser"),
                Some(&w("mu_eq_info")),
                "eq_on",
                k.prefs.on("eq_on"),
                None,
            )];
            eq.push(make::choice(
                &output,
                None,
                "eq_preset",
                presets,
                Value::Text(k.prefs.eq_preset(&output)),
            ));
            // the ten sliders for this output (0.20.4's "Custom (This phone)"): moving one makes Custom its sound
            eq.push(make::action(
                &fill("mu_custom_for", &[&output]),
                Some(&w("mu_custom_line")),
                "eq_custom",
                None,
                false,
            ));
            make::page(
                id,
                &w("mu_sound"),
                &fill("mu_sound_line", &[&output]),
                vec![
                    make::section(Some(&w("mu_equaliser")), eq),
                    make::section(
                        Some(&w("mu_sec_playback")),
                        vec![
                            make::note(&w("mu_gapless_note")),
                            make::choice(
                                &w("mu_crossfade"),
                                Some(&w("mu_crossfade_info")),
                                "crossfade",
                                crossfade,
                                Value::Int(k.prefs.int("crossfade")),
                            ),
                            text_choice(
                                k,
                                &w("mu_levelling"),
                                Some(&w("mu_levelling_info")),
                                "levelling",
                                levelling,
                            ),
                            make::toggle(
                                &w("mu_resume_headphones"),
                                Some(&w("mu_resume_info")),
                                "resume_headphones",
                                k.prefs.on("resume_headphones"),
                                None,
                            ),
                            make::toggle(
                                &w("mu_lyrics_screen_on"),
                                None,
                                "lyrics_screen_on",
                                k.prefs.on("lyrics_screen_on"),
                                None,
                            ),
                        ],
                    ),
                ],
            )
        }
        SPEAKERS => make::page(
            id,
            &w("mu_speakers"),
            &w("mu_speakers_line"),
            vec![
                make::section(
                    None,
                    vec![make::action(
                        &w("mu_play_on_speaker"),
                        None,
                        "play_on",
                        None,
                        false,
                    )],
                ),
                make::section(
                    Some(&w("mu_sec_ma_connect")),
                    vec![make::toggle(
                        &w("mu_ma_connect"),
                        None,
                        "ma_connect",
                        k.prefs.on("ma_connect"),
                        None,
                    )],
                ),
                make::section(
                    Some(&w("mu_sec_ma_phone")),
                    vec![
                        make::action(
                            &w("mu_ma_address"),
                            None,
                            "ma_url",
                            Some(&k.prefs.text("ma_url")),
                            false,
                        ),
                        make::action(
                            &w("mu_ma_token"),
                            None,
                            "ma_token",
                            Some(&if k.secrets.contains_key("ma_token") {
                                w("mu_set")
                            } else {
                                w("mu_not_set")
                            }),
                            false,
                        ),
                        make::action(&w("mu_ma_forget"), None, "ma_forget", None, true),
                    ],
                ),
            ],
        ),
        CAR => make::page(
            id,
            &w("mu_in_car"),
            &w("mu_car_line"),
            vec![
                make::section(Some("Android Auto"), vec![make::note(&w("mu_auto_note"))]),
                make::section(
                    Some(&w("mu_car_mode")),
                    vec![
                        make::toggle(
                            &w("mu_car_auto"),
                            None,
                            "car_auto",
                            k.prefs.on("car_auto"),
                            None,
                        ),
                        make::action(&w("mu_car_now"), None, "car_now", None, false),
                    ],
                ),
                make::section(
                    Some(&w("mu_these_are_cars")),
                    vec![make::note(&w("mu_cars_note"))],
                ),
            ],
        ),
        LISTEN => {
            let on = k.prefs.set("link_services");
            let links: Vec<Row> = SERVICES
                .iter()
                .zip(LINK_KEYS.iter())
                .map(|((sid, name, _), key)| make::toggle(name, None, key, on.contains(*sid), None))
                .collect();
            let finders = vec![
                (Value::Text("shazam".into()), "Shazam".into()),
                (Value::Text("audd".into()), "AudD".into()),
                (Value::Text("acrcloud".into()), "ACRCloud".into()),
            ];
            let set_or = |key: &str| {
                if k.secrets.contains_key(key) {
                    w("mu_set")
                } else {
                    w("mu_not_set")
                }
            };
            let mut rec = vec![text_choice(
                k,
                &w("mu_song_finder"),
                Some(&w("mu_song_finder_info")),
                "recognizer",
                finders,
            )];
            match k.prefs.text("recognizer").as_str() {
                "audd" => rec.push(make::action(
                    &w("mu_audd_token"),
                    None,
                    "audd_token",
                    Some(&set_or("audd_token")),
                    false,
                )),
                "acrcloud" => {
                    rec.push(make::action(
                        &w("mu_acr_host"),
                        None,
                        "acr_host",
                        Some(&k.prefs.text("acr_host")),
                        false,
                    ));
                    rec.push(make::action(
                        &w("mu_acr_key"),
                        None,
                        "acr_key",
                        Some(&set_or("acr_key")),
                        false,
                    ));
                    rec.push(make::action(
                        &w("mu_acr_secret"),
                        None,
                        "acr_secret",
                        Some(&set_or("acr_secret")),
                        false,
                    ));
                }
                _ => {}
            }
            rec.push(make::action(
                &w("mu_odesli_key"),
                Some(&w("mu_odesli_info")),
                "odesli_key",
                Some(&set_or("odesli_key")),
                false,
            ));
            make::page(
                id,
                &w("mu_listen"),
                &w("mu_listen_line"),
                vec![
                    make::section(Some(&w("mu_show_links")), links),
                    make::section(Some(&w("mu_recognition")), rec),
                    make::section(
                        Some(&w("mu_finds")),
                        vec![
                            make::toggle(
                                &w("mu_keep_finds"),
                                None,
                                "listen_history",
                                k.prefs.on("listen_history"),
                                None,
                            ),
                            make::toggle(
                                &w("mu_save_offline"),
                                Some(&w("mu_save_offline_info")),
                                "listen_offline",
                                k.prefs.on("listen_offline"),
                                None,
                            ),
                            make::action(&w("mu_clear_finds"), None, "clear_finds", None, true),
                        ],
                    ),
                ],
            )
        }
        REQUESTS => requests_page(k, joined, None),
        plenty_ui::settings::ids::NOTIFICATIONS => plenty_ui::settings::notifications(
            vec![make::section(
                None,
                vec![
                    make::toggle(
                        &w("mu_notif_downloads"),
                        None,
                        "notif_downloads",
                        k.prefs.on("notif_downloads"),
                        None,
                    ),
                    make::note(&format!(
                        "{}: {}",
                        w("mu_notif_requests"),
                        w("mu_server_update")
                    )),
                ],
            )],
            true,
        ),
        plenty_ui::settings::ids::PERMISSIONS => plenty_ui::settings::permissions_grouped(
            &[NeedGroup {
                label: w("app_home_name"),
                needs: vec![
                    Need {
                        id: "microphone",
                        title: w("plenty_perm_microphone"),
                        why: w("mu_perm_mic"),
                        allowed: phone.permission_allowed("microphone"),
                    },
                    Need {
                        id: "audio",
                        title: w("plenty_perm_audio"),
                        why: w("mu_perm_audio"),
                        allowed: phone.permission_allowed("audio"),
                    },
                    Need {
                        id: "nearby",
                        title: w("plenty_perm_nearby"),
                        why: w("mu_perm_nearby"),
                        allowed: phone.permission_allowed("nearby"),
                    },
                    Need {
                        id: "notifications",
                        title: plenty_ui::words::word("plenty_perm_notifications").to_string(),
                        why: w("mu_perm_notifications"),
                        allowed: phone.permission_allowed("notifications"),
                    },
                ],
            }],
            None,
        ),
        _ => return None,
    })
}

/// A setting changed on one of Music's pages: whether it was Music's.
pub fn set(k: &mut Kept, phone: &dyn Phone, key: &str, v: &Value) -> Result<bool, String> {
    let val = match v {
        Value::Bool(b) => Val::Bool(*b),
        Value::Int(i) => Val::Int(*i),
        Value::Text(t) => Val::Text(t.clone()),
    };
    if key == "downloaded_only" {
        k.phone_only.insert(key.into(), val);
    } else if key == "eq_preset" {
        let out = phone.output();
        k.prefs.put(&format!("eq_preset_{out}"), val);
        let mut met = k
            .phone_only
            .get("outputs")
            .and_then(|o| o.as_set().cloned())
            .unwrap_or_default();
        met.insert(out);
        k.phone_only.insert("outputs".into(), Val::Set(met));
    } else if let Some(sid) = key.strip_prefix("link_") {
        let mut on = k.prefs.set("link_services");
        if matches!(v, Value::Bool(true)) {
            on.insert(sid.to_string());
        } else {
            on.remove(sid);
        }
        k.prefs.put("link_services", Val::Set(on));
    } else if let Some(sid) = key.strip_prefix("section_") {
        let mut s = prefs::home_sections(&k.prefs.text("home_sections"));
        for (id, on) in s.iter_mut() {
            if id == sid {
                *on = matches!(v, Value::Bool(true));
            }
        }
        k.prefs
            .put("home_sections", Val::Text(prefs::home_sections_text(&s)));
    } else if prefs::default_of(key).is_some() {
        match prefs::check_incoming(key, &val).or_else(|| {
            prefs::PROTECTED
                .iter()
                .any(|(p, _)| *p == key)
                .then(|| val.clone())
        }) {
            Some(ok) => k.prefs.put(key, ok),
            None => return Ok(false),
        }
    } else {
        return Ok(false);
    }
    k.save_state().map_err(|e| e.0)?;
    Ok(true)
}

/// The custom equaliser's sliders for what's playing now (0.20.4's `eqSliders`): the output's name and its ten custom
/// levels (all 0 until moved), whichever preset is chosen.
pub fn eq_custom(k: &Kept, phone: &dyn Phone) -> (String, [f32; 10]) {
    let out = phone.output();
    let levels = prefs::custom_levels(&k.prefs.text(&format!("eq_custom_{out}")));
    (out, levels)
}

/// One slider moved: its band set (a whole number of dB, −12 to 12), and Custom becomes this output's sound, as
/// 0.20.4 did. The settings are saved; the levels now.
pub fn eq_custom_band(
    k: &mut Kept,
    phone: &dyn Phone,
    band: usize,
    db: f32,
) -> Result<[f32; 10], String> {
    let (out, mut levels) = eq_custom(k, phone);
    match levels.get_mut(band) {
        Some(level) if db.is_finite() => *level = db.round().clamp(-12.0, 12.0),
        _ => return Ok(levels),
    }
    k.prefs.put(
        &format!("eq_custom_{out}"),
        Val::Text(prefs::custom_text(&levels)),
    );
    k.prefs
        .put(&format!("eq_preset_{out}"), Val::Text("Custom".into()));
    let mut met = k
        .phone_only
        .get("outputs")
        .and_then(|o| o.as_set().cloned())
        .unwrap_or_default();
    met.insert(out);
    k.phone_only.insert("outputs".into(), Val::Set(met));
    k.save_state().map_err(|e| e.0)?;
    Ok(levels)
}

/// Music's own Help questions, from `docs/help.md` (each `## ` heading and what's under it, the Markdown's marks taken
/// out), shown before the family's on Help.
pub fn help_questions() -> Vec<(String, String)> {
    help_from(include_str!("../../../docs/help.md"))
}

fn help_from(md: &str) -> Vec<(String, String)> {
    let plain = |t: &str| -> String {
        let mut out = String::new();
        let mut rest = t.replace("**", "");
        // [words](address): the words
        while let Some(a) = rest.find('[') {
            let Some(b) = rest.get(a..).and_then(|r| r.find("](")).map(|b| a + b) else {
                break;
            };
            let Some(c) = rest.get(b..).and_then(|r| r.find(')')).map(|c| b + c) else {
                break;
            };
            out.push_str(rest.get(..a).unwrap_or(""));
            out.push_str(rest.get(a + 1..b).unwrap_or(""));
            rest = rest.get(c + 1..).unwrap_or("").to_string();
        }
        out.push_str(&rest);
        out
    };
    let mut items: Vec<(String, String)> = Vec::new();
    for part in md.split("\n## ").skip(1) {
        let mut lines = part.lines();
        let q = lines.next().unwrap_or("").trim().to_string();
        let mut a = String::new();
        for l in lines {
            let l = l.trim_end();
            if l.trim().is_empty() {
                if !a.is_empty() && !a.ends_with("\n\n") {
                    a.push_str("\n\n");
                }
                continue;
            }
            let t = l.trim();
            if let Some(b) = t.strip_prefix("- ") {
                if !a.is_empty() && !a.ends_with('\n') {
                    a.push('\n');
                }
                a.push_str("• ");
                a.push_str(b);
            } else {
                if !a.is_empty() && !a.ends_with('\n') {
                    a.push(' ');
                }
                a.push_str(t);
            }
        }
        let a = plain(a.trim());
        if !q.is_empty() && !a.is_empty() {
            items.push((plain(&q), a));
        }
    }
    items
}

/// What the household's server said for Requests: None while it's being asked, Some(None) when it couldn't be
/// reached, else its music config and the person's requests.
pub type RequestsCheck<'a> =
    Option<Option<(&'a music::connect::Config, &'a [music::connect::Request])>>;

/// Settings › Requests (0.20.4's `requests()`): what the household's Plenty Connect server says (checking, not joined,
/// couldn't be reached, no Lidarr yet, or ready with its rules), Offer requests, and the person's requests.
pub fn requests_page(k: &Kept, joined: bool, check: RequestsCheck<'_>) -> Page {
    let note = if !joined {
        w("mu_requests_join")
    } else {
        match check {
            None => w("mu_checking_server"),
            Some(None) => w("mu_requests_unreachable"),
            Some(Some((c, _))) if !c.requests => {
                c.why.clone().unwrap_or_else(|| w("mu_requests_no_lidarr"))
            }
            Some(Some((c, _))) => {
                let mut t = w("mu_lidarr_ready");
                if c.approval {
                    t.push(' ');
                    t.push_str(&w("mu_requests_approval"));
                }
                if !c.whole_artist {
                    t.push(' ');
                    t.push_str(&w("mu_requests_no_artist"));
                }
                t
            }
        }
    };
    let mine: Vec<Row> = match check {
        Some(Some((_, list))) => list
            .iter()
            .take(30)
            .map(|r| {
                make::action(
                    &format!("{} · {}", r.title, r.artist),
                    None,
                    "request_row",
                    Some(&r.status),
                    false,
                )
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut sections = vec![
        make::section(None, vec![make::note(&note)]),
        make::section(
            None,
            vec![make::toggle(
                &w("mu_offer_requests"),
                Some(&w("mu_offer_requests_line")),
                "offer_requests",
                k.prefs.on("offer_requests"),
                None,
            )],
        ),
    ];
    if !mine.is_empty() {
        sections.push(make::section(Some(&w("mu_your_requests")), mine));
    }
    make::page(
        REQUESTS,
        &w("mu_requests"),
        &w("mu_requests_line"),
        sections,
    )
}

/// Home and Library's "Put Home back the way it was".
pub fn home_reset(k: &mut Kept) -> Result<(), String> {
    for key in ["home_sections", "start_tab", "library_top"] {
        k.prefs.0.remove(key);
    }
    k.save_state().map_err(|e| e.0)
}

/// The settings a page's sections hold (for search).
pub fn all_pages(k: &Kept, phone: &dyn Phone, joined: bool) -> Vec<Page> {
    [
        SOURCES, HOME, STREAMING, SOUND, SPEAKERS, CAR, LISTEN, REQUESTS,
    ]
    .iter()
    .filter_map(|id| page(k, phone, id, joined))
    .collect()
}

/// An empty section (for screens that fill a page themselves).
pub fn none() -> Vec<Section> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;

    #[test]
    fn every_page_builds() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let k = Kept::load(dir.path(), &phone);
        assert_eq!(all_pages(&k, &phone, true).len(), 8);
        assert_eq!(app().own.len(), 3);
    }

    fn action_ids(p: &Page) -> Vec<&'static str> {
        p.sections
            .iter()
            .flat_map(|s| s.rows.iter())
            .filter_map(|r| match r {
                Row::Action { id, .. } => Some(*id),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_rows_that_were_hidden_are_back() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        // Add from Plenty Connect only once this phone has joined
        let joined = page(&k, &phone, SOURCES, true).unwrap();
        assert!(action_ids(&joined).contains(&"add_from_connect"));
        let alone = page(&k, &phone, SOURCES, false).unwrap();
        assert!(!action_ids(&alone).contains(&"add_from_connect"));
        // Chosen playlists with smart downloads on
        k.prefs.put("smart_on", Val::Bool(true));
        let st = page(&k, &phone, STREAMING, false).unwrap();
        assert!(action_ids(&st).contains(&"smart_playlists"));
        // the custom equaliser's sliders, whichever preset
        let sound = page(&k, &phone, SOUND, false).unwrap();
        assert!(action_ids(&sound).contains(&"eq_custom"));
    }

    #[test]
    fn the_custom_equaliser() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        let (out, levels) = eq_custom(&k, &phone);
        assert_eq!(out, "This phone");
        assert_eq!(levels, [0.0; 10]);
        assert_eq!(k.prefs.eq_preset(&out), "Flat");
        let l = eq_custom_band(&mut k, &phone, 0, 3.4).unwrap();
        assert_eq!(l[0], 3.0);
        let l = eq_custom_band(&mut k, &phone, 9, -20.0).unwrap();
        assert_eq!(l[9], -12.0);
        // moving a slider makes Custom this output's sound, with these levels
        assert_eq!(k.prefs.eq_preset(&out), "Custom");
        assert_eq!(k.prefs.eq_levels(&out)[0], 3.0);
        assert_eq!(k.prefs.eq_levels(&out)[9], -12.0);
        // a band that isn't one changes nothing
        assert_eq!(eq_custom_band(&mut k, &phone, 10, 5.0).unwrap(), l);
        // another preset keeps the custom levels for later
        assert!(set(&mut k, &phone, "eq_preset", &Value::Text("Car".into())).unwrap());
        assert_eq!(eq_custom(&k, &phone).1, l);
        // kept
        let again = Kept::load(dir.path(), &phone);
        assert_eq!(eq_custom(&again, &phone).1, l);
        assert!(again
            .phone_only
            .get("outputs")
            .and_then(|o| o.as_set().cloned())
            .unwrap_or_default()
            .contains("This phone"));
    }

    #[test]
    fn help_comes_from_the_help_page() {
        let h = help_questions();
        assert!(h.len() >= 6);
        assert_eq!(h[0].0, "Getting started");
        assert!(h
            .iter()
            .all(|(q, a)| !q.contains("**") && !a.contains("**") && !a.contains("](")));
        let md = "# Title\n\nIntro.\n\n## One\n\n**Bold** and [a link](https://x).\n\n- first\n  more\n- second\n";
        let h = help_from(md);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].0, "One");
        assert_eq!(h[0].1, "Bold and a link.\n\n• first more\n• second");
    }

    #[test]
    fn requests_says_what_the_server_says() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let k = Kept::load(dir.path(), &phone);
        let note = |p: &Page| match p.sections.first().and_then(|s| s.rows.first()) {
            Some(Row::Note { text }) => text.clone(),
            _ => String::new(),
        };
        assert_eq!(note(&requests_page(&k, false, None)), w("mu_requests_join"));
        // joined: never "join" again (the click-through: it said join when joined)
        assert_eq!(
            note(&requests_page(&k, true, None)),
            w("mu_checking_server")
        );
        assert_eq!(
            note(&requests_page(&k, true, Some(None))),
            w("mu_requests_unreachable")
        );
        let off = music::connect::Config::default();
        assert_eq!(
            note(&requests_page(&k, true, Some(Some((&off, &[]))))),
            w("mu_requests_no_lidarr")
        );
        let on = music::connect::Config {
            requests: true,
            approval: true,
            ..Default::default()
        };
        let mine = vec![music::connect::Request {
            title: "Song".into(),
            artist: "Band".into(),
            status: "pending".into(),
            ..Default::default()
        }];
        let p = requests_page(&k, true, Some(Some((&on, &mine))));
        let n = note(&p);
        assert!(n.starts_with(&w("mu_lidarr_ready")) && n.contains(&w("mu_requests_approval")));
        assert_eq!(p.sections.len(), 3);
    }

    #[test]
    fn settings_change_with_their_rules() {
        let dir = tempfile::tempdir().unwrap();
        let phone = FakePhone::new(dir.path());
        let mut k = Kept::load(dir.path(), &phone);
        assert!(set(&mut k, &phone, "crossfade", &Value::Int(6)).unwrap());
        assert_eq!(k.prefs.int("crossfade"), 6);
        assert!(!set(&mut k, &phone, "crossfade", &Value::Int(30)).unwrap());
        assert!(set(&mut k, &phone, "carry_on", &Value::Bool(false)).unwrap());
        assert!(
            set(&mut k, &phone, "carry_on", &Value::Bool(true)).unwrap(),
            "the person may turn it back on here"
        );
        assert!(set(&mut k, &phone, "eq_preset", &Value::Text("Car".into())).unwrap());
        assert_eq!(k.prefs.eq_preset("This phone"), "Car");
        assert!(set(&mut k, &phone, "link_tidal", &Value::Bool(true)).unwrap());
        assert!(k.prefs.set("link_services").contains("tidal"));
        assert!(set(&mut k, &phone, "section_jump", &Value::Bool(false)).unwrap());
        assert!(k.prefs.text("home_sections").contains("jump:0"));
        assert!(set(&mut k, &phone, "downloaded_only", &Value::Bool(true)).unwrap());
        assert!(k.offline());
    }
}
