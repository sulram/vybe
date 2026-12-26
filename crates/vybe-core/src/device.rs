//! Device bring-up: one adapter, one device, one queue.

/// Asks for the high-performance adapter and a device on it. `surface`: the
/// swapchain the adapter must be able to present to; `None` when the frames
/// never reach a screen (headless).
///
/// Panics when the machine has no adapter or the device is refused: nothing
/// built on the core can draw without one.
pub async fn request(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })
        .await
        .expect("no compatible GPU adapter");
    // The default limits run anywhere; only how large a buffer may be follows the
    // machine, since what fills one (millions of particles) asks for all it has.
    let machine = adapter.limits();
    let required_limits = wgpu::Limits {
        max_buffer_size: machine.max_buffer_size,
        max_storage_buffer_binding_size: machine.max_storage_buffer_binding_size,
        ..Default::default()
    };
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("vybe device"),
            required_features: wgpu::Features::empty(),
            required_limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::default(),
            trace: wgpu::Trace::Off,
        })
        .await
        .expect("failed to request device");
    (adapter, device, queue)
}
