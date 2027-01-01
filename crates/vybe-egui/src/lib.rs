//! # vybe-egui
//!
//! egui on the vybe core. egui's paint contract is textured triangles and
//! scissor rectangles, so the renderer is two pipelines, for letters and for pictures, against the core's
//! wgpu.
//!
//! - [`Renderer`] draws a frame of egui into a view. It knows no window: a
//!   shell that owns its own loop and events calls `paint` with the output
//!   of its own `egui::Context`.
//! - [`Panel`] is the whole of it: the context, the renderer, and (with the
//!   feature `winit`, on by default) the translation of a window's events.
//! - `theme`, `icon`, `widget`, `row`, `section`, `cycle`, `tree`, `chips`, `keys` and `toast` (with the
//!   feature `theme`, on by default) are the Tekne DS look, its icons, the
//!   controls egui has no equivalent of, the rows of a panel that fit its
//!   width, the sections of a panel that open and close, a clock of what takes
//!   turns, a tree that opens,
//!   closes and is arranged by dragging, things in an order side by side, and the notes over a window.
//! - `select` and `colour` choose a colour: out of a few with names, out of a
//!   palette, or any there is.
//! - [`glide`] is a scroll a finger throws, for a program that runs on a phone.
//! - `window::run` (with the feature `winit`) is a whole window for a program
//!   that is its interface and nothing else, and the windows it opens beside
//!   it by egui's `show_viewport_deferred`.
//!
//! `vybe-gallery`, in the repository, opens every one of them in a window.

#![doc(
    html_logo_url = "https://raw.githubusercontent.com/sulram/vybe/main/crates/vybe-cli/src/icon.png"
)]

use std::collections::HashMap;

use vybe_core::wgpu;

pub use egui;

#[cfg(feature = "theme")]
pub mod about;
#[cfg(feature = "theme")]
pub mod chips;
#[cfg(feature = "theme")]
pub mod colour;
#[cfg(feature = "theme")]
pub mod cycle;
#[cfg(feature = "theme")]
pub mod floating;
#[cfg(feature = "theme")]
pub mod gizmo;
pub mod glide;
#[cfg(feature = "theme")]
pub mod icon;
#[cfg(feature = "theme")]
pub mod keys;
#[cfg(feature = "theme")]
pub mod knob;
#[cfg(feature = "theme")]
pub mod meter;
#[cfg(feature = "theme")]
pub mod row;
#[cfg(feature = "theme")]
pub mod ruler;
#[cfg(feature = "theme")]
pub mod scope;
#[cfg(feature = "theme")]
pub mod section;
#[cfg(feature = "theme")]
pub mod select;
#[cfg(feature = "theme")]
pub mod text_area;
#[cfg(feature = "theme")]
pub mod theme;
#[cfg(feature = "theme")]
pub mod toast;
#[cfg(feature = "theme")]
pub mod tree;
#[cfg(feature = "theme")]
pub mod widget;
#[cfg(feature = "winit")]
pub mod window;

/// The README's program, compiled as a test.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

mod panel;
pub use panel::Panel;

/// The egui backend: meshes, one draw each, scissored.
pub struct Renderer {
    /// What is of the atlas of the font, plain shapes too.
    letters: wgpu::RenderPipeline,
    pictures: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    uniform_bg: wgpu::BindGroup,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    textures: HashMap<egui::TextureId, (wgpu::Texture, wgpu::BindGroup)>,
    vertices: SizedBuffer,
    indices: SizedBuffer,
}

/// A growable buffer: recreated when a frame needs more room.
struct SizedBuffer {
    buffer: wgpu::Buffer,
    capacity: u64,
    usage: wgpu::BufferUsages,
}

