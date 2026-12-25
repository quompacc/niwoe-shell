//! Looking for servers in the own network, only when the user asks: what
//! announces itself (avahi), and which neighbours answer as a Windows
//! server. Only connections going out: the firewall stays as it is.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use tokio::net::{TcpStream, UdpSocket};
use tokio::time::timeout;
use zbus::{MatchRule, MessageStream};

use super::{Address, Server};

const AVAHI: &str = "org.freedesktop.Avahi";
/// Announcements are collected this long.
const LISTEN: Duration = Duration::from_millis(2500);
const KNOCK: Duration = Duration::from_millis(900);
const NAME: Duration = Duration::from_millis(700);
const SMB: u16 = 445;

/// A server that was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub address: Address,
    pub ip: Option<Ipv4Addr>,
}

pub async fn servers() -> Vec<Found> {
    let (announced, near) = tokio::join!(announced(), neighbours());
    let announced = announced.unwrap_or_else(|e| {
        tracing::info!("avahi: {e}");
        Vec::new()
    });
    merge(announced, near)
}

/// One entry for each server and kind; an announced name is the better one.
fn merge(announced: Vec<Found>, near: Vec<Found>) -> Vec<Found> {
    let ssh = |f: &Found| matches!(&f.address, Address::Server(s) if s.ssh);
    let mut out: Vec<Found> = Vec::new();
    for found in announced.into_iter().chain(near) {
        let same = |o: &&Found| {
            ssh(o) == ssh(&found) && (o.ip.is_some() && o.ip == found.ip || o.name == found.name)
        };
        if !out.iter().any(|o| same(&o)) {
            out.push(found);
        }
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

fn server(ssh: bool, host: String, port: Option<u16>) -> Address {
    Address::Server(Server {
        ssh,
        host,
        port,
        ..Server::default()
    })
}

async fn announced() -> zbus::Result<Vec<Found>> {
    let bus = zbus::Connection::system().await?;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(AVAHI)?
        .interface("org.freedesktop.Avahi.ServiceBrowser")?
        .member("ItemNew")?
        .build();
    let mut news = MessageStream::for_match_rule(rule, &bus, Some(256)).await?;
    let any = -1i32;
    for kind in ["_smb._tcp", "_sftp-ssh._tcp"] {
        bus.call_method(
            Some(AVAHI),
            "/",
            Some("org.freedesktop.Avahi.Server"),
            "ServiceBrowserNew",
            &(any, 0i32, kind, "", 0u32),
        )
        .await?;
    }
    let mut items: HashMap<(String, String), (i32, String)> = HashMap::new();
    let _ = timeout(LISTEN, async {
        while let Some(Ok(item)) = crate::ui::next(&mut news).await {
            let body = item.body();
            let read = body.deserialize::<(i32, i32, String, String, String, u32)>();
            if let Ok((interface, _, name, kind, domain, _)) = read {
                items.entry((name, kind)).or_insert((interface, domain));
            }
        }
    })
    .await;
    let mut out = Vec::new();
    for ((name, kind), (interface, domain)) in items {
        let body = (interface, 0i32, &name, &kind, &domain, 0i32, 0u32);
        let asked = bus.call_method(
            Some(AVAHI),
            "/",
            Some("org.freedesktop.Avahi.Server"),
            "ResolveService",
            &body,
        );
        let Ok(Ok(answer)) = timeout(NAME, asked).await else {
            continue;
        };
        type Service = (
            i32,
            i32,
            String,
            String,
            String,
            String,
            i32,
            String,
            u16,
            Vec<Vec<u8>>,
            u32,
        );
        let body = answer.body();
        let Ok(service) = body.deserialize::<Service>() else {
            continue;
        };
        let Ok(ip) = service.7.parse::<Ipv4Addr>() else {
            continue;
        };
        let ssh = kind.starts_with("_sftp");
        let usual = if ssh { 22 } else { SMB };
        let port = Some(service.8).filter(|p| *p != usual);
        // Names of others are shown, never obeyed: the address is ours.
        out.push(Found {
            name,
            address: server(ssh, ip.to_string(), port),
            ip: Some(ip),
        });
    }
    Ok(out)
}

/// The neighbours that take connections as a Windows server.
async fn neighbours() -> Vec<Found> {
    let Some((own, mask)) = own_network() else {
        return Vec::new();
    };
    let mut knocks = tokio::task::JoinSet::new();
    for ip in around(own, mask) {
        knocks.spawn(async move {
            let to = SocketAddr::new(IpAddr::V4(ip), SMB);
            let open = timeout(KNOCK, TcpStream::connect(to)).await;
            matches!(open, Ok(Ok(_))).then_some(ip)
        });
    }
    let mut out = Vec::new();
    while let Some(knock) = knocks.join_next().await {
        if let Ok(Some(ip)) = knock {
            let name = match name_of(ip).await {
                Some(name) => name,
                None => router_name(ip).await.unwrap_or_else(|| ip.to_string()),
            };
            out.push(Found {
                name,
                address: server(false, ip.to_string(), None),
                ip: Some(ip),
            });
        }
    }
    out
}

/// The addresses beside `own`, at most those of its /24. Only in private
/// networks: strangers are not knocked at.
fn around(own: Ipv4Addr, mask: Ipv4Addr) -> impl Iterator<Item = Ipv4Addr> {
    let mask = u32::from(mask) | 0xffff_ff00;
    let (me, net) = (u32::from(own), u32::from(own) & mask);
    let last = if own.is_private() { net | !mask } else { net };
    (net + 1..last.max(net + 1))
        .filter(move |ip| *ip != me)
        .map(Ipv4Addr::from)
}

/// Address and mask of the interface the default route goes over.
fn own_network() -> Option<(Ipv4Addr, Ipv4Addr)> {
    let routes = std::fs::read_to_string("/proc/net/route").ok()?;
    let interface = default_interface(&routes)?;
    let mut list = std::ptr::null_mut();
    // SAFETY: the list is only read below and freed at the end.
    if unsafe { libc::getifaddrs(&mut list) } != 0 {
        return None;
    }
    let mut found = None;
    let mut at = list;
    while !at.is_null() {
        // SAFETY: `at` walks the list getifaddrs made; addresses are only
        // read as IPv4 where the family says so.
        unsafe {
            let entry = &*at;
            let name = std::ffi::CStr::from_ptr(entry.ifa_name);
            let v4 = |a: *const libc::sockaddr| {
                (!a.is_null() && (*a).sa_family == libc::AF_INET as libc::sa_family_t).then(|| {
                    let a = std::ptr::read_unaligned(a.cast::<libc::sockaddr_in>());
                    Ipv4Addr::from(u32::from_be(a.sin_addr.s_addr))
                })
            };
            if name.to_bytes() == interface.as_bytes() {
                if let (Some(ip), Some(mask)) = (v4(entry.ifa_addr), v4(entry.ifa_netmask)) {
                    found = Some((ip, mask));
                }
            }
            at = entry.ifa_next;
        }
    }
    // SAFETY: made by getifaddrs, freed once.
    unsafe { libc::freeifaddrs(list) };
    found
}

fn default_interface(routes: &str) -> Option<&str> {
    routes.lines().skip(1).find_map(|line| {
        let mut fields = line.split_whitespace();
        let (interface, target) = (fields.next()?, fields.next()?);
        (target == "00000000").then_some(interface)
    })
}

/// The name a Windows server says it has (NetBIOS node status).
async fn name_of(ip: Ipv4Addr) -> Option<String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.ok()?;
    socket.connect((ip, 137)).await.ok()?;
    let mut ask = vec![0x4e, 0x57, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0x20];
    // The name "*", written in halves of bytes.
    ask.extend(b"CK");
    ask.extend([b'A'; 30]);
    ask.extend([0, 0, 0x21, 0, 1]);
    socket.send(&ask).await.ok()?;
    let mut buffer = [0u8; 1024];
    let n = timeout(NAME, socket.recv(&mut buffer)).await.ok()?.ok()?;
    node_name(&buffer[..n])
}

/// The name the home's router has for it, without its domain.
async fn router_name(ip: Ipv4Addr) -> Option<String> {
    let look = tokio::task::spawn_blocking(move || {
        // SAFETY: a zeroed sockaddr_in is a valid one.
        let mut address: libc::sockaddr_in = unsafe { std::mem::zeroed() };
        address.sin_family = libc::AF_INET as libc::sa_family_t;
        address.sin_addr.s_addr = u32::from(ip).to_be();
        let mut name = [0u8; 256];
        // SAFETY: both buffers are given with their own lengths.
        let done = unsafe {
            libc::getnameinfo(
                (&raw const address).cast(),
                std::mem::size_of_val(&address) as libc::socklen_t,
                name.as_mut_ptr().cast(),
                name.len() as libc::socklen_t,
                std::ptr::null_mut(),
                0,
                libc::NI_NAMEREQD,
            )
        };
        let name = std::ffi::CStr::from_bytes_until_nul(&name).ok()?;
        (done == 0).then(|| name.to_string_lossy().into_owned())
    });
    let name = timeout(NAME, look).await.ok()?.ok()??;
    let name = name.split('.').next()?;
    let plain = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    (!name.is_empty() && name.chars().all(plain)).then(|| name.to_owned())
}

/// The first unique name of the kind "file server" or "computer".
fn node_name(answer: &[u8]) -> Option<String> {
    // Head, the name asked for, type, class, time, length.
    let names = answer.get(12 + 34 + 10..)?;
    let (count, names) = names.split_first()?;
    let named = |kind: u8| {
        names
            .as_chunks::<18>()
            .0
            .iter()
            .take(usize::from(*count))
            .find(|n| {
                let group = n[16] & 0x80 != 0;
                n[15] == kind && !group
            })
    };
    let name = named(0x20).or_else(|| named(0))?;
    let name = String::from_utf8_lossy(&name[..15]).trim().to_owned();
    let plain = |c: char| c.is_alphanumeric() || "-_.".contains(c);
    (!name.is_empty() && name.chars().all(plain)).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_own_private_network_is_asked() {
        let v4 = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let home: Vec<_> = around(v4("192.168.1.20"), v4("255.255.255.0")).collect();
        assert_eq!(home.len(), 253);
        assert!(!home.contains(&v4("192.168.1.20")));
        assert!(home.contains(&v4("192.168.1.1")) && home.contains(&v4("192.168.1.254")));
        // A large network: only what is near.
        assert_eq!(around(v4("10.1.2.3"), v4("255.0.0.0")).count(), 253);
        assert_eq!(around(v4("84.1.2.3"), v4("255.255.255.0")).count(), 0);
        let routes = "Iface Destination Gateway\ntun0 0000A8C0 0 1\neth0 00000000 0101A8C0 3\n";
        assert_eq!(default_interface(routes), Some("eth0"));
    }

    #[test]
    fn a_server_found_twice_is_shown_once_with_its_better_name() {
        let ip = Ipv4Addr::new(192, 168, 1, 2);
        let found = |name: &str, ssh| Found {
            name: name.into(),
            address: server(ssh, ip.to_string(), None),
            ip: Some(ip),
        };
        let all = merge(
            vec![found("Heimserver", false), found("Werk", true)],
            vec![found("NAS", false)],
        );
        let names: Vec<&str> = all.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Heimserver", "Werk"]);
    }

    #[test]
    fn a_name_is_read_from_the_answer_and_nonsense_is_not() {
        let mut answer = vec![0u8; 12 + 34 + 10];
        answer.push(2);
        answer.extend(b"GRUPPE         \x00\x80\x00");
        answer.extend(b"MEIN-NAS       \x20\x04\x00");
        assert_eq!(node_name(&answer).as_deref(), Some("MEIN-NAS"));
        assert_eq!(node_name(&answer[..40]), None);
        assert_eq!(node_name(&[]), None);
    }
}
