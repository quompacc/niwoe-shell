//! Pictures a mail wants from the network, only when the user asks for them:
//! fetching one tells the sender that the mail was opened, when, and from
//! which address.
//!
//! curl fetches them, over TLS alone and with nothing that says who asks.
//! Where it goes is decided here: the name is looked up and only addresses
//! out in the internet are passed on, so no mail can reach the router or
//! another device at home. That holds for every step of a redirect.

use std::collections::HashMap;
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use url::{Host, Url};

/// What came, by the address it stands in the mail with: kind and bytes.
pub type Loaded = HashMap<String, (&'static str, Vec<u8>)>;

/// The largest single picture.
const MOST_BYTES: usize = 5 << 20;
/// So many of one mail.
const MOST: usize = 100;
const AT_ONCE: usize = 6;
/// For one, and for all of them.
const PATIENCE: Duration = Duration::from_secs(10);
const ALL: Duration = Duration::from_secs(25);
const REDIRECTS: usize = 3;
const ADDRESSES: usize = 4;

/// Waits for the network: for a thread. What does not come is left out.
pub fn load(addresses: &[String]) -> Loaded {
    let until = Instant::now() + ALL;
    let next = Mutex::new(addresses.iter().take(MOST));
    let (done, came) = mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(addresses.len()) {
            let (done, next) = (done.clone(), &next);
            scope.spawn(move || loop {
                let one = next.lock().unwrap_or_else(PoisonError::into_inner).next();
                let Some(address) = one else { return };
                if let Some(picture) = fetch(address, until) {
                    let _ = done.send((address.clone(), picture));
                }
            });
        }
    });
    drop(done);
    came.into_iter().collect()
}

fn fetch(address: &str, until: Instant) -> Option<(&'static str, Vec<u8>)> {
    let mut url = Url::parse(address).ok()?;
    if url.scheme() == "http" {
        // Many still write it; nearly all of them have the other as well.
        url.set_scheme("https").ok()?;
    }
    for _ in 0..=REDIRECTS {
        let host = host(&url)?;
        let found = (host, 443).to_socket_addrs().ok()?.map(|a| a.ip());
        let there = public(found);
        let left = until.checked_duration_since(Instant::now())?.min(PATIENCE);
        match ask(&url, host, &there, left)? {
            Answer::Here(data) => return kind(&data).map(|kind| (kind, data)),
            Answer::Elsewhere(to) => url = to,
        }
    }
    None
}

/// The name of the computer, if the address is one we go to: TLS, its usual
/// port, no password, a name and no number.
fn host(url: &Url) -> Option<&str> {
    let plain = url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    match url.host()? {
        Host::Domain(name) if plain && name.contains('.') => Some(name),
        _ => None,
    }
}

fn public(found: impl Iterator<Item = IpAddr>) -> Vec<IpAddr> {
    let mut all = Vec::new();
    for ip in found.filter(|ip| is_public(*ip)) {
        if all.len() < ADDRESSES && !all.contains(&ip) {
            all.push(ip);
        }
    }
    all
}

enum Answer {
    Here(Vec<u8>),
    Elsewhere(Url),
}

