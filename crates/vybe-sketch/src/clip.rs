//! CLIP — moving pictures in a sketch: the core's seam, and the [`Slot`] a
//! frame crosses in on its way to the GPU.

use std::sync::{Arc, Mutex};

pub use vybe_core::clip::{Clip, Decoder, Frame, Pace};

/// Where a clip's newest frame waits for the GPU. The player puts, the GPU
/// takes; a frame nobody took is simply replaced (the picture is always *now*).
/// Shared by `Arc`, so a re-described recipe points at the same slot and the
/// GPU keeps the clip's texture — key = identity, for pixels that stream.
#[derive(Default)]
pub(crate) struct Slot(Mutex<Option<Frame>>);

impl Slot {
    pub(crate) fn new() -> Arc<Self> {
        Arc::default()
    }

    pub(crate) fn put(&self, frame: Frame) {
        if let Ok(mut held) = self.0.lock() {
            *held = Some(frame);
        }
    }

    pub(crate) fn take(&self) -> Option<Frame> {
        self.0.lock().ok()?.take()
    }
}
