//! The key as a USB device, through the kernel's own files. It types as a
//! keyboard; that part is taken from the keyboard driver while it is asked
//! and given back after. Signing in to web sites goes through another part
//! of the key, which is left alone.

use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use crate::error::ChallengeResponseError as Error;
use crate::talk::{Report, Reports};
use crate::Result;

const YUBICO: &str = "1050";
const DEVICES: &str = "/sys/bus/usb/devices";

/// Where a key is plugged in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    file: PathBuf,
    /// The part of it that is a keyboard.
    part: u16,
}

pub fn plugged_in() -> io::Result<Vec<(Place, Option<String>)>> {
    keys_in(Path::new(DEVICES))
}

fn keys_in(devices: &Path) -> io::Result<Vec<(Place, Option<String>)>> {
    let entries = match fs::read_dir(devices) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut all = Vec::new();
    for dir in entries.flatten().map(|e| e.path()) {
        let said = |name: &str| fs::read_to_string(dir.join(name)).map(|s| s.trim().to_owned());
        if said("idVendor").ok().as_deref() != Some(YUBICO) {
            continue;
        }
        let number = |name: &str| said(name).ok()?.parse::<u32>().ok();
        let (Some(bus), Some(device)) = (number("busnum"), number("devnum")) else {
            continue;
        };
        if let Some(part) = keyboard(&dir) {
            let file = format!("/dev/bus/usb/{bus:03}/{device:03}").into();
            all.push((Place { file, part }, said("product").ok()));
        }
    }
    all.sort_by(|a, b| a.0.file.cmp(&b.0.file));
    Ok(all)
}

/// The number of the part that is a keyboard. A key can have it turned off.
fn keyboard(device: &Path) -> Option<u16> {
    fs::read_dir(device).ok()?.flatten().find_map(|e| {
        let said = |name: &str| fs::read_to_string(e.path().join(name)).ok();
        let is = |name: &str, what: &str| said(name).is_some_and(|s| s.trim() == what);
        let number = said("bInterfaceNumber")?;
        (is("bInterfaceClass", "03") && is("bInterfaceProtocol", "01"))
            .then(|| u16::from_str_radix(number.trim(), 16).ok())?
    })
}

// linux/usbdevice_fs.h

#[repr(C)]
struct Control {
    request_type: u8,
    request: u8,
    value: u16,
    index: u16,
    length: u16,
    timeout: u32,
    data: *mut libc::c_void,
}

#[repr(C)]
struct Claim {
    part: libc::c_uint,
    flags: libc::c_uint,
    driver: [u8; 256],
}

#[repr(C)]
struct Pass {
    part: libc::c_int,
    code: libc::c_int,
    data: *mut libc::c_void,
}

const fn code(direction: u64, number: u64, size: usize) -> u64 {
    direction << 30 | (size as u64) << 16 | (b'U' as u64) << 8 | number
}
const CONTROL: u64 = code(3, 0, size_of::<Control>());
const RELEASE: u64 = code(2, 16, size_of::<libc::c_uint>());
const PASS: u64 = code(3, 18, size_of::<Pass>());
const CLAIM: u64 = code(2, 27, size_of::<Claim>());
const CONNECT: u64 = code(0, 23, 0);
/// Take it only from the driver named.
const FROM_DRIVER: libc::c_uint = 1;

/// HID: a feature report of the part, there and back.
const TO_PART: u8 = 0x21;
const FROM_PART: u8 = 0xa1;
const SET_REPORT: u8 = 9;
const GET_REPORT: u8 = 1;
const FEATURE: u16 = 3 << 8;
const TIMEOUT_MS: u32 = 2000;

/// A key in use. The keyboard driver has it back when this is dropped.
pub struct Key {
    file: File,
    part: u16,
}

