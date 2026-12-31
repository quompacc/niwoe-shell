//! How a password crosses the bus to the keyring: a key agreed on by both
//! sides, done by libgcr as on the other side. Found at run time, so the
//! dialog of polkit does not hang on it.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::OnceLock;

use zeroize::Zeroizing;

type Object = *mut c_void;
type New = unsafe extern "C" fn(*const c_char) -> Object;
type Begin = unsafe extern "C" fn(Object) -> *mut c_char;
type Receive = unsafe extern "C" fn(Object, *const c_char) -> c_int;
type Seal = unsafe extern "C" fn(Object, *const c_char, isize) -> *mut c_char;
type Unref = unsafe extern "C" fn(Object);
type Free = unsafe extern "C" fn(*mut c_void);

struct Library {
    new: New,
    begin: Begin,
    receive: Receive,
    send: Seal,
    unref: Unref,
    free: Free,
}

fn library() -> Option<&'static Library> {
    static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
    LIBRARY
        .get_or_init(|| {
            // SAFETY: a system library by its versioned name; each function
            // has the type its header gives it (gcr-secret-exchange.h, GLib).
            unsafe {
                let handle = libc::dlopen(c"libgcr-4.so.4".as_ptr(), libc::RTLD_NOW);
                if handle.is_null() {
                    return None;
                }
                let find = |name: &CStr| {
                    let at = libc::dlsym(handle, name.as_ptr());
                    (!at.is_null()).then_some(at)
                };
                Some(Library {
                    new: std::mem::transmute::<Object, New>(find(c"gcr_secret_exchange_new")?),
                    begin: std::mem::transmute::<Object, Begin>(find(
                        c"gcr_secret_exchange_begin",
                    )?),
                    receive: std::mem::transmute::<Object, Receive>(find(
                        c"gcr_secret_exchange_receive",
                    )?),
                    send: std::mem::transmute::<Object, Seal>(find(c"gcr_secret_exchange_send")?),
                    unref: std::mem::transmute::<Object, Unref>(find(c"g_object_unref")?),
                    free: std::mem::transmute::<Object, Free>(find(c"g_free")?),
                })
            }
        })
        .as_ref()
}

pub struct Exchange {
    object: Object,
    library: &'static Library,
}

// SAFETY: the object belongs to this value alone and is not bound to a
// thread; it is only used behind a lock.
unsafe impl Send for Exchange {}

impl Exchange {
    pub fn new() -> Option<Exchange> {
        let library = library()?;
        // SAFETY: NULL asks for the usual protocol.
        let object = unsafe { (library.new)(std::ptr::null()) };
        (!object.is_null()).then_some(Exchange { object, library })
    }

    /// The first word, before anything was heard.
    pub fn begin(&self) -> String {
        // SAFETY: a live object; the text is ours to free.
        unsafe { self.taken((self.library.begin)(self.object)) }
    }

    /// Whether what the other side said makes sense.
    pub fn receive(&self, said: &str) -> bool {
        let Ok(said) = CString::new(said) else {
            return false;
        };
        // SAFETY: a live object and a text that ends.
        unsafe { (self.library.receive)(self.object, said.as_ptr()) != 0 }
    }

    /// The answer, with a password sealed for the other side. Only after
    /// [`Self::receive`].
    pub fn send(&self, password: Option<&str>) -> String {
        let bytes = password.map(|word| Zeroizing::new(word.as_bytes().to_vec()));
        let (at, len) = bytes.as_ref().map_or((std::ptr::null(), 0), |b| {
            (b.as_ptr().cast(), b.len() as isize)
        });
        // SAFETY: a live object; `at` holds `len` bytes, or is NULL for none.
        unsafe { self.taken((self.library.send)(self.object, at, len)) }
    }

    /// # Safety
    /// `text` is NULL or a text from GLib nobody else frees.
    unsafe fn taken(&self, text: *mut c_char) -> String {
        if text.is_null() {
            return String::new();
        }
        let copy = CStr::from_ptr(text).to_string_lossy().into_owned();
        (self.library.free)(text.cast());
        copy
    }
}

impl Drop for Exchange {
    fn drop(&mut self) {
        // SAFETY: the one reference this value holds.
        unsafe { (self.library.unref)(self.object) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The other side as the keyring has it.
    #[test]
    fn a_password_arrives_as_it_was_typed() {
        let (Some(here), Some(there)) = (Exchange::new(), Exchange::new()) else {
            return; // no libgcr on this machine
        };
        assert!(there.receive(&here.begin()));
        assert!(here.receive(&there.send(None)));
        let sealed = here.send(Some("Blauer Fjord ä"));
        assert!(!sealed.contains("Fjord"));
        assert!(there.receive(&sealed));
        // SAFETY: a live object; the text stays its own.
        let got = unsafe {
            let name = c"gcr_secret_exchange_get_secret".as_ptr();
            let get: unsafe extern "C" fn(Object, *mut usize) -> *const c_char =
                std::mem::transmute(libc::dlsym(
                    libc::dlopen(c"libgcr-4.so.4".as_ptr(), libc::RTLD_NOW),
                    name,
                ));
            CStr::from_ptr(get(there.object, std::ptr::null_mut()))
        };
        assert_eq!(got.to_str(), Ok("Blauer Fjord ä"));
        assert!(!here.receive("Unsinn"));
    }
}