impl SizedBuffer {
    fn new(device: &wgpu::Device, usage: wgpu::BufferUsages, capacity: u64) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("egui buffer"),
            size: capacity,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            capacity,
            usage,
        }
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) {
        let needed = data.len() as u64;
        if needed > self.capacity {
            *self = Self::new(device, self.usage, needed.next_power_of_two());
        }
        queue.write_buffer(&self.buffer, 0, data);
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PanelUniforms {
    screen_size_points: [f32; 2],
    _pad: [f32; 2],
}

impl Renderer {
    /// `format`: the format of the views `paint` draws into.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("egui.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("egui.wgsl").into()),
        });

        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("egui uniform layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("egui texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("egui pipeline layout"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let pipeline = |fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("egui pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 20, // pos (2×f32) + uv (2×f32) + color (4×u8)
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &[
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32x2,
                                offset: 0,
                                shader_location: 0,
                            },
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32x2,
                                offset: 8,
                                shader_location: 1,
                            },
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Unorm8x4,
                                offset: 16,
                                shader_location: 2,
                            },
                        ],
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        // egui colors are premultiplied.
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };

        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("egui uniforms"),
            size: std::mem::size_of::<PanelUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("egui uniform bind group"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("egui sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        Self {
            letters: pipeline("fs_font"),
            pictures: pipeline("fs"),
            uniforms,
            uniform_bg,
            texture_layout,
            sampler,
            textures: HashMap::new(),
            vertices: SizedBuffer::new(device, wgpu::BufferUsages::VERTEX, 1 << 16),
            indices: SizedBuffer::new(device, wgpu::BufferUsages::INDEX, 1 << 16),
        }
    }

    /// Draws a frame of egui over what `view` already holds. `size_px`: the
    /// size of `view`; `ppp`: pixels per point.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size_px: [u32; 2],
        ppp: f32,
        primitives: &[egui::ClippedPrimitive],
        deltas: &egui::TexturesDelta,
    ) {
        for (id, delta) in &deltas.set {
            self.update_texture(device, queue, *id, delta);
        }

        // Concatenate every mesh into one vertex/index buffer.
        let mut vertex_bytes: Vec<u8> = Vec::new();
        let mut index_bytes: Vec<u8> = Vec::new();
        let mut draws = Vec::new(); // (texture, index range, where its vertices begin, clip)
        let mut index_start = 0u32;
        for prim in primitives {
            let egui::epaint::Primitive::Mesh(mesh) = &prim.primitive else {
                continue;
            };
            let vertices_at = vertex_bytes.len() as u64;
            vertex_bytes.extend_from_slice(bytemuck::cast_slice(&mesh.vertices));
            index_bytes.extend_from_slice(bytemuck::cast_slice(&mesh.indices));
            let count = mesh.indices.len() as u32;
            draws.push((
                mesh.texture_id,
                index_start..index_start + count,
                vertices_at,
                prim.clip_rect,
            ));
            index_start += count;
        }

        if !draws.is_empty() {
            let u = PanelUniforms {
                screen_size_points: [size_px[0] as f32 / ppp, size_px[1] as f32 / ppp],
                _pad: [0.0; 2],
            };
            queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
            self.vertices.write(device, queue, &vertex_bytes);
            self.indices.write(device, queue, &index_bytes);

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load, // over the scene, not instead of it
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.uniform_bg, &[]);
            pass.set_index_buffer(self.indices.buffer.slice(..), wgpu::IndexFormat::Uint32);

            for (tex_id, range, vertices_at, clip) in draws {
                let Some((_, bind_group)) = self.textures.get(&tex_id) else {
                    continue;
                };
                // Clip rect: points -> pixels, clamped to the frame.
                let x = ((clip.min.x * ppp).round() as u32).min(size_px[0]);
                let y = ((clip.min.y * ppp).round() as u32).min(size_px[1]);
                let w = ((clip.width() * ppp).round() as u32).min(size_px[0] - x);
                let h = ((clip.height() * ppp).round() as u32).min(size_px[1] - y);
                if w == 0 || h == 0 || range.is_empty() {
                    continue;
                }
                pass.set_scissor_rect(x, y, w, h);
                pass.set_pipeline(match tex_id {
                    egui::TextureId::Managed(0) => &self.letters,
                    _ => &self.pictures,
                });
                pass.set_bind_group(1, bind_group, &[]);
                // The buffer begins at the mesh: WebGL2 has no base vertex to draw from.
                pass.set_vertex_buffer(0, self.vertices.buffer.slice(vertices_at..));
                pass.draw_indexed(range, 0, 0..1);
            }
        }

        for id in &deltas.free {
            self.textures.remove(id);
        }
    }

    fn update_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: egui::TextureId,
        delta: &egui::epaint::ImageDelta,
    ) {
        let egui::ImageData::Color(image) = &delta.image;
        let size = wgpu::Extent3d {
            width: image.width() as u32,
            height: image.height() as u32,
            depth_or_array_layers: 1,
        };

        // A full update (re)creates the texture; a partial one writes into it.
        if delta.pos.is_none() || !self.textures.contains_key(&id) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("egui texture"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("egui texture bind group"),
                layout: &self.texture_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            self.textures.insert(id, (texture, bind_group));
        }

        let (texture, _) = &self.textures[&id];
        let origin = match delta.pos {
            Some([x, y]) => wgpu::Origin3d {
                x: x as u32,
                y: y as u32,
                z: 0,
            },
            None => wgpu::Origin3d::ZERO,
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(image.pixels.as_slice()),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * image.width() as u32),
                rows_per_image: None,
            },
            size,
        );
    }
}

#[cfg(test)]
#[test]
fn the_interface_runs_on_webgl2() {
    if let Err(why) = vybe_core::floor::check(include_str!("egui.wgsl")) {
        panic!("{why}");
    }
}
