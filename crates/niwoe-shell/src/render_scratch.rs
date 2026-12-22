//! Scratch memory for drawing, reused from frame to frame.
//!
//! Frames used to allocate their intermediate buffers anew: a full-screen
//! buffer for the Hub and settings, a card buffer per popup, a pixmap per
//! view. The guards here hand out memory from a small per-thread pool and
//! give it back when dropped, so once the sizes are known a frame allocates
//! nothing. The shell draws on one thread.

use std::cell::RefCell;
use std::ops::{Deref, DerefMut};

use tiny_skia::Pixmap;

/// Buffers kept per kind; more are dropped instead of hoarded.
const POOL_LIMIT: usize = 4;

thread_local! {
    static BYTES: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    static PIXMAPS: RefCell<Vec<Pixmap>> = const { RefCell::new(Vec::new()) };
}

/// Buffers up to this size stay pooled when a large surface hides: the bar
/// and the small popups keep drawing without allocating.
const KEEP_BYTES: usize = 1024 * 1024;

/// Drop the pooled memory of the large surfaces (Hub, settings) and give
/// freed heap back to the system. Call when such a surface hides, never
/// per frame: the next open allocates its buffers once again.
pub(crate) fn release_large() {
    BYTES.with(|pool| pool.borrow_mut().retain(|b| b.capacity() <= KEEP_BYTES));
    PIXMAPS.with(|pool| pool.borrow_mut().retain(|p| p.data().len() <= KEEP_BYTES));
    trim_heap();
}

/// Hand free heap pages back to the system, see [`niwoe_sys::heap`].
pub(crate) fn trim_heap() {
    niwoe_sys::heap::trim();
}

/// A zeroed byte buffer that returns to the pool when dropped.
pub(crate) struct Bytes(Vec<u8>);

/// A zeroed canvas for a logical `width`×`height` at the current scale.
pub(crate) fn canvas(width: u32, height: u32) -> Bytes {
    bytes(niwoe_ui::scale::canvas_bytes(width, height))
}

/// `len` zero bytes, reusing the smallest pooled buffer that fits.
fn bytes(len: usize) -> Bytes {
    let mut buffer = BYTES.with(|pool| {
        let mut pool = pool.borrow_mut();
        let fit = pool
            .iter()
            .enumerate()
            .filter(|(_, b)| b.capacity() >= len)
            .min_by_key(|(_, b)| b.capacity())
            .map(|(i, _)| i);
        match fit {
            Some(i) => pool.swap_remove(i),
            None => pool.pop().unwrap_or_default(),
        }
    });
    buffer.clear();
    buffer.resize(len, 0);
    Bytes(buffer)
}

impl Deref for Bytes {
    type Target = Vec<u8>;
    fn deref(&self) -> &Vec<u8> {
        &self.0
    }
}

impl DerefMut for Bytes {
    fn deref_mut(&mut self) -> &mut Vec<u8> {
        &mut self.0
    }
}

impl Drop for Bytes {
    fn drop(&mut self) {
        let buffer = std::mem::take(&mut self.0);
        BYTES.with(|pool| {
            let mut pool = pool.borrow_mut();
            if pool.len() < POOL_LIMIT {
                pool.push(buffer);
            }
        });
    }
}

/// A transparent pixmap that returns to the pool when dropped.
pub(crate) struct ScratchPixmap(Option<Pixmap>);

/// A cleared pixmap for a logical `width`×`height` at the current scale,
/// reused when one of that size is pooled.
pub(crate) fn pixmap(width: u32, height: u32) -> Option<ScratchPixmap> {
    let (width, height) = (niwoe_ui::scale::len(width), niwoe_ui::scale::len(height));
    let pooled = PIXMAPS.with(|pool| {
        let mut pool = pool.borrow_mut();
        let found = pool
            .iter()
            .position(|p| p.width() == width && p.height() == height);
        found.map(|i| pool.swap_remove(i))
    });
    let pixmap = match pooled {
        Some(mut pixmap) => {
            pixmap.fill(tiny_skia::Color::TRANSPARENT);
            pixmap
        }
        None => Pixmap::new(width, height)?,
    };
    Some(ScratchPixmap(Some(pixmap)))
}

impl Deref for ScratchPixmap {
    type Target = Pixmap;
    fn deref(&self) -> &Pixmap {
        self.0.as_ref().expect("pixmap present until drop")
    }
}

impl DerefMut for ScratchPixmap {
    fn deref_mut(&mut self) -> &mut Pixmap {
        self.0.as_mut().expect("pixmap present until drop")
    }
}

impl Drop for ScratchPixmap {
    fn drop(&mut self) {
        let Some(pixmap) = self.0.take() else {
            return;
        };
        PIXMAPS.with(|pool| {
            let mut pool = pool.borrow_mut();
            if pool.len() >= POOL_LIMIT {
                pool.remove(0);
            }
            pool.push(pixmap);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_returned_buffer_is_reused_and_zeroed() {
        let first = {
            let mut buffer = bytes(64);
            buffer[0] = 7;
            buffer.as_ptr()
        };
        let again = bytes(32);
        assert_eq!(again.as_ptr(), first);
        assert!(again.iter().all(|&b| b == 0));
        assert_eq!(again.len(), 32);
    }

    #[test]
    fn releasing_keeps_small_buffers_and_drops_large_ones() {
        let (small, large) = {
            let small = bytes(64);
            let large = bytes(KEEP_BYTES + 1);
            (small.as_ptr(), large.as_ptr())
        };
        drop(pixmap(800, 600));
        drop(pixmap(16, 16));
        release_large();
        let pooled: Vec<*const u8> =
            BYTES.with(|pool| pool.borrow().iter().map(|b| b.as_ptr()).collect());
        assert!(pooled.contains(&small));
        assert!(!pooled.contains(&large));
        let sizes: Vec<u32> =
            PIXMAPS.with(|pool| pool.borrow().iter().map(Pixmap::width).collect());
        assert!(sizes.contains(&16));
        assert!(!sizes.contains(&800));
    }

    #[test]
    fn a_returned_pixmap_comes_back_cleared() {
        let first = {
            let mut p = pixmap(4, 4).unwrap();
            p.fill(tiny_skia::Color::WHITE);
            p.data().as_ptr()
        };
        let again = pixmap(4, 4).unwrap();
        assert_eq!(again.data().as_ptr(), first);
        assert!(again.data().iter().all(|&b| b == 0));
    }
}
