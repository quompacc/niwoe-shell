//! Drives that are plugged in, over udisks2 as the user: mounting, an
//! encrypted one after its passphrase, and letting go of it so it can be
//! pulled out.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tokio::sync::oneshot;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use super::gvfs::{Ask, Asker};

const UDISKS: &str = "org.freedesktop.UDisks2";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const FILES: &str = "org.freedesktop.UDisks2.Filesystem";
const LOCK: &str = "org.freedesktop.UDisks2.Encrypted";
const DRIVE: &str = "org.freedesktop.UDisks2.Drive";

type Options = HashMap<&'static str, Value<'static>>;

async fn call<B, R>(
    bus: &zbus::Connection,
    path: &str,
    face: &str,
    method: &str,
    body: &B,
) -> zbus::Result<R>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
    R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
{
    let answer = bus
        .call_method(Some(UDISKS), path, Some(face), method, body)
        .await?;
    answer.body().deserialize()
}

async fn property<T: TryFrom<OwnedValue>>(
    bus: &zbus::Connection,
    path: &str,
    face: &str,
    name: &str,
) -> Option<T> {
    let of = "org.freedesktop.DBus.Properties";
    let value: OwnedValue = call(bus, path, of, "Get", &(face, name)).await.ok()?;
    T::try_from(value).ok()
}

/// The object of the device node `node`.
async fn block(bus: &zbus::Connection, node: &Path) -> zbus::Result<OwnedObjectPath> {
    let what = HashMap::from([("path", Value::from(node.to_string_lossy().into_owned()))]);
    let manager = "/org/freedesktop/UDisks2/Manager";
    let face = "org.freedesktop.UDisks2.Manager";
    let all: Vec<OwnedObjectPath> =
        call(bus, manager, face, "ResolveDevice", &(what, Options::new())).await?;
    let gone = || zbus::Error::Failure(niwoe_i18n::t!("The drive is no longer there.").into());
    all.into_iter().next().ok_or_else(gone)
}

/// Mount the drive at `node`; where it is then. `None`: the user gave up.
pub async fn open(node: &Path, ask: &Asker) -> zbus::Result<Option<PathBuf>> {
    let bus = zbus::Connection::system().await?;
    let mut at = block(&bus, node).await?;
    let usage: Option<String> = property(&bus, &at, BLOCK, "IdUsage").await;
    if usage.as_deref() == Some("crypto") {
        match unlock(&bus, &at, ask).await? {
            Some(clear) => at = clear,
            None => return Ok(None),
        }
    }
    let folder: String = call(&bus, &at, FILES, "Mount", &(Options::new(),)).await?;
    Ok(Some(folder.into()))
}

async fn unlock(
    bus: &zbus::Connection,
    at: &OwnedObjectPath,
    ask: &Asker,
) -> zbus::Result<Option<OwnedObjectPath>> {
    let clear: Option<OwnedObjectPath> = property(bus, at, LOCK, "CleartextDevice").await;
    if let Some(clear) = clear.filter(|c| c.as_str() != "/") {
        return Ok(Some(clear));
    }
    let mut wrong = false;
    loop {
        let (reply, answer) = oneshot::channel();
        ask(Ask::Unlock { wrong, reply });
        let Some(word) = answer.await.ok().flatten() else {
            return Ok(None);
        };
        let done = call(bus, at, LOCK, "Unlock", &(word.0, Options::new())).await;
        match done {
            Ok(clear) => return Ok(Some(clear)),
            // udisks has one word for every failure of the passphrase.
            Err(zbus::Error::MethodError(name, _, _)) if name.ends_with("Error.Failed") => {
                wrong = true;
            }
            Err(e) => return Err(e),
        }
    }
}

/// Unmount what is at `folder`, lock it again and switch the drive off if
/// it can be pulled out.
pub async fn eject(node: &Path) -> zbus::Result<()> {
    let bus = zbus::Connection::system().await?;
    let at = block(&bus, node).await?;
    let none = || (Options::new(),);
    call::<_, ()>(&bus, &at, FILES, "Unmount", &none()).await?;
    let mut raw = at.clone();
    let crypto: Option<OwnedObjectPath> = property(&bus, &at, BLOCK, "CryptoBackingDevice").await;
    if let Some(behind) = crypto.filter(|c| c.as_str() != "/") {
        call::<_, ()>(&bus, &behind, LOCK, "Lock", &none()).await?;
        raw = behind;
    }
    let drive: Option<OwnedObjectPath> = property(&bus, &raw, BLOCK, "Drive").await;
    let Some(drive) = drive.filter(|d| d.as_str() != "/") else {
        return Ok(());
    };
    let is = |name| property::<bool>(&bus, &drive, DRIVE, name);
    if is("Ejectable").await == Some(true) {
        call::<_, ()>(&bus, &drive, DRIVE, "Eject", &none()).await?;
    }
    if is("CanPowerOff").await == Some(true) && is("Removable").await == Some(true) {
        // Another partition of it may still be open: then it stays on.
        if let Err(e) = call::<_, ()>(&bus, &drive, DRIVE, "PowerOff", &none()).await {
            tracing::info!("not switched off: {e}");
        }
    }
    Ok(())
}

/// The device node mounted at `folder`, out of `/proc/self/mountinfo`.
pub fn node_of(folder: &Path, mountinfo: &str) -> Option<PathBuf> {
    let wanted = folder.to_str()?;
    mountinfo.lines().rev().find_map(|line| {
        let (mount, system) = line.split_once(" - ")?;
        let point = mount.split(' ').nth(4)?.replace("\\040", " ");
        (point == wanted).then(|| system.split(' ').nth(1).map(PathBuf::from))?
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drive_behind_a_folder_is_found_in_the_mount_table() {
        let info = "36 25 8:17 / /run/media/mara/MEIN\\040STICK rw shared:1 - vfat /dev/sdb1 rw\n\
                    38 25 0:34 / /home rw - ext4 /dev/sda2 rw\n";
        let at = |folder: &str| node_of(Path::new(folder), info);
        assert_eq!(at("/run/media/mara/MEIN STICK"), Some("/dev/sdb1".into()));
        assert_eq!(at("/run/media/mara"), None);
    }
}
