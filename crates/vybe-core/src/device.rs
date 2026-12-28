//! Device bring-up: one adapter, one device, one queue.
//!
//! It opens on any machine wgpu runs on, down to WebGL2 in a browser: the
//! device has wgpu's default limits, and less only where the machine has less.
//! What a program draws with passes holds everywhere if its shaders do (feature
//! `floor`); compute is asked about with [`computes`].

use std::fmt;

/// Why there is no device to draw with.
#[derive(Clone, Debug)]
pub enum Error {
    /// The machine has no GPU that serves, or none that can present to the
    /// surface.
    Adapter(wgpu::RequestAdapterError),
    /// The GPU is there and refused a device.
    Device(wgpu::RequestDeviceError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Adapter(e) => write!(f, "no compatible GPU: {e}"),
            Error::Device(e) => write!(f, "the GPU refused a device: {e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            // Its own words are above: what is told next is what caused it.
            Error::Adapter(e) => e.source(),
            Error::Device(e) => e.source(),
        }
    }
}

/// [`try_request`] for a program that has nothing to do without a GPU.
///
/// Panics when the machine has no adapter or the device is refused.
pub async fn request(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    match try_request(instance, surface).await {
        Ok(gpu) => gpu,
        Err(e) => panic!("{e}"),
    }
}

/// Asks for the high-performance adapter and a device on it. `surface`: the
/// swapchain the adapter must be able to present to; `None` when the frames
/// never reach a screen (headless).
///
/// A program that brings its own adapter calls [`open`].
pub async fn try_request(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), Error> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })
        .await
        .map_err(Error::Adapter)?;
    // How large a buffer and a texture may be follows the machine: millions of
    // particles fill the one, and a window over a wall of screens is wider than
    // the default of the other.
    let machine = adapter.limits();
    let most = wgpu::Limits {
        max_texture_dimension_2d: machine.max_texture_dimension_2d,
        max_buffer_size: machine.max_buffer_size,
        max_storage_buffer_binding_size: machine.max_storage_buffer_binding_size,
        ..Default::default()
    };
    let (device, queue) = open(&adapter, most).await?;
    Ok((adapter, device, queue))
}

/// A device on an adapter the caller chose, with the limits `most`, and less
/// where the machine has less.
///
/// With `wgpu::Limits::downlevel_webgl2_defaults()` it is held to what a
/// browser on WebGL2 has, on any machine: a program is tried there without one.
pub async fn open(
    adapter: &wgpu::Adapter,
    most: wgpu::Limits,
) -> Result<(wgpu::Device, wgpu::Queue), Error> {
    adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("vybe device"),
            required_features: wgpu::Features::empty(),
            required_limits: most.or_worse_values_from(&adapter.limits()),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::default(),
            trace: wgpu::Trace::Off,
        })
        .await
        .map_err(Error::Device)
}

/// Whether the device runs compute shaders. One on WebGL2 draws and runs none.
pub fn computes(device: &wgpu::Device) -> bool {
    device.limits().max_compute_workgroups_per_dimension > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_at_the_floor_only_draws() {
        let instance = wgpu::Instance::default();
        let Ok((adapter, device, _)) = pollster::block_on(try_request(&instance, None)) else {
            eprintln!("no GPU here: not checked");
            return;
        };
        assert_eq!(
            computes(&device),
            adapter.limits().max_compute_workgroups_per_dimension > 0
        );
        let floor = wgpu::Limits::downlevel_webgl2_defaults();
        let (device, _) = pollster::block_on(open(&adapter, floor)).expect("the least there is");
        assert!(!computes(&device));
    }
}
