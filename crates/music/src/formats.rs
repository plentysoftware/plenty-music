//! Which kinds of audio file the phone plays itself, and which need a server to convert them first (0.20.4's
//! `Formats`), and the skipped-types line (`skipped_<id>`: "ape:12,wma:3").

use std::collections::BTreeMap;

/// What the phone plays (symphonia, or the phone's own decoders).
pub const PHONE: [&str; 21] = [
    "mp3", "mp2", "m4a", "m4b", "mp4", "aac", "adts", "flac", "ogg", "oga", "opus", "wav", "mka",
    "webm", "weba", "amr", "3gp", "ac3", "eac3", "ec3", "ts",
];
/// What only Jellyfin, Emby and Navidrome play (they convert it).
pub const SERVER_ONLY: [&str; 18] = [
    "wma", "asf", "ape", "wv", "aiff", "aif", "aifc", "dsf", "dff", "tta", "mpc", "caf", "alac",
    "dts", "tak", "shn", "mid", "midi",
];

/// Shown in Settings › Music sources and Help.
pub const SUMMARY: &str = "Plays MP3, AAC, ALAC, FLAC, Ogg, Opus, WAV, WebM, AMR, AC-3, E-AC-3, DTS and TrueHD. WMA, APE, WavPack, AIFF, DSD (DSF, DFF), TTA, Musepack and TAK play from Jellyfin, Emby and Navidrome, which convert them without losing quality.";

/// A file's extension, lower case ("" when none).
pub fn ext(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) => name.get(i + 1..).unwrap_or("").to_lowercase(),
        None => String::new(),
    }
}

/// A server's container name ("flac", "m4a", "ape") or a file name: whether the phone plays it. Unknown: try it.
pub fn phone_plays(container_or_path: &str) -> bool {
    let c = if container_or_path.contains('.') || container_or_path.contains('/') {
        ext(container_or_path)
    } else {
        container_or_path.to_lowercase()
    };
    let c = c.split(',').next().unwrap_or("").trim().to_string();
    c.is_empty() || !SERVER_ONLY.contains(&c.as_str())
}

/// Whether a folder lists the file at all (any audio kind it knows).
pub fn is_audio(path: &str) -> bool {
    let e = ext(path);
    PHONE.contains(&e.as_str()) || SERVER_ONLY.contains(&e.as_str())
}

/// Reads `skipped_<id>` ("ape:12,wma:3").
pub fn skipped_from(text: &str) -> BTreeMap<String, i64> {
    text.split(',')
        .filter_map(|e| {
            let mut p = e.split(':');
            let (k, v) = (p.next()?, p.next()?);
            if p.next().is_some() || k.is_empty() {
                return None;
            }
            Some((k.to_string(), v.parse().unwrap_or(0)))
        })
        .collect()
}

/// Writes `skipped_<id>` from each skipped file's extension, in the order first seen (as 0.20.4's `groupingBy`).
pub fn skipped_text(exts: &[String]) -> String {
    let mut order: Vec<(String, i64)> = Vec::new();
    for e in exts {
        match order.iter_mut().find(|(k, _)| k == e) {
            Some((_, n)) => *n += 1,
            None => order.push((e.clone(), 1)),
        }
    }
    order
        .iter()
        .map(|(k, n)| format!("{k}:{n}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// A folder's track number and title from its file name ("01 - Song" → 1, "Song"; "1999" stays a title).
pub fn split_name(name: &str) -> (i64, String) {
    let n = name.trim();
    let digits: String = n.chars().take_while(|c| c.is_ascii_digit()).collect();
    if (1..=3).contains(&digits.len()) {
        let rest = n.get(digits.len()..).unwrap_or("");
        let sep: String = rest.chars().take_while(|c| " ._-".contains(*c)).collect();
        let title = rest.get(sep.len()..).unwrap_or("").trim();
        if !sep.is_empty() && !title.is_empty() {
            return (digits.parse().unwrap_or(0), title.to_string());
        }
    }
    (0, n.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_plays_common_formats() {
        for f in [
            "song.mp3",
            "a/b/Song.FLAC",
            "x.m4a",
            "x.ogg",
            "x.opus",
            "x.wav",
            "x.mka",
            "x.ac3",
            "flac",
            "m4a",
            "mp3,mp2",
        ] {
            assert!(phone_plays(f), "{f}");
        }
    }

    #[test]
    fn server_only_formats() {
        for f in [
            "x.wma", "x.ape", "x.wv", "x.aiff", "x.dsf", "x.dff", "x.tta", "ape", "asf", "dsf",
        ] {
            assert!(!phone_plays(f), "{f}");
        }
        assert!(phone_plays("") && phone_plays("mystery"));
    }

    #[test]
    fn folders() {
        assert!(is_audio("Music/A/B/01 x.ape"));
        assert!(!is_audio("Music/A/B/cover.jpg"));
        assert_eq!(split_name("01 - Song"), (1, "Song".into()));
        assert_eq!(split_name("12. Song Name"), (12, "Song Name".into()));
        assert_eq!(split_name("1999"), (0, "1999".into()));
        assert_eq!(split_name("08 Tone AC3"), (8, "Tone AC3".into()));
    }

    #[test]
    fn skipped_line() {
        let t = skipped_text(&["ape".into(), "wma".into(), "ape".into()]);
        assert_eq!(t, "ape:2,wma:1");
        assert_eq!(skipped_from(&t).get("ape"), Some(&2));
        assert!(skipped_from("").is_empty());
    }
}
