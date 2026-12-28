# vybe-core

The core of vybe: what a renderer on wgpu needs before it draws anything of its own. It opens no window, owns no loop and knows no file format.

| Module | What |
|---|---|
| `device` | brings an adapter, a device and a queue up, on any machine down to WebGL2; `computes` says whether it runs compute |
| `bind` | layouts and groups for a texture, its sampler and a small uniform block |
| `pass` | a pass that clears and draws, and the bufferless pipeline |
| `target` | textures to render into, and `Capture`, a headless frame read back as pixels |
| `warp` | the four corners of a picture on an output (a keystone), as a homography |
| `clip` | what a moving picture is, for whatever decodes one (`vybe-video` does) |
| `floor` | by the feature `floor`, for tests: whether a shader runs on WebGL2 |

A triangle on a red ground, with no window, as RGBA pixels:

```rust
use vybe_core::{device, pass, target::Capture, wgpu};

const SHADER: &str = "
    @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
        let x = f32(i32(i) - 1);
        return vec4f(x * 0.5, f32(i & 1u) - 0.5, 0.0, 1.0);
    }
    @fragment fn fs() -> @location(0) vec4f { return vec4f(1.0); }
";

async fn picture() -> Vec<u8> {
    let (_, device, queue) = device::request(&wgpu::Instance::default(), None).await;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let frame = Capture::new(&device, 640, 360);
    let pipeline =
        pass::bufferless_pipeline(&device, &shader, &[], Capture::FORMAT, None, "triangle");

    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = pass::begin(&mut encoder, frame.view(), "frame", wgpu::Color::RED);
        pass.set_pipeline(&pipeline);
        pass.draw(0..3, 0..1);
    }
    frame.copy(&mut encoder);
    queue.submit([encoder.finish()]);
    frame.read(&device)
}
```

To draw in a window, ask for the device with its surface and give `pass::begin` the view of its frame.

It re-exports `wgpu` and `bytemuck`, so what stands on it rides one version of each.

Part of [vybe](https://github.com/sulram/vybe), which brings it by feature too. MIT or Apache-2.0, as you choose.
