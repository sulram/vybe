# vybe-core

The core of vybe: what a renderer on wgpu needs before it draws anything of its own. It opens no window, owns no loop and knows no file format.

| Module | What |
|---|---|
| `device` | brings an adapter, a device and a queue up |
| `bind` | layouts and groups for a texture, its sampler and a small uniform block |
| `pass` | a pass that clears and draws, and the bufferless pipeline |
| `warp` | the four corners of a picture on an output (a keystone), as a homography |
| `clip` | what a moving picture is, for whatever decodes one (`vybe-video` does) |
| `target` | textures to render into, and `Capture`, a headless frame read back as pixels |

It re-exports `wgpu` and `bytemuck`, so what stands on it rides one version of each.

Part of [vybe](https://github.com/sulram/vybe), which brings it by feature too. MIT or Apache-2.0, as you choose.