impl Key {
    pub fn open(place: &Place) -> Result<Key> {
        let file = File::options().read(true).write(true).open(&place.file);
        let file = file.map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => Error::DeviceNotFound,
            _ => Error::Busy(e),
        })?;
        let mut claim = Claim {
            part: place.part.into(),
            flags: FROM_DRIVER,
            driver: [0; 256],
        };
        claim.driver[..6].copy_from_slice(b"usbhid");
        // SAFETY: the struct is the kernel's usbdevfs_disconnect_claim.
        let done = unsafe { libc::ioctl(file.as_raw_fd(), CLAIM as _, &mut claim) };
        if done < 0 {
            return Err(Error::Busy(io::Error::last_os_error()));
        }
        let part = place.part;
        Ok(Key { file, part })
    }

    fn report(&mut self, request_type: u8, request: u8, report: &mut Report) -> Result<()> {
        let mut control = Control {
            request_type,
            request,
            value: FEATURE,
            index: self.part,
            length: report.len() as u16,
            timeout: TIMEOUT_MS,
            data: report.as_mut_ptr().cast(),
        };
        // SAFETY: the struct is the kernel's usbdevfs_ctrltransfer, and
        // `data` holds `length` bytes for as long as the call takes.
        let moved = unsafe { libc::ioctl(self.file.as_raw_fd(), CONTROL as _, &mut control) };
        match moved {
            8 => Ok(()),
            n if n >= 0 => Err(Error::Broken),
            _ => {
                let e = io::Error::last_os_error();
                match e.raw_os_error() {
                    Some(libc::ENODEV) => Err(Error::DeviceNotFound),
                    _ => Err(Error::Io(e)),
                }
            }
        }
    }
}

impl Reports for Key {
    fn read(&mut self) -> Result<Report> {
        let mut report = [0; 8];
        self.report(FROM_PART, GET_REPORT, &mut report)?;
        Ok(report)
    }

    fn write(&mut self, report: &Report) -> Result<()> {
        let mut report = *report;
        self.report(TO_PART, SET_REPORT, &mut report)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        let mut part = libc::c_uint::from(self.part);
        let mut connect = Pass {
            part: self.part.into(),
            code: CONNECT as libc::c_int,
            data: std::ptr::null_mut(),
        };
        // SAFETY: the kernel reads one number, and usbdevfs_ioctl whose
        // data the request does not use.
        unsafe {
            libc::ioctl(self.file.as_raw_fd(), RELEASE as _, &mut part);
            libc::ioctl(self.file.as_raw_fd(), PASS as _, &mut connect);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_the_kernels() {
        // Printed from linux/usbdevice_fs.h on x86-64.
        assert_eq!(CONTROL, 0xc018_5500);
        assert_eq!(RELEASE, 0x8004_5510);
        assert_eq!(PASS, 0xc010_5512);
        assert_eq!(CLAIM, 0x8108_551b);
        assert_eq!(CONNECT, 0x5517);
    }

    #[test]
    fn only_a_yubikey_that_types_is_found() {
        let root = std::env::temp_dir().join(format!("niwoe-usb-{}", std::process::id()));
        let put = |path: &str, text: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("{text}\n")).unwrap();
        };
        for (dir, vendor, protocol) in [
            ("1-1", "1050", "01"),
            ("1-2", "046d", "01"),
            ("1-3", "1050", "00"),
        ] {
            put(&format!("{dir}/idVendor"), vendor);
            put(&format!("{dir}/busnum"), "1");
            put(&format!("{dir}/devnum"), "12");
            put(&format!("{dir}/product"), "Key");
            put(&format!("{dir}/x:1.0/bInterfaceNumber"), "0a");
            put(&format!("{dir}/x:1.0/bInterfaceClass"), "03");
            put(&format!("{dir}/x:1.0/bInterfaceProtocol"), protocol);
        }
        let found = keys_in(&root);
        fs::remove_dir_all(&root).unwrap();
        let place = Place {
            file: "/dev/bus/usb/001/012".into(),
            part: 10,
        };
        assert_eq!(found.unwrap(), [(place, Some("Key".to_owned()))]);
        assert!(keys_in(&root).unwrap().is_empty());
    }
}
