//! What is plugged in: phones and cameras (gvfs's monitors) and drives
//! that are not mounted yet (udisks2). Nothing is opened by itself; at the
//! left a device only says that it is there.

use std::path::Path;
use std::time::Duration;

use niwoe_folder::places::{Kind, Place};
use niwoe_i18n::t;
use tokio::time::{sleep, timeout};
use zbus::zvariant::{Structure, Value};
use zbus::{MatchRule, MessageStream};

use super::{device, Address};

const FACE: &str = "org.gtk.Private.RemoteVolumeMonitor";
const PATH: &str = "/org/gtk/Private/RemoteVolumeMonitor";
const MONITORS: [&str; 4] = [
    "org.gtk.vfs.AfcVolumeMonitor",
    "org.gtk.vfs.MTPVolumeMonitor",
    "org.gtk.vfs.GPhoto2VolumeMonitor",
    "org.gtk.vfs.UDisks2VolumeMonitor",
];
/// Changes within this pause are read together.
const SETTLE: Duration = Duration::from_millis(400);
const ANSWER: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub address: Address,
}

/// Tell `tell` what is plugged in, now and after each change; `false` ends
/// it. Without a session bus there is nothing to tell.
pub async fn follow(tell: impl Fn(Vec<Device>) -> bool) -> zbus::Result<()> {
    let bus = zbus::Connection::session().await?;
    let rule = |face: &'static str| {
        let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal);
        rule.interface(face).map(|r| r.build())
    };
    let mut devices = MessageStream::for_match_rule(rule(FACE)?, &bus, Some(64)).await?;
    let tracker = rule("org.gtk.vfs.MountTracker")?;
    let mut mounts = MessageStream::for_match_rule(tracker, &bus, Some(64)).await?;
    loop {
        if !tell(list(&bus).await) {
            return Ok(());
        }
        let news = tokio::select! {
            n = crate::ui::next(&mut devices) => n,
            n = crate::ui::next(&mut mounts) => n,
        };
        if news.is_none() {
            return Ok(());
        }
        sleep(SETTLE).await;
        let none = Duration::ZERO;
        while let Ok(Some(_)) = timeout(none, crate::ui::next(&mut devices)).await {}
        while let Ok(Some(_)) = timeout(none, crate::ui::next(&mut mounts)).await {}
    }
}

async fn list(bus: &zbus::Connection) -> Vec<Device> {
    let mut out = Vec::new();
    for name in MONITORS {
        let asked = bus.call_method(Some(name), PATH, Some(FACE), "List", &());
        match timeout(ANSWER, asked).await {
            Ok(Ok(answer)) => {
                let body = answer.body();
                if let Ok(all) = body.deserialize::<Structure>() {
                    out.extend(volumes(&all));
                }
            }
            Ok(Err(e)) => tracing::info!("{name}: {e}"),
            Err(_) => tracing::info!("{name}: no answer"),
        }
    }
    tidy(&mut out);
    out
}

/// The volumes of a monitor's answer (drives, volumes, mounts).
fn volumes(all: &Structure) -> Vec<Device> {
    let Some(Value::Array(volumes)) = all.fields().get(1) else {
        return Vec::new();
    };
    volumes
        .iter()
        .filter_map(|volume| {
            let Value::Structure(volume) = volume else {
                return None;
            };
            let fields = volume.fields();
            let text = |i: usize| match fields.get(i) {
                Some(Value::Str(s)) => s.as_str(),
                _ => "",
            };
            let (name, root, mount) = (text(1), text(5), text(9));
            let address = match root {
                // A drive; one that is mounted is in the mount table.
                "" => {
                    let Some(Value::Dict(ids)) = fields.get(10) else {
                        return None;
                    };
                    let mut ids = ids.iter();
                    let node = ids.find_map(|(k, v)| match (k, v) {
                        (Value::Str(k), Value::Str(v)) if k == "unix-device" => Some(v.to_string()),
                        _ => None,
                    })?;
                    (mount.is_empty() && node.starts_with("/dev/")).then_some(())?;
                    Address::Disk(node.into())
                }
                root => device(root)?,
            };
            Some(Device {
                name: name.to_owned(),
                address,
            })
        })
        .collect()
}

/// An iPhone is a phone and, for gvfs, a camera and a second place for its
/// apps: shown once, and the apps under a name that says so.
fn tidy(all: &mut Vec<Device>) {
    let scheme = |d: &Device, s: &str| matches!(&d.address, Address::Device(u) if u.starts_with(s));
    let phone = all.iter().any(|d| scheme(d, "afc://"));
    all.retain(|d| {
        let apple = ["iPhone", "iPad", "iPod", "Apple"];
        !(phone && scheme(d, "gphoto2://") && apple.iter().any(|a| d.name.contains(a)))
    });
    for device in all {
        if device.address.port() == Some(APPS) {
            device.name = t!("Files of the apps").into();
        }
    }
}

