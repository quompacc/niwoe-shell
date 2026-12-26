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

/// An iPhone is shown as its photos and the files of its apps. What gvfs
/// tells is not enough for that: its phone monitor names only the apps, and
/// nothing at all when "Trust" came after plugging in. Its camera monitor
/// always knows the phone, but stays empty. Both name the phone's number, and
/// with that gvfs opens either place.
fn tidy(all: &mut Vec<Device>) {
    let mut phones: Vec<(String, String)> = Vec::new();
    all.retain(|device| {
        let Some(number) = apple(device) else {
            return true;
        };
        if !phones.iter().any(|(known, _)| *known == number) {
            let kinds = ["iPad", "iPod"];
            let kind = kinds.into_iter().find(|kind| device.name.contains(kind));
            phones.push((number, kind.unwrap_or("iPhone").to_owned()));
        }
        false
    });
    let places = phones.into_iter().flat_map(|(number, name)| {
        let photos = Address::Device(format!("afc://{number}"));
        let apps = Address::Device(format!("afc://{number}:{APPS}"));
        let named = |name, address| Device { name, address };
        [
            named(name, photos),
            named(t!("Files of the apps").into(), apps),
        ]
    });
    let places: Vec<Device> = places.collect();
    all.splice(0..0, places);
}

/// The number by which gvfs opens an Apple device: the host of its address,
/// or the end of the camera's (`Apple_Inc._iPhone_<serial>`). Newer ones have
/// a line after the eighth digit that USB leaves out.
fn apple(device: &Device) -> Option<String> {
    let (scheme, host) = device.address.device_parts();
    number(scheme, host)
}

fn number(scheme: &str, host: String) -> Option<String> {
    if scheme == "afc" {
        return Some(host);
    }
    let serial = host.strip_prefix("Apple").filter(|_| scheme == "gphoto2")?;
    let (_, serial) = serial.rsplit_once('_')?;
    let hex = serial.bytes().all(|b| b.is_ascii_hexdigit());
    match serial.len() {
        24 if hex => Some(format!("{}-{}", &serial[..8], &serial[8..])),
        40 if hex => Some(serial.to_owned()),
        _ => None,
    }
}

/// Where gvfs has the documents of an iPhone's apps.
pub const APPS: u16 = 3;

/// Add what is plugged in to the places: what is open gets the name people
/// know, the rest its address for a path. The empty camera of an iPhone goes,
/// also when it is open.
pub fn join(places: &mut Vec<Place>, devices: &[Device]) {
    let phones: Vec<String> = devices.iter().filter_map(apple).collect();
    places.retain(|place| {
        let camera = opened(&place.path).filter(|(scheme, ..)| *scheme == "gphoto2");
        let phone = camera.and_then(|(scheme, host, _)| number(scheme, host));
        !phone.is_some_and(|phone| phones.contains(&phone))
    });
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

/// Scheme, host and port of what gvfs has open at `path`
/// (`…/gvfs/afc:host=…,port=3`).
fn opened(path: &Path) -> Option<(&str, String, Option<u16>)> {
    let (scheme, values) = path.file_name()?.to_str()?.split_once(':')?;
    let value = |key: &str| {
        let mut values = values.split(',');
        values.find_map(|v| v.strip_prefix(key)?.strip_prefix('='))
    };
    let host = value("host").and_then(super::decoded)?;
    let port = value("port").and_then(|p| p.parse().ok());
    let below = path.parent().is_some_and(|p| p.ends_with("gvfs"));
    below.then_some((scheme, host, port.filter(|p| *p > 1)))
}

fn is_open(path: &Path, address: &Address) -> bool {
    let (scheme, host) = address.device_parts();
    matches!(address, Address::Device(_)) && opened(path) == Some((scheme, host, address.port()))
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

    fn seen(told: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut all: Vec<Device> = told.iter().map(|(n, root)| plugged(n, root)).collect();
        tidy(&mut all);
        let all = all.into_iter().map(|d| (d.name, d.address.text()));
        all.collect()
    }

    #[test]
    fn an_iphone_is_its_photos_and_its_apps_whatever_gvfs_tells() {
        let camera = (
            "iPhone",
            "gphoto2://Apple_Inc._iPhone_0000814000112233445566AA/",
        );
        let id = "00008140-00112233445566AA";
        let (apps, photos) = (format!("afc://{id}:3/"), format!("afc://{id}/"));
        let apps = ("Dokumente auf iPhone von Mara", apps.as_str());
        let photos = ("iPhone von Mara", photos.as_str());
        let wanted = [
            ("iPhone".to_owned(), format!("afc://{id}")),
            ("Dateien der Apps".to_owned(), format!("afc://{id}:3")),
        ];
        // "Trust" came late, gvfs of today, gvfs of before, no camera.
        for told in [
            &[camera][..],
            &[apps, camera],
            &[photos, apps, camera],
            &[apps],
        ] {
            assert_eq!(seen(told), wanted, "{told:?}");
        }
    }

    #[test]
    fn two_apple_devices_and_a_camera_stay_apart() {
        let old = "0123456789abcdef0123456789abcdef01234567";
        let ipad = format!("gphoto2://Apple_Inc._iPad_{old}/");
        let all = seen(&[
            ("Canon EOS", "gphoto2://Canon_EOS_0000814000112233445566AA/"),
            ("iPad", &ipad),
            ("Dokumente auf Mara", "afc://0000-1F:3/"),
            ("Apple", "gphoto2://Apple_QuickTake/"),
        ]);
        let all: Vec<(&str, &str)> = all.iter().map(|(n, a)| (&**n, &**a)).collect();
        assert_eq!(
            all,
            [
                ("iPad", &*format!("afc://{old}")),
                ("Dateien der Apps", &format!("afc://{old}:3")),
                ("iPhone", "afc://0000-1F"),
                ("Dateien der Apps", "afc://0000-1F:3"),
                ("Canon EOS", "gphoto2://Canon_EOS_0000814000112233445566AA"),
                ("Apple", "gphoto2://Apple_QuickTake"),
            ]
        );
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
    fn the_open_camera_of_an_iphone_is_no_second_iphone() {
        let open = |name: &str| Place {
            kind: Kind::Device,
            label: name.into(),
            path: Path::new("/run/user/1000/gvfs").join(name),
            note: String::new(),
        };
        let id = "00008140-00112233445566AA";
        let mut places = vec![
            open(&format!("afc:host={id}")),
            open(&format!("afc:host={id},port=3")),
            open("gphoto2:host=Apple_Inc._iPhone_0000814000112233445566AA"),
            open("gphoto2:host=Canon_EOS"),
        ];
        let mut devices = vec![plugged(
            "iPhone",
            "gphoto2://Apple_Inc._iPhone_0000814000112233445566AA/",
        )];
        tidy(&mut devices);
        join(&mut places, &devices);
        let labels: Vec<&str> = places.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(
            labels,
            ["iPhone", "Dateien der Apps", "gphoto2:host=Canon_EOS"]
        );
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
