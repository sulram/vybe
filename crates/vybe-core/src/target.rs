//! Textures to render into, and the frame a headless render reads back.

/// A 2D texture a pass renders into and a later pass samples, as its view.
pub fn sampled(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    label: &str,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// A frame with no screen behind it: render into [`Capture::view`], queue
/// [`Capture::copy`] in the same encoder, submit, then [`Capture::read`] the
/// pixels, or [`Capture::read_then`] in a browser. The core stops at the pixels; writing a file is the caller's.
pub struct Capture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    readback: wgpu::Buffer,
    size: [u32; 2],
    /// Row stride of the readback buffer (wgpu aligns copies to 256 bytes).
    stride: u32,
}

impl Capture {
    /// 8-bit sRGB: what a PNG holds.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

    pub fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("headless frame"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let stride = (4 * width).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("headless readback"),
            size: u64::from(stride) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            texture,
            readback,
            size: [width, height],
            stride,
        }
    }

    /// The frame to render into.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// Width and height, in pixels.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Queues the copy of the frame into the readback buffer. Call it after
    /// the passes that draw the frame, in the encoder that holds them.
    pub fn copy(&self, encoder: &mut wgpu::CommandEncoder) {
        let [width, height] = self.size;
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.stride),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Waits for the submitted copy and returns the frame as tightly packed
    /// RGBA rows, top row first. A browser forbids to wait: see
    /// [`read_then`](Self::read_then).
    pub fn read(&self, device: &wgpu::Device) -> Vec<u8> {
        let slice = self.readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |result| {
            result.expect("failed to map the readback buffer");
        });
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .expect("device lost while reading a frame back");
        unpack(&self.readback, self.size[0], self.stride)
    }

    /// Gives `then` what [`read`](Self::read) returns, once the submitted copy is
    /// there, and waits for nothing: the way in a browser. It comes with the work
    /// the program goes on to submit, so draw on until it does. One frame at a time:
    /// the next [`copy`](Self::copy) comes after `then`, or on another `Capture`.
    pub fn read_then(
        &self,
        then: impl FnOnce(Result<Vec<u8>, wgpu::BufferAsyncError>) + wgpu::WasmNotSend + 'static,
    ) {
        let (readback, width, stride) = (self.readback.clone(), self.size[0], self.stride);
        let mapped = move |result: Result<(), wgpu::BufferAsyncError>| {
            then(result.map(|()| unpack(&readback, width, stride)));
        };
        (self.readback.slice(..)).map_async(wgpu::MapMode::Read, mapped);
    }
}

/// The rows of a mapped buffer with nothing between them. It is unmapped.
fn unpack(readback: &wgpu::Buffer, width: u32, stride: u32) -> Vec<u8> {
    let rgba = {
        let mapped = readback
            .slice(..)
            .get_mapped_range()
            .expect("readback buffer is not mapped");
        mapped
            .chunks_exact(stride as usize)
            .flat_map(|row| &row[..4 * width as usize])
            .copied()
            .collect()
    };
    readback.unmap();
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_read_later_is_the_frame_read_at_once() {
        let instance = wgpu::Instance::default();
        let Ok((_, device, queue)) =
            pollster::block_on(crate::device::try_request(&instance, None))
        else {
            eprintln!("no GPU here: not checked");
            return;
        };
        // A width whose rows the buffer pads.
        let capture = Capture::new(&device, 3, 2);
        let mut encoder = device.create_command_encoder(&Default::default());
        let load = wgpu::LoadOp::Clear(wgpu::Color::RED);
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: capture.view(),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        capture.copy(&mut encoder);
        queue.submit([encoder.finish()]);
        let (says, hears) = std::sync::mpsc::channel();
        capture.read_then(move |pixels| says.send(pixels.unwrap()).unwrap());
        let wait = wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        };
        device.poll(wait).unwrap();
        let later = hears.recv().unwrap();
        assert_eq!(later, [255, 0, 0, 255].repeat(3 * 2));
        // It is unmapped, and serves again.
        assert_eq!(later, capture.read(&device));
    }
}
