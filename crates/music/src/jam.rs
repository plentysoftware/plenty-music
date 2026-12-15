//! Jam (0.20.4's `Jam`): friends add songs to the queue from their own phones. The phone shares a small web page on
//! the Wi-Fi (no app, no account); the QR code holds its address and a one-time key, so only people who can see the
//! screen join. This is the part with no network: reading a guest's request, the rules, and the answers.

use std::collections::HashMap;

/// The port tried first (0.20.4's).
pub const PORT: u16 = 8686;
/// The longest line read (a line that never ends turns the guest away).
pub const MAX_LINE: usize = 4096;
/// The most headers read.
pub const MAX_HEADERS: usize = 60;
/// The biggest body a guest may send.
pub const MAX_BODY: usize = 20_000;
/// A Jam with no guests and no music for this long ends by itself.
pub const IDLE_MS: i64 = 30 * 60_000;
/// The longest guest name.
pub const MAX_NAME: usize = 24;

/// A guest's request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Request {
    /// GET or POST.
    pub method: String,
    /// The path, without the query.
    pub path: String,
    /// The query's and the form's values, the form's winning.
    pub values: HashMap<String, String>,
}

/// Reads a request's first line and headers, giving the request (without its body's values) and the body's length.
/// None when it breaks the limits.
pub fn head(text: &str) -> Option<(Request, usize)> {
    let mut lines = text.split("\r\n");
    let first = lines.next()?;
    if first.len() > MAX_LINE {
        return None;
    }
    let mut parts = first.split(' ');
    let method = parts.next()?.to_string();
    let target = parts.next()?;
    let mut len = 0usize;
    for (n, h) in lines.enumerate() {
        if h.is_empty() {
            break;
        }
        if n >= MAX_HEADERS || h.len() > MAX_LINE {
            return None;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().ok()?;
            }
        }
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    Some((
        Request {
            method,
            path: path.to_string(),
            values: params(query),
        },
        len,
    ))
}

/// Adds a form body's values.
pub fn add_form(r: &mut Request, body: &str) {
    r.values.extend(params(body));
}

/// `a=1&b=two%20words` as values.
pub fn params(s: &str) -> HashMap<String, String> {
    s.split('&')
        .filter_map(|p| {
            let (k, v) = p.split_once('=')?;
            Some((decode(k)?, decode(v)?))
        })
        .collect()
}

fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        match c {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Whether the request carries the Jam's key (compared in steady time).
pub fn key_ok(r: &Request, key: &str) -> bool {
    let given = r.values.get("k").map(String::as_str).unwrap_or("");
    if key.is_empty() || given.len() != key.len() {
        return false;
    }
    given
        .bytes()
        .zip(key.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// An answer, ready to send.
pub fn answer(code: u16, kind: &str, body: &str) -> Vec<u8> {
    let status = match code {
        200 => "OK",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        _ => "Bad Request",
    };
    let mut out = format!(
        "HTTP/1.1 {code} {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    out.extend_from_slice(body.as_bytes());
    out
}

/// The words for a turned-away guest.
pub const ENDED: &str = "This Jam has ended, or the link is old. Scan the code again.";

/// The rules and who added what.
#[derive(Debug, Clone, Default)]
pub struct Guests {
    /// Songs each guest has waiting.
    pub counts: HashMap<String, i64>,
    /// Song key to the guest who added it.
    pub added_by: HashMap<String, String>,
}

impl Guests {
    /// A guest's name, tidied ("A friend" when none).
    pub fn name(raw: Option<&String>) -> String {
        let n: String = raw
            .map(|s| s.trim().chars().take(MAX_NAME).collect())
            .unwrap_or_default();
        if n.trim().is_empty() {
            "A friend".into()
        } else {
            n
        }
    }

    /// Adds a guest's song, or says why not.
    pub fn add(&mut self, guest: &str, key: &str, max_each: i64) -> Result<(), String> {
        let n = self.counts.get(guest).copied().unwrap_or(0);
        if n >= max_each {
            return Err(format!(
                "You've added {max_each} songs: wait for one to play."
            ));
        }
        self.counts.insert(guest.to_string(), n + 1);
        self.added_by.insert(key.to_string(), guest.to_string());
        Ok(())
    }

    /// A guest's song has played: they can add another.
    pub fn played(&mut self, key: &str) {
        if let Some(g) = self.added_by.remove(key) {
            if let Some(n) = self.counts.get_mut(&g) {
                *n = (*n - 1).max(0);
            }
        }
    }

    /// How many people have joined.
    pub fn people(&self) -> usize {
        self.counts.len()
    }
}

/// The guests' page (the key goes in where `__KEY__` is).
pub fn page(key: &str) -> String {
    PAGE.replace("__KEY__", key)
}

const PAGE: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Jam · Plenty Music</title><style>
body{margin:0;font-family:system-ui,sans-serif;background:#000;color:#fff}
header{background:#1D4ED8;padding:20px 16px;border-radius:0 0 24px 24px}h1{margin:0;font-size:24px}
main{padding:16px}input,button{font:inherit}input{width:100%;box-sizing:border-box;padding:14px;border-radius:14px;border:0;margin:8px 0}
.row{display:flex;align-items:center;gap:10px;padding:10px 0;border-bottom:1px solid #ffffff1a}.row div{flex:1;min-width:0}
.t{font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.a{opacity:.75;font-size:14px}
button{background:#FACC15;color:#000;border:0;border-radius:20px;padding:10px 14px;font-weight:700;min-height:44px}
.now{background:#ffffff14;border-radius:16px;padding:12px;margin-bottom:8px}#msg{min-height:22px;color:#FACC15}
</style></head><body><header><h1>Jam</h1><div>Add songs to the queue</div></header><main>
<label for="name">Your name</label><input id="name" placeholder="So people know who picked it" maxlength="24">
<div class="now"><div class="a">Playing now</div><div id="now" class="t">…</div><button id="skip" hidden>Skip</button></div>
<label for="q">Find a song</label><input id="q" placeholder="Song or artist" autocomplete="off"><div id="msg" role="status"></div>
<div id="results"></div><h3>Up next</h3><div id="next"></div></main><script>
const K='__KEY__',n=document.getElementById('name');n.value=localStorage.getItem('jamname')||'';n.onchange=()=>localStorage.setItem('jamname',n.value);
const esc=s=>s.replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
async function queue(){try{const r=await(await fetch('/queue?k='+K)).json();document.getElementById('now').textContent=r.now||'Nothing yet';
document.getElementById('skip').hidden=!r.canSkip;document.getElementById('next').innerHTML=r.next.map(t=>'<div class="row"><div><div class="t">'+esc(t.title)+'</div><div class="a">'+esc(t.artist)+(t.by?' · added by '+esc(t.by):'')+'</div></div></div>').join('')||'<div class="a">Nothing queued</div>'}catch(e){}}
let timer;document.getElementById('q').oninput=e=>{clearTimeout(timer);timer=setTimeout(async()=>{const q=e.target.value.trim();if(!q){results.innerHTML='';return}
const r=await(await fetch('/search?k='+K+'&q='+encodeURIComponent(q))).json();results.innerHTML=r.map((t,i)=>'<div class="row"><div><div class="t">'+esc(t.title)+'</div><div class="a">'+esc(t.artist)+'</div></div><button data-k="'+esc(t.key)+'">Add</button></div>').join('')||'<div class="a">Not in the library</div>'},300)};
results.onclick=async e=>{const k=e.target.dataset&&e.target.dataset.k;if(!k)return;const b=new URLSearchParams({k:K,key:k,name:n.value||'A friend'});
const r=await fetch('/add',{method:'POST',body:b});msg.textContent=await r.text();queue()};
document.getElementById('skip').onclick=async()=>{const r=await fetch('/skip',{method:'POST',body:new URLSearchParams({k:K})});msg.textContent=await r.text();setTimeout(queue,800)};
queue();setInterval(queue,5000);
</script></body></html>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_request() {
        let (mut r, len) =
            head("POST /add?k=abc HTTP/1.1\r\nHost: x\r\nContent-Length: 27\r\n\r\n").unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(r.path, "/add");
        assert_eq!(len, 27);
        add_form(&mut r, "key=s1%7Cid&name=Sam+Smith");
        assert_eq!(r.values["key"], "s1|id");
        assert_eq!(r.values["name"], "Sam Smith");
        assert!(key_ok(&r, "abc"));
        assert!(!key_ok(&r, "abd"));
        assert!(!key_ok(&r, ""));
        let long = format!("GET /{} HTTP/1.1\r\n\r\n", "a".repeat(5000));
        assert!(head(&long).is_none());
    }

    #[test]
    fn the_rules() {
        let mut g = Guests::default();
        assert_eq!(Guests::name(Some(&"  ".to_string())), "A friend");
        assert!(g.add("Sam", "a", 2).is_ok());
        assert!(g.add("Sam", "b", 2).is_ok());
        assert_eq!(
            g.add("Sam", "c", 2).unwrap_err(),
            "You've added 2 songs: wait for one to play."
        );
        g.played("a");
        assert!(g.add("Sam", "c", 2).is_ok());
        assert_eq!(g.people(), 1);
        let a = String::from_utf8(answer(403, "text/plain", ENDED)).unwrap();
        assert!(a.starts_with("HTTP/1.1 403 Forbidden\r\n"));
        assert!(page("k1").contains("const K='k1'"));
    }
}