fn ask(url: &Url, host: &str, there: &[IpAddr], patience: Duration) -> Option<Answer> {
    if there.is_empty() {
        return None;
    }
    let mut child = Command::new("curl")
        // No file of settings, no proxy (it would look the name up again),
        // brackets in an address mean themselves.
        .args(["-q", "-s", "-g", "--proto", "=https", "--noproxy", "*"])
        .args(["--connect-timeout", "5", "--max-time"])
        .arg(format!("{:.1}", patience.as_secs_f32().max(0.1)))
        .args(["--max-filesize", &MOST_BYTES.to_string()])
        // Says nothing about us; some refuse to answer without one.
        .args(["-A", "Mozilla/5.0", "-H"])
        .arg("Accept: image/png, image/jpeg, image/gif, image/webp")
        .args(["-w", "%{stderr}%{http_code} %{redirect_url}", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    // Not as an argument: those can be read by everybody on this computer.
    let said = child
        .stdin
        .take()?
        .write_all(settings(url, host, there).as_bytes());
    let out = child.wait_with_output().ok()?;
    if said.is_err() || !out.status.success() || out.stdout.len() > MOST_BYTES {
        return None;
    }
    answer(std::str::from_utf8(&out.stderr).ok()?, out.stdout)
}

fn settings(url: &Url, host: &str, there: &[IpAddr]) -> String {
    let mut url = url.clone();
    url.set_fragment(None);
    let url = url.as_str().replace('\\', "\\\\").replace('"', "\\\"");
    let there: Vec<String> = there
        .iter()
        .map(|ip| match ip {
            IpAddr::V4(ip) => ip.to_string(),
            IpAddr::V6(ip) => format!("[{ip}]"),
        })
        .collect();
    let there = there.join(",");
    format!("url = \"{url}\"\nresolve = \"{host}:443:{there}\"\n")
}

fn answer(said: &str, data: Vec<u8>) -> Option<Answer> {
    let (code, to) = said.split_once(' ')?;
    match code {
        "200" => Some(Answer::Here(data)),
        "301" | "302" | "303" | "307" | "308" => Url::parse(to).ok().map(Answer::Elsewhere),
        _ => None,
    }
}

/// By its first bytes; the server may say what it likes. No SVG: that is a
/// document.
fn kind(data: &[u8]) -> Option<&'static str> {
    match data {
        [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

/// Ranges that lead to nobody out there (IANA's registries of special
/// addresses).
const V4: [(Ipv4Addr, u8); 15] = [
    (Ipv4Addr::new(0, 0, 0, 0), 8),
    (Ipv4Addr::new(10, 0, 0, 0), 8),
    (Ipv4Addr::new(100, 64, 0, 0), 10),
    (Ipv4Addr::new(127, 0, 0, 0), 8),
    (Ipv4Addr::new(169, 254, 0, 0), 16),
    (Ipv4Addr::new(172, 16, 0, 0), 12),
    (Ipv4Addr::new(192, 0, 0, 0), 24),
    (Ipv4Addr::new(192, 0, 2, 0), 24),
    (Ipv4Addr::new(192, 88, 99, 0), 24),
    (Ipv4Addr::new(192, 168, 0, 0), 16),
    (Ipv4Addr::new(198, 18, 0, 0), 15),
    (Ipv4Addr::new(198, 51, 100, 0), 24),
    (Ipv4Addr::new(203, 0, 113, 0), 24),
    (Ipv4Addr::new(224, 0, 0, 0), 4),
    (Ipv4Addr::new(240, 0, 0, 0), 4),
];
/// The same within `2000::/3`, the only part of IPv6 the internet uses.
const V6: [(Ipv6Addr, u8); 4] = [
    (Ipv6Addr::new(0x2001, 0, 0, 0, 0, 0, 0, 0), 23),
    (Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0x2002, 0, 0, 0, 0, 0, 0, 0), 16),
    (Ipv6Addr::new(0x3fff, 0, 0, 0, 0, 0, 0, 0), 20),
];

fn is_public(ip: IpAddr) -> bool {
    let v4 = |ip: Ipv4Addr| {
        let within =
            |(net, len): (Ipv4Addr, u8)| (u32::from(ip) ^ u32::from(net)) >> (32 - len) == 0;
        !V4.into_iter().any(within)
    };
    let ip = match ip {
        IpAddr::V4(ip) => return v4(ip),
        IpAddr::V6(ip) => ip,
    };
    if let Some(inner) = ip.to_ipv4_mapped() {
        return v4(inner);
    }
    let within =
        |(net, len): (Ipv6Addr, u8)| (u128::from(ip) ^ u128::from(net)) >> (128 - len) == 0;
    // NAT64: an address of the old kind stands at the end.
    if within((Ipv6Addr::new(0x64, 0xff9b, 0, 0, 0, 0, 0, 0), 96)) {
        let [.., a, b, c, d] = ip.octets();
        return v4(Ipv4Addr::new(a, b, c, d));
    }
    within((Ipv6Addr::new(0x2000, 0, 0, 0, 0, 0, 0, 0), 3)) && !V6.into_iter().any(within)
}

#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;
