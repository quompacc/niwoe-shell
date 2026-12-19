//! Shared memory of its own for a large surface, given back when it hides.
//!
//! The bar and the small popups share one `SlotPool`. A pool never shrinks:
//! every page it touched once stays resident. The full-screen surfaces
//! (wallpaper, Hub, desktop menu) take about 8 MB each at 1920×1080, so in
//! the shared pool they would keep their peak forever. Each of them gets a
//! pool here instead, sized to its buffer and dropped with it.

use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use smithay_client_toolkit::shm::Shm;
use tracing::warn;

/// How a surface waits for the compositor to let go of its buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reuse {
    /// Draw again soon: a second buffer in the same pool (double buffering).
    DoubleBuffer,
    /// Drawn rarely, like the wallpaper: a fresh pool, the old one goes.
    FreshPool,
}

/// One buffer and the pool it lives in. Field order matters: the buffer is
/// dropped before its pool.
pub(crate) struct SurfaceMemory {
    buffer: Option<Buffer>,
    pool: Option<SlotPool>,
    reuse: Reuse,
}

impl SurfaceMemory {
    pub(crate) const fn new(reuse: Reuse) -> Self {
        Self {
            buffer: None,
            pool: None,
            reuse,
        }
    }

    /// A `width`×`height` buffer to draw into, with its pixels. Reuses the
    /// current buffer while the compositor does not hold it. `None` when
    /// shared memory is not available.
    pub(crate) fn canvas(
        &mut self,
        shm: &Shm,
        width: u32,
        height: u32,
    ) -> Option<(&Buffer, &mut [u8])> {
        let stride = crate::buffer::shm_buffer_stride(width);
        for _ in 0..2 {
            if self.pool.is_none() {
                let size = crate::buffer::shm_buffer_size(width, height).max(1);
                match SlotPool::new(size, shm) {
                    Ok(pool) => self.pool = Some(pool),
                    Err(err) => {
                        warn!("shm pool of {size} bytes failed: {err}");
                        return None;
                    }
                }
            }
            let pool = self.pool.as_mut()?;
            let buffer = crate::buffer::buffer_for(pool, &mut self.buffer, width, height, stride)?;
            if buffer.canvas(pool).is_some() {
                break;
            }
            // Still held by the compositor.
            match self.reuse {
                Reuse::DoubleBuffer => self.buffer = None,
                Reuse::FreshPool => self.release(),
            }
        }
        let pool = self.pool.as_mut()?;
        let buffer = self.buffer.as_ref()?;
        let canvas = buffer.canvas(pool)?;
        Some((buffer, canvas))
    }

    /// Drop the buffer and the pool. Call after the surface committed
    /// without a buffer (or with a new one from another pool): the
    /// compositor keeps its own mapping until it releases the buffer.
    pub(crate) fn release(&mut self) {
        self.buffer = None;
        self.pool = None;
    }

    /// Bytes of shared memory held, for tests and stats.
    #[cfg(test)]
    pub(crate) fn held_bytes(&self) -> usize {
        self.pool.as_ref().map_or(0, SlotPool::len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_held_before_the_first_draw_or_after_release() {
        let mut memory = SurfaceMemory::new(Reuse::DoubleBuffer);
        assert_eq!(memory.held_bytes(), 0);
        memory.release();
        assert_eq!(memory.held_bytes(), 0);
    }

    #[test]
    fn a_full_hd_surface_is_about_eight_megabytes() {
        // What one full-screen surface keeps in the shared pool otherwise.
        assert_eq!(crate::buffer::shm_buffer_size(1920, 1080), 8_294_400);
    }
}
