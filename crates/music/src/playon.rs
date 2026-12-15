//! Play on (0.20.4's `Remote`): Music Assistant's speakers and DLNA/UPnP speakers and TVs on the Wi-Fi, as requests
//! and answers. The song goes from the person's server straight to the speaker; the phone is only the remote. Songs
//! only this phone can open (this phone's own, an SMB share, a WebDAV folder with a sign-in) can't be sent.

use serde_json::{json, Map, Value};

use crate::model::{Account, Track};

/// A speaker the music can play on instead of the phone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Speaker {
    /// Music Assistant's player id, or the DLNA device's UDN.
    pub id: String,
    /// Its name.
    pub name: String,
    /// `ma` or `dlna`.
    pub kind: String,
    /// The line under its name ("Music Assistant · idle", "DLNA speaker").
    pub detail: String,
    /// Music Assistant's address, or the DLNA description's address.
    pub url: String,
    /// Music Assistant's token, or the DLNA AVTransport control address.
    pub control: String,
}

/// Where SSDP's search goes.
pub const SSDP_ADDRESS: &str = "239.255.255.250:1900";

/// The SSDP search for speakers that take a song to play (AVTransport).
pub fn ssdp_search() -> String {
    "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: urn:schemas-upnp-org:service:AVTransport:1\r\n\r\n".into()
}

/// The description's address from an SSDP answer.
pub fn location(answer: &str) -> Option<String> {
    answer.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        (k.trim().eq_ignore_ascii_case("location")).then(|| v.trim().to_string())
    })
}

fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = xml.find(&open)? + open.len();
    let end = xml.get(start..)?.find(&close)? + start;
    xml.get(start..end)
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// XML's own escapes.
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Joins a relative address to the description's.
pub fn join(base: &str, rel: &str) -> String {
    if rel.starts_with("http://") || rel.starts_with("https://") {
        return rel.to_string();
    }
    let after = base.find("://").map(|i| i + 3).unwrap_or(0);
    let host_end = base
        .get(after..)
        .and_then(|r| r.find('/'))
        .map(|i| i + after)
        .unwrap_or(base.len());
    let root = base.get(..host_end).unwrap_or(base);
    if rel.starts_with('/') {
        format!("{root}{rel}")
    } else {
        let dir = base
            .rfind('/')
            .filter(|i| *i >= host_end)
            .unwrap_or(host_end);
        format!("{}/{rel}", base.get(..dir).unwrap_or(root))
    }
}

/// A DLNA speaker from its description (None when it can't take a song).
pub fn describe(xml: &str, location: &str) -> Option<Speaker> {
    let name = tag(xml, "friendlyName")
        .map(unescape)
        .unwrap_or_else(|| "Speaker".into());
    let udn = tag(xml, "UDN")
        .map(str::to_string)
        .unwrap_or_else(|| location.into());
    let mut rest = xml;
    while let Some(i) = rest.find("<service>") {
        let after = rest.get(i..)?;
        let end = after.find("</service>").map(|e| e + "</service>".len())?;
        let service = after.get(..end)?;
        if service.contains("AVTransport") {
            let control = tag(service, "controlURL")?;
            return Some(Speaker {
                id: udn,
                name,
                kind: "dlna".into(),
                detail: "DLNA speaker".into(),
                url: location.into(),
                control: join(location, control.trim()),
            });
        }
        rest = after.get(end..)?;
    }
    None
}

/// A SOAP request's body and its SOAPACTION header.
pub fn soap(action: &str, args: &str, service: &str) -> (String, String) {
    (
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"urn:schemas-upnp-org:service:{service}:1\"><InstanceID>0</InstanceID>{args}</u:{action}></s:Body></s:Envelope>"
        ),
        format!("\"urn:schemas-upnp-org:service:{service}:1#{action}\""),
    )
}

/// SetAVTransportURI's arguments for a song.
pub fn set_uri_args(t: &Track, url: &str) -> String {
    let meta = format!(
        "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\"><item id=\"1\" parentID=\"0\" restricted=\"1\"><dc:title>{}</dc:title><upnp:artist>{}</upnp:artist><upnp:album>{}</upnp:album><upnp:class>object.item.audioItem.musicTrack</upnp:class><res protocolInfo=\"http-get:*:audio/mpeg:*\">{}</res></item></DIDL-Lite>",
        esc(&t.title),
        esc(&t.artist),
        esc(&t.album),
        esc(url)
    );
    format!(
        "<CurrentURI>{}</CurrentURI><CurrentURIMetaData>{}</CurrentURIMetaData>",
        esc(url),
        esc(&meta)
    )
}

/// SetVolume's arguments.
pub fn volume_args(v: i64) -> String {
    format!(
        "<Channel>Master</Channel><DesiredVolume>{}</DesiredVolume>",
        v.clamp(0, 100)
    )
}

/// The RenderingControl address beside an AVTransport one.
pub fn rendering_control(control: &str) -> String {
    control.replace("AVTransport", "RenderingControl")
}

