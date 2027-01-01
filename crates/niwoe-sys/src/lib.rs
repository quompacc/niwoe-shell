//! Low-level helpers shared by several NIWOE programs. Each module is small,
//! std plus `libc`/`zeroize`; the `wl_shm` buffer helper needs the `wayland`
//! feature.

pub mod account;
#[cfg(feature = "wayland")]
pub mod activation;
pub mod atomic_file;
pub mod copy;
pub mod fido;
pub mod heap;
#[cfg(feature = "wayland")]
pub mod hidpi;
pub mod inotify;
pub mod limits;
pub mod local_time;
pub mod mounts;
#[cfg(feature = "wayland")]
pub mod mouse;
pub mod own;
pub mod page;
#[cfg(feature = "pam")]
pub mod pam;
pub mod panic_log;
pub mod password;
pub mod pipe;
pub mod regular;
pub mod rename;
pub mod resolve;
pub mod sandbox;
pub mod scrap;
pub mod screen_lock;
pub mod shm;
pub mod single_instance;
pub mod stdio;
pub mod words;
pub mod yubikey;