/// Where gvfs has the documents of an iPhone's apps.
pub const APPS: u16 = 3;

/// Add what is plugged in to the places: what is open gets the name people
/// know, the rest its address for a path.
pub fn join(places: &mut Vec<Place>, devices: &[Device]) {
    for device in devices {
        let open = places
            .iter_mut()
            .find(|p| p.kind == Kind::Device && is_open(&p.path, &device.address));
        match open {
            Some(place) => place.label.clone_from(&device.name),
            None => places.push(Place {
                kind: Kind::Device,
                label: device.name.clone(),
                path: device.address.path(),
                note: String::new(),
            }),
        }
    }
}

/// Whether gvfs has `address` open at `path` (`…/gvfs/afc:host=…,port=3`).
fn is_open(path: &Path, address: &Address) -> bool {
    let (Address::Device(_), Some(name)) = (address, path.file_name().and_then(|n| n.to_str()))
    else {
        return false;
    };
    let Some((kind, values)) = name.split_once(':') else {
        return false;
    };
    let value = |key: &str| {
        let mut values = values.split(',');
        values.find_map(|v| v.strip_prefix(key)?.strip_prefix('='))
    };
    let host = value("host").and_then(super::decoded);
    let port = value("port")
        .and_then(|p| p.parse().ok())
        .filter(|p| *p > 1);
    let (scheme, wanted) = address.device_parts();
    path.parent().is_some_and(|p| p.ends_with("gvfs"))
        && kind == scheme
        && host.as_deref() == Some(&wanted)
        && port == address.port()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugged(name: &str, root: &str) -> Device {
        Device {
            name: name.into(),
            address: device(root).unwrap(),
        }
    }

    #[test]
    fn an_iphone_is_shown_once_with_its_apps() {
        let mut all = vec![
            plugged("iPhone von Mara", "afc://0000-1F/"),
            plugged("Dokumente auf iPhone von Mara", "afc://0000-1F:3/"),
            plugged("Apple iPhone", "gphoto2://Apple_iPhone_1/"),
            plugged("Canon EOS", "gphoto2://Canon_EOS/"),
        ];
        tidy(&mut all);
        let names: Vec<&str> = all.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["iPhone von Mara", "Dateien der Apps", "Canon EOS"]);
    }

    #[test]
    fn an_open_phone_keeps_its_name_and_is_not_listed_twice() {
        let open = |name: &str| Place {
            kind: Kind::Device,
            label: "0000-1F".into(),
            path: Path::new("/run/user/1000/gvfs").join(name),
            note: String::new(),
        };
        let mut places = vec![open("afc:host=0000-1F"), open("afc:host=0000-1F,port=3")];
        let devices = [
            plugged("iPhone", "afc://0000-1F/"),
            plugged("Apps", "afc://0000-1F:3/"),
            plugged("Pixel", "mtp://Google_Pixel/"),
        ];
        join(&mut places, &devices);
        let seen: Vec<(&str, bool)> = places
            .iter()
            .map(|p| (p.label.as_str(), super::super::of_path(&p.path).is_some()))
            .collect();
        assert_eq!(seen, [("iPhone", false), ("Apps", false), ("Pixel", true)]);
    }

    #[test]
    fn volumes_are_read_out_of_the_monitors_answer() {
        let volume = |name: &str, root: &str, mount: &str| {
            let ids = [("unix-device", "/dev/sdb1")];
            let ids = ids.map(|(k, v)| (k.to_owned(), v.to_owned()));
            let ids = std::collections::HashMap::from(ids);
            let no = String::new;
            let (name, root, mount) = (name.to_owned(), root.to_owned(), mount.to_owned());
            (
                no(),
                name,
                no(),
                no(),
                no(),
                root,
                true,
                false,
                no(),
                mount,
                ids,
            )
        };
        let all = zbus::zvariant::StructureBuilder::new()
            .add_field(Vec::<String>::new())
            .add_field(vec![
                volume("STICK", "", ""),
                volume("OFFEN", "", "m1"),
                volume("iPhone", "afc://1/", ""),
            ])
            .build()
            .unwrap();
        let found = volumes(&all);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].address, Address::Disk("/dev/sdb1".into()));
        assert_eq!(found[1].address.text(), "afc://1");
    }
}