/// The speaker's state from GetTransportInfo's answer ("PLAYING", "STOPPED").
pub fn transport_state(xml: &str) -> Option<String> {
    tag(xml, "CurrentTransportState").map(str::to_string)
}

/// A Music Assistant command (one POST to `<address>/api`, with its token as Bearer).
pub fn ma_body(command: &str, message_id: &str, args: Map<String, Value>) -> Value {
    json!({"command": command, "message_id": message_id, "args": Value::Object(args)})
}

/// Music Assistant's answer: its `result`, or the whole answer.
pub fn ma_result(v: &Value) -> &Value {
    v.get("result").unwrap_or(v)
}

/// Music Assistant's speakers from `players/all`.
pub fn ma_speakers(v: &Value, url: &str, token: &str) -> Vec<Speaker> {
    ma_result(v)
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter_map(Value::as_object)
        .filter(|o| o.get("available").and_then(Value::as_bool).unwrap_or(true))
        .map(|o| {
            let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let group = matches!(s("type").as_str(), "group" | "sync_group");
            let state = [s("state"), s("playback_state")]
                .into_iter()
                .find(|x| !x.is_empty())
                .unwrap_or_else(|| "idle".into());
            let name = if s("display_name").is_empty() {
                s("name")
            } else {
                s("display_name")
            };
            Speaker {
                id: s("player_id"),
                name,
                kind: "ma".into(),
                detail: format!(
                    "{}Music Assistant · {state}",
                    if group { "Group · " } else { "" }
                ),
                url: url.into(),
                control: token.into(),
            }
        })
        .collect()
}

/// Whether a speaker can fetch this song itself (not this phone's, not an SMB share, not a signed-in WebDAV folder).
pub fn can_send(a: Option<&Account>) -> bool {
    match a {
        Some(a) => {
            a.kind != "local" && a.kind != "smb" && !(a.kind == "webdav" && !a.user.is_empty())
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESC: &str = "<root><device><friendlyName>Living &amp; Room</friendlyName><UDN>uuid:abc</UDN><serviceList><service><serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType><controlURL>/rc</controlURL></service><service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><controlURL>ctl/avt</controlURL></service></serviceList></device></root>";

    #[test]
    fn a_dlna_speaker_from_its_answer_and_description() {
        let ans = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLocation: http://192.168.1.20:49152/desc.xml\r\n\r\n";
        let loc = location(ans).unwrap();
        assert_eq!(loc, "http://192.168.1.20:49152/desc.xml");
        let s = describe(DESC, &loc).unwrap();
        assert_eq!(s.name, "Living & Room");
        assert_eq!(s.id, "uuid:abc");
        assert_eq!(s.control, "http://192.168.1.20:49152/ctl/avt");
        assert_eq!(join(&loc, "/x"), "http://192.168.1.20:49152/x");
        assert!(describe("<root><friendlyName>TV</friendlyName></root>", &loc).is_none());
    }

    #[test]
    fn soap_and_state() {
        let (body, action) = soap("Play", "<Speed>1</Speed>", "AVTransport");
        assert!(body.contains("<u:Play xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\"><InstanceID>0</InstanceID><Speed>1</Speed></u:Play>"));
        assert_eq!(
            action,
            "\"urn:schemas-upnp-org:service:AVTransport:1#Play\""
        );
        let t = Track {
            title: "A & B".into(),
            ..Track::default()
        };
        let args = set_uri_args(&t, "http://h/a?x=1&y=2");
        assert!(args.starts_with("<CurrentURI>http://h/a?x=1&amp;y=2</CurrentURI>"));
        assert!(args.contains("A &amp;amp; B"));
        assert_eq!(
            volume_args(140),
            "<Channel>Master</Channel><DesiredVolume>100</DesiredVolume>"
        );
        assert_eq!(
            transport_state("<x><CurrentTransportState>STOPPED</CurrentTransportState></x>")
                .as_deref(),
            Some("STOPPED")
        );
        assert_eq!(
            rendering_control("http://h/AVTransport/ctl"),
            "http://h/RenderingControl/ctl"
        );
    }

    #[test]
    fn music_assistant() {
        let v = json!({"result": [
            {"player_id": "p1", "display_name": "Kitchen", "state": "playing"},
            {"player_id": "p2", "name": "Upstairs", "type": "sync_group"},
            {"player_id": "p3", "name": "Gone", "available": false}
        ]});
        let s = ma_speakers(&v, "http://ma:8095", "tok");
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].detail, "Music Assistant · playing");
        assert_eq!(s[1].name, "Upstairs");
        assert_eq!(s[1].detail, "Group · Music Assistant · idle");
        let mut args = Map::new();
        args.insert("player_id".into(), json!("p1"));
        assert_eq!(
            ma_body("players/cmd/play", "m1", args).to_string(),
            r#"{"command":"players/cmd/play","message_id":"m1","args":{"player_id":"p1"}}"#
        );
        let mut a = Account {
            kind: "webdav".into(),
            ..Account::default()
        };
        assert!(can_send(Some(&a)));
        a.user = "me".into();
        assert!(!can_send(Some(&a)));
        assert!(!can_send(None));
    }
}
