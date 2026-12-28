//! All of wgpu that a sketch needs. Nothing in this module shows up in one.
//!
//! **The shape of it.** A [`Recipe`] flattens into a list of *nodes* in
//! dependency order; every node renders into its own signal texture, and a mix
//! node samples the nodes before it. The last node is the picture; one present
//! pass lands it on the output — a window's swapchain ([`State`]) or a headless
//! frame ([`Headless`]) — through the stage's [`Warp`]. One path for every
//! recipe: the same node list runs a bare circle and a four-scene patch.
//!
//! **Key = identity.** Nodes are keyed (by name where the recipe gives one, by
//! position otherwise). Re-describing a recipe reconciles against the running
//! nodes by key: a node whose key and kind survive keeps its GPU state — its
//! feedback trail, its particle buffer — and only its knobs move. That is what
//! lets a patch be re-described *every frame*.
//!
//! Uniforms are split by cadence: **group(0)** is the frame block, shared by
//! every pass and rewritten 60x/s (resolution, mouse, time); **group(1)** is
//! the knobs of one stroke or one swirl. That split is the anti-bottleneck
//! stance in binary form: per-frame traffic across the boundary is a handful
//! of floats, no matter how much is drawn.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use bytemuck::Zeroable;
use vybe_core::bind::{
    linear_clamp_sampler, sampled_group, sampled_layout, sampler_entry, texture_entry,
    uniform_buffer, uniform_entry,
};
use vybe_core::pass::{self, additive_blend, bufferless_pipeline, over_blend};
use vybe_core::target::{self, Capture};
use vybe_core::wgpu;
use winit::window::Window;

use crate::media::{self, Pixels};
use crate::recipe::{CloudPaint, Fit, Force, Form, Image, Recipe, Stream, Stroke};
use crate::stage::Warp;
use crate::sugar::{Blend, Osc, Swirl};

/// Signal format: float16 per channel. HDR headroom so the
/// feedback can accumulate without clipping too early.
const SIGNAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

// ---------------------------------------------------------------------------
// Uniform blocks — the data bridge recipe -> shader.
// ---------------------------------------------------------------------------

/// group(0): what changes every frame. Shared by every pass.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameUniforms {
    resolution: [f32; 2], // physical pixels
    mouse: [f32; 2],      // scene space
    time: f32,            // seconds since start
    dt: f32,              // seconds since last frame
    _pad: [f32; 2],
}

/// group(1) of the shape pipeline: one stroke's knobs, refreshed every frame.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct StrokeUniforms {
    // Field order is alignment-driven: every vec2 (`[f32; 2]`) lands on an
    // 8-byte boundary so the Rust and WGSL layouts agree. Keep scalars packed
    // between vec2s when reordering.
    grid: [f32; 2],
    radius: f32,
    soft: f32,
    place: [f32; 2],
    place_mouse: f32, // 1 = placement follows the mouse
    grow_mouse: f32,  // 1 = the grow epicenter follows the mouse
    grow_at: [f32; 2],
    wave_amp: f32,
    wave_phase: f32,
    wave_freq: [f32; 2],
    wave_shape: f32, // Osc as an index; see shape.wgsl's oscillate()
    hue: f32,
    hue_drift: f32,
    sat: f32,
    falloff_min: f32,
    falloff_max: f32,
    falloff_scale: f32,
    form: f32, // Form as an index: 0 circle · 1 rect
    extent: [f32; 2],
    angle: f32,
    value: f32,
    alpha: f32,
    outline: f32,
}

impl StrokeUniforms {
    fn new(s: &Stroke) -> Self {
        Self {
            grid: [s.cols as f32, s.rows as f32],
            radius: s.radius,
            soft: s.soft,
            place: s.place.point,
            place_mouse: if s.place.from_mouse { 1.0 } else { 0.0 },
            grow_mouse: if s.grow_at.from_mouse { 1.0 } else { 0.0 },
            grow_at: s.grow_at.point,
            wave_amp: s.wave.amp,
            wave_phase: s.wave.phase,
            wave_freq: [s.wave.x, s.wave.y],
            wave_shape: match s.wave.shape {
                Osc::Sine => 0.0,
                Osc::Cosine => 1.0,
                Osc::Triangle => 2.0,
                Osc::Ramp => 3.0,
                Osc::Square => 4.0,
                Osc::Pulse => 5.0,
            },
            hue: s.hue.base,
            hue_drift: s.hue.drift,
            sat: s.sat,
            falloff_min: s.falloff.min,
            falloff_max: s.falloff.max,
            falloff_scale: s.falloff.scale,
            form: match s.form {
                Form::Circle => 0.0,
                Form::Rect => 1.0,
            },
            extent: s.extent,
            angle: s.angle,
            value: s.value,
            alpha: s.alpha,
            outline: s.outline,
        }
    }
}

/// group(1) of the feedback pipeline: the swirl knobs.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SwirlUniforms {
    decay: f32,
    angle: f32,
    scale: f32,
    _pad: f32,
}

impl SwirlUniforms {
    fn new(swirl: Swirl) -> Self {
        Self {
            decay: swirl.decay,
            angle: swirl.angle,
            scale: swirl.scale,
            _pad: 0.0,
        }
    }
}

/// The knob of one mix input (composite.wgsl): its opacity.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LayerUniforms {
    alpha: f32,
    _pad: [f32; 3],
}

/// An image's quad (image.wgsl), fitted on the CPU.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct QuadUniforms {
    center: [f32; 2],
    half: [f32; 2],
    alpha: f32,
    _pad: [f32; 3],
}

/// The stage's warp (present.wgsl): a homography, a feather, and whether the
/// output keeps its alpha.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct WarpUniforms {
    rows: [[f32; 4]; 3],
    feather: f32,
    keep_alpha: f32,
    _pad: [f32; 2],
}

/// One particle's state, in the storage buffer the compute shader steps.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Particle {
    pos: [f32; 2], // scene space
    vel: [f32; 2], // scene units per second
}

/// Seeds `count` particles across the scene with random positions and drift —
/// deterministically, from a hash of the index (reproducible; no `rand` dep).
fn seed_particles(count: u32) -> Vec<Particle> {
    // A cheap integer hash (PCG-style finalizer) → [0, 1).
    fn rnd(seed: u32) -> f32 {
        let mut x = seed.wrapping_mul(747796405).wrapping_add(2891336453);
        x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277803737);
        x = (x >> 22) ^ x;
        (x as f32) / (u32::MAX as f32)
    }
    (0..count)
        .map(|i| {
            let angle = rnd(i * 4 + 2) * std::f32::consts::TAU;
            let speed = 0.03 + rnd(i * 4 + 3) * 0.12; // scene units per second
            Particle {
                pos: [rnd(i * 4) - 0.5, rnd(i * 4 + 1) - 0.5],
                vel: [angle.cos() * speed, angle.sin() * speed],
            }
        })
        .collect()
}

/// A cloud's paint (see points.wgsl): the stroke's hue knobs, for a whole cloud.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PaintUniforms {
    hue: f32,
    hue_drift: f32,
    sat: f32,   // 0 = white (unpainted)
    light: f32, // what a full point adds to a pixel, as a whole number
    size: f32,  // radius of a point, in scene units
    alpha: f32, // of that light, the part it gives
    _pad: [f32; 2],
}

impl PaintUniforms {
    fn new(paint: CloudPaint, alive: u32) -> Self {
        let painted = paint.hue.unwrap_or_default();
        let number = |value: f32| if value.is_nan() { 0.0 } else { value };
        Self {
            hue: painted.base,
            hue_drift: painted.drift,
            sat: if paint.hue.is_some() { 1.0 } else { 0.0 },
            // A whole cloud in one pixel still fits its 32 bits.
            light: ((u32::MAX / alive) as f32).min(1024.0),
            // A point costs the pixels it covers: a cloud of huge ones would
            // hold the GPU for seconds.
            size: number(paint.size).clamp(0.0, 0.05),
            alpha: number(paint.alpha).clamp(0.0, 1.0),
            _pad: [0.0; 2],
        }
    }
}

/// Max forces a cloud can carry (a uniform-array bound; plenty for a sketch).
const MAX_FORCES: usize = 8;

/// One force encoded for the GPU. `kind`: 1 swirl · 2 gravity · 3 radial ·
/// 4 orbit · 5 flow (see particles.wgsl). Flat and 16-byte-friendly for a uniform array.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuForce {
    kind: f32,
    strength: f32,
    radius: f32,
    source_mouse: f32, // 1 = the source is the live mouse
    source: [f32; 2],  // fixed source point, or the gravity vector
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ForcesUniforms {
    count: u32,
    _pad: [u32; 3],
    items: [GpuForce; MAX_FORCES],
}

fn encode_forces(forces: &[Force]) -> ForcesUniforms {
    let mut items = [bytemuck::Zeroable::zeroed(); MAX_FORCES];
    for (slot, force) in items.iter_mut().zip(forces) {
        *slot = match *force {
            Force::Swirl { strength } => GpuForce {
                kind: 1.0,
                strength,
                ..bytemuck::Zeroable::zeroed()
            },
            Force::Flow { strength, scale } => GpuForce {
                kind: 5.0,
                strength,
                radius: scale.max(1e-3),
                ..bytemuck::Zeroable::zeroed()
            },
            Force::Gravity { dir } => GpuForce {
                kind: 2.0,
                source: dir,
                ..bytemuck::Zeroable::zeroed()
            },
            Force::Radial {
                at,
                strength,
                radius,
            } => GpuForce {
                kind: 3.0,
                strength,
                radius,
                source_mouse: if at.from_mouse { 1.0 } else { 0.0 },
                source: at.point,
                _pad: [0.0; 2],
            },
            Force::Orbit {
                at,
                strength,
                radius,
            } => GpuForce {
                kind: 4.0,
                strength,
                radius,
                source_mouse: if at.from_mouse { 1.0 } else { 0.0 },
                source: at.point,
                _pad: [0.0; 2],
            },
        };
    }
    ForcesUniforms {
        count: forces.len().min(MAX_FORCES) as u32,
        _pad: [0; 3],
        items,
    }
}

// ---------------------------------------------------------------------------
// The kit — every pipeline, layout and sampler, built once per device. All
// nodes render into `SIGNAL_FORMAT`, so one pipeline per shader serves them all.
// ---------------------------------------------------------------------------

struct Kit {
    frame_layout: wgpu::BindGroupLayout,
    /// One uniform block of knobs: a stroke's, or a cloud's paint.
    knobs_layout: wgpu::BindGroupLayout,
    feedback_layout: wgpu::BindGroupLayout,
    /// A texture, its sampler, and one small uniform block — the layout shared
    /// by everything that samples a signal: mix, image, present.
    sampled_layout: wgpu::BindGroupLayout,
    shape_pipeline: wgpu::RenderPipeline,
    feedback_pipeline: wgpu::RenderPipeline,
    /// One compositor pipeline per [`Blend`] — same shader, different blend
    /// state — so a stack can mix modes without rebuilding anything per frame.
    add_pipeline: wgpu::RenderPipeline,
    over_pipeline: wgpu::RenderPipeline,
    image_pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl Kit {
    fn new(device: &wgpu::Device) -> Self {
        let shader = |label: &str, source: &str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame bind group layout"),
            entries: &[uniform_entry(0)],
        });
        let knobs_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("knobs bind group layout"),
            entries: &[uniform_entry(0)],
        });
        let feedback_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("feedback bind group layout"),
            entries: &[
                uniform_entry(0),
                texture_entry(1),
                sampler_entry(2),
                texture_entry(3),
            ],
        });
        let sampled_layout = sampled_layout(device);

        let shape_pipeline = bufferless_pipeline(
            device,
            &shader(
                "shape.wgsl",
                concat!(
                    include_str!("shaders/color.wgsl"),
                    include_str!("shaders/shape.wgsl")
                ),
            ),
            &[&frame_layout, &knobs_layout],
            SIGNAL_FORMAT,
            // The SDF's anti-aliased rim needs alpha blending.
            Some(wgpu::BlendState::ALPHA_BLENDING),
            "shape pipeline",
        );
        let feedback_pipeline = bufferless_pipeline(
            device,
            &shader("feedback.wgsl", include_str!("shaders/feedback.wgsl")),
            &[&frame_layout, &feedback_layout],
            SIGNAL_FORMAT,
            None,
            "feedback pipeline",
        );
        let composite = shader("composite.wgsl", include_str!("shaders/composite.wgsl"));
        let mix_pipeline = |blend, label| {
            bufferless_pipeline(
                device,
                &composite,
                &[&sampled_layout],
                SIGNAL_FORMAT,
                Some(blend_state(blend)),
                label,
            )
        };
        let add_pipeline = mix_pipeline(Blend::Add, "composite pipeline (add)");
        let over_pipeline = mix_pipeline(Blend::Over, "composite pipeline (over)");
        let image_pipeline = bufferless_pipeline(
            device,
            &shader("image.wgsl", include_str!("shaders/image.wgsl")),
            &[&frame_layout, &sampled_layout],
            SIGNAL_FORMAT,
            // The shader premultiplies; `over` reads straight off that.
            Some(blend_state(Blend::Over)),
            "image pipeline",
        );

        Self {
            frame_layout,
            knobs_layout,
            feedback_layout,
            sampled_layout,
            shape_pipeline,
            feedback_pipeline,
            add_pipeline,
            over_pipeline,
            image_pipeline,
            sampler: linear_clamp_sampler(device),
        }
    }

    /// The compositor pipeline for a layer's blend mode.
    fn mix_pipeline(&self, blend: Blend) -> &wgpu::RenderPipeline {
        match blend {
            Blend::Add => &self.add_pipeline,
            Blend::Over => &self.over_pipeline,
        }
    }
}

// ---------------------------------------------------------------------------
// Nodes — one per world in the flattened recipe.
// ---------------------------------------------------------------------------

/// One stroke, ready to draw: its uniform buffer and bind group.
struct StrokeDraw {
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

/// The strokes a node draws (in painter's order) and their GPU-side twins.
/// `strokes` is the single source of truth — knobs are LIVE: refreshed to the
/// GPU every frame, so anything may retune them while the sketch runs (the
/// tweak panel, a patch's Scalars, OSC).
struct ShapePass {
    strokes: Vec<Stroke>,
    draws: Vec<StrokeDraw>,
}

impl ShapePass {
    fn new(device: &wgpu::Device, kit: &Kit, strokes: Vec<Stroke>) -> Self {
        Self {
            draws: build_strokes(device, &kit.knobs_layout, strokes.len()),
            strokes,
        }
    }

    /// Swap in re-described strokes. GPU twins are reused; only a change in
    /// stroke count allocates.
    fn replace(&mut self, device: &wgpu::Device, kit: &Kit, strokes: Vec<Stroke>) {
        if strokes.len() != self.draws.len() {
            self.draws = build_strokes(device, &kit.knobs_layout, strokes.len());
        }
        self.strokes = strokes;
    }

    /// Push this frame's knob values to the GPU (a handful of floats each).
    fn refresh(&self, queue: &wgpu::Queue) {
        for (draw, stroke) in self.draws.iter().zip(&self.strokes) {
            queue.write_buffer(
                &draw.buffer,
                0,
                bytemuck::bytes_of(&StrokeUniforms::new(stroke)),
            );
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, kit: &Kit, frame_bg: &wgpu::BindGroup) {
        pass.set_pipeline(&kit.shape_pipeline);
        pass.set_bind_group(0, frame_bg, &[]);
        for (draw, stroke) in self.draws.iter().zip(&self.strokes) {
            pass.set_bind_group(1, &draw.bind_group, &[]);
            pass.draw(0..6, 0..stroke.cols * stroke.rows); // one quad per instance
        }
    }
}

/// A recipe, flattened: what one node is, with its inputs already resolved to
/// positions in the node list (always earlier ones — the list is in dependency
/// order by construction).
enum Desc {
    Shapes(Vec<Stroke>),
    Feedback {
        from: usize,
        swirl: Swirl,
    },
    Points {
        count: u32,
        forces: Vec<Force>,
        paint: CloudPaint,
    },
    Image(Image),
    Stream(Stream),
    Mix(Vec<MixDesc>),
}

struct MixDesc {
    from: usize,
    blend: Blend,
    alpha: f32,
}

/// Flattens `recipe` into `out`, children before parents, and returns the
/// position of the node it became. A [`Recipe::Named`] already in the list is
/// not added again — it *is* that node (key = identity); an unnamed world is
/// keyed by its path in the tree, so a re-described chain of the same shape
/// lands on the same keys.
fn flatten(recipe: Recipe, key: String, out: &mut Vec<(String, Desc)>) -> usize {
    let desc = match recipe {
        Recipe::Named(name, inner) => {
            return match out.iter().position(|(k, _)| *k == name) {
                Some(index) => index,
                None => flatten(*inner, name, out),
            };
        }
        Recipe::Composite(layers) => Desc::Mix(
            layers
                .into_iter()
                .enumerate()
                .map(|(i, layer)| MixDesc {
                    from: flatten(layer.recipe, format!("{key}/{i}"), out),
                    blend: layer.blend,
                    alpha: layer.alpha,
                })
                .collect(),
        ),
        Recipe::Shapes(strokes) => Desc::Shapes(strokes),
        Recipe::Feedback { source, swirl } => Desc::Feedback {
            from: flatten(*source, format!("{key}/source"), out),
            swirl,
        },
        Recipe::Points {
            count,
            forces,
            paint,
        } => Desc::Points {
            count,
            forces,
            paint,
        },
        Recipe::Image(image) => Desc::Image(image),
        Recipe::Stream(stream) => Desc::Stream(stream),
    };
    out.push((key, desc));
    out.len() - 1
}

/// One world, rendering into its own signal texture(s).
struct Node {
    key: String,
    kind: Kind,
    /// Changes whenever this node's textures are (re)created — what a bind
    /// group sampling them is checked against.
    generation: u64,
}

enum Kind {
    /// Geometry, one pass.
    Shapes {
        shapes: ShapePass,
        target: wgpu::TextureView,
    },
    /// swirl(previous) + source -> next signal. The source is another node,
    /// whatever its kind; the ping-pong stays hidden behind the knob.
    Feedback {
        from: usize,
        swirl_uniforms: wgpu::Buffer,
        ping_pong: PingPong,
        loops: Loops,
    },
    /// The point-cloud signal type: stepped and drawn in compute.
    Points {
        pass: Box<PointsPass>,
        target: wgpu::TextureView,
    },
    /// One frame of a sequence, as a textured quad.
    Image {
        image: Image,
        sizes: Vec<[u32; 2]>,
        /// `bgs[i]` samples frame `i`.
        bgs: Vec<wgpu::BindGroup>,
        uniforms: wgpu::Buffer,
        target: wgpu::TextureView,
    },
    /// A playing clip: one texture, refilled whenever its slot holds a new
    /// frame, drawn as a textured quad. However long the clip, this is all the
    /// memory it takes.
    Stream {
        stream: Stream,
        /// The clip's texture and the bind group sampling it — made when the
        /// first frame arrives, remade only if the frame size changes.
        picture: Option<StreamPicture>,
        uniforms: wgpu::Buffer,
        target: wgpu::TextureView,
    },
    /// A stack: samples earlier nodes, bottom to top, each by its blend and
    /// opacity — feedback on one layer, still geometry on another, no smearing
    /// across them.
    Mix {
        inputs: Vec<MixInput>,
        target: wgpu::TextureView,
    },
}

struct StreamPicture {
    texture: wgpu::Texture,
    size: [u32; 2],
    bg: wgpu::BindGroup,
}

struct MixInput {
    from: usize,
    blend: Blend,
    alpha: f32,
    uniforms: wgpu::Buffer,
    sampled: Sampled,
}

/// Bind groups sampling another node's views, rebuilt only when that node's
/// textures change (its generation moves).
#[derive(Default)]
struct Sampled {
    generation: u64,
    bgs: Vec<wgpu::BindGroup>,
}

impl Sampled {
    /// The bind group sampling `node`'s current view through `uniforms`.
    fn of(
        &mut self,
        device: &wgpu::Device,
        kit: &Kit,
        node: &Node,
        uniforms: &wgpu::Buffer,
    ) -> &wgpu::BindGroup {
        if self.generation != node.generation {
            self.generation = node.generation;
            self.bgs = node
                .views()
                .iter()
                .map(|view| {
                    sampled_group(device, &kit.sampled_layout, view, &kit.sampler, uniforms)
                })
                .collect();
        }
        &self.bgs[node.current()]
    }
}

impl Node {
    /// The texture(s) this node renders into. A feedback node has two (the
    /// ping-pong); [`Node::current`] says which holds this frame.
    fn views(&self) -> &[wgpu::TextureView] {
        match &self.kind {
            Kind::Shapes { target, .. }
            | Kind::Points { target, .. }
            | Kind::Image { target, .. }
            | Kind::Stream { target, .. }
            | Kind::Mix { target, .. } => std::slice::from_ref(target),
            Kind::Feedback { ping_pong, .. } => &ping_pong.views,
        }
    }

    fn current(&self) -> usize {
        match &self.kind {
            Kind::Feedback { ping_pong, .. } => ping_pong.front,
            _ => 0,
        }
    }

    /// Can this running node become `desc` without losing its state?
    fn accepts(&self, desc: &Desc) -> bool {
        match (&self.kind, desc) {
            (Kind::Shapes { .. }, Desc::Shapes(_))
            | (Kind::Feedback { .. }, Desc::Feedback { .. })
            | (Kind::Mix { .. }, Desc::Mix(_)) => true,
            // A cloud of another size is another buffer.
            (Kind::Points { pass, .. }, Desc::Points { count, .. }) => pass.count == *count,
            // Another sequence is another set of textures.
            (Kind::Image { image, .. }, Desc::Image(next)) => {
                Arc::ptr_eq(&image.frames, &next.frames) || image.frames == next.frames
            }
            // Another slot is another clip.
            (Kind::Stream { stream, .. }, Desc::Stream(next)) => {
                Arc::ptr_eq(&stream.slot, &next.slot)
            }
            _ => false,
        }
    }
}

/// The bind groups of a feedback pass, one per source view and per side of the
/// ping-pong. Rebuilt only when the source's textures change (its generation
/// moves); a resize of the loop itself empties them.
#[derive(Default)]
struct Loops {
    generation: u64,
    bgs: Vec<[wgpu::BindGroup; 2]>,
}

impl Loops {
    /// The bind group reading `source`'s current view and the loop's previous
    /// frame.
    fn of(
        &mut self,
        device: &wgpu::Device,
        kit: &Kit,
        source: &Node,
        ping_pong: &PingPong,
        swirl_uniforms: &wgpu::Buffer,
    ) -> &wgpu::BindGroup {
        if self.generation != source.generation {
            self.generation = source.generation;
            let group = |energy: &wgpu::TextureView, prev: &wgpu::TextureView| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("feedback bind group"),
                    layout: &kit.feedback_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: swirl_uniforms.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(prev),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&kit.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(energy),
                        },
                    ],
                })
            };
            self.bgs = source
                .views()
                .iter()
                .map(|energy| ping_pong.views.each_ref().map(|prev| group(energy, prev)))
                .collect();
        }
        &self.bgs[source.current()][ping_pong.front]
    }
}

/// A ping-pong pair of signal-textures. Each frame we read from one and write
/// to the other, then swap. Resolves the GPU aliasing and is the correct
/// pattern anyway — hidden behind the `decay` knob.
struct PingPong {
    // Views keep their textures alive in wgpu.
    views: [wgpu::TextureView; 2],
    /// The side holding the newest frame: read as "previous" while rendering,
    /// and — once the pass has written the other side and swapped — the output.
    front: usize,
}

impl PingPong {
    fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        Self {
            views: [
                make_signal_texture(device, width, height, "signal ping"),
                make_signal_texture(device, width, height, "signal pong"),
            ],
            front: 0,
        }
    }

    fn write(&self) -> &wgpu::TextureView {
        &self.views[1 - self.front]
    }
    fn swap(&mut self) {
        self.front = 1 - self.front;
    }
}

/// A decoded image on the GPU. Shared: a sequence re-described, or used by two
/// nodes, uploads once.
struct ImageTex {
    view: wgpu::TextureView,
    size: [u32; 2],
}

// ---------------------------------------------------------------------------
// Engine — the device, the kit, and the running nodes. Knows nothing of where
// the picture goes; [`State`] and [`Headless`] each put a [`Presenter`] after it.
// ---------------------------------------------------------------------------

pub(crate) struct Engine {
    device: wgpu::Device,
    queue: wgpu::Queue,
    kit: Kit,
    frame_uniforms: wgpu::Buffer,
    frame_bg: wgpu::BindGroup,
    nodes: Vec<Node>,
    images: HashMap<PathBuf, Rc<ImageTex>>,
    width: u32,
    height: u32,
    /// Mouse in scene space. Starts far away so nothing reacts before the
    /// cursor first enters the window.
    mouse: [f32; 2],
    generations: u64,
}

impl Engine {
    fn new(device: wgpu::Device, queue: wgpu::Queue, width: u32, height: u32) -> Self {
        let kit = Kit::new(&device);
        // The frame block: one small buffer shared by every pass (group 0).
        let frame_uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame uniforms"),
            size: std::mem::size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame bind group"),
            layout: &kit.frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_uniforms.as_entire_binding(),
            }],
        });
        Self {
            device,
            queue,
            kit,
            frame_uniforms,
            frame_bg,
            nodes: Vec::new(),
            images: HashMap::new(),
            width,
            height,
            mouse: [1e9, 1e9], // far away: at rest until the cursor shows up
            generations: 0,
        }
    }

    /// Decodes and uploads images ahead of their first frame, so a sequence
    /// that only appears mid-performance doesn't stall the scene it enters.
    pub(crate) fn preload(&mut self, paths: &[PathBuf]) {
        for path in paths {
            self.image(path);
        }
    }

    /// The running picture becomes `recipe`. Nodes are reconciled by key: one
    /// whose key and kind survive keeps its GPU state and only its knobs move
    /// (cheap — this runs every frame under a patch); anything else is built.
    pub(crate) fn set_recipe(&mut self, recipe: Recipe) {
        let mut descs = Vec::new();
        flatten(recipe, "out".to_owned(), &mut descs);

        let mut running: Vec<Option<Node>> = std::mem::take(&mut self.nodes)
            .into_iter()
            .map(Some)
            .collect();
        for (key, desc) in descs {
            let kept = running
                .iter_mut()
                .find(|n| n.as_ref().is_some_and(|n| n.key == key && n.accepts(&desc)))
                .and_then(Option::take);
            let node = match kept {
                Some(mut node) => {
                    self.update(&mut node, desc);
                    node
                }
                None => self.build(key, desc),
            };
            self.nodes.push(node);
        }
    }

    /// Moves a kept node's knobs to `desc` ([`Node::accepts`] vouched for it).
    fn update(&self, node: &mut Node, desc: Desc) {
        match (&mut node.kind, desc) {
            (Kind::Shapes { shapes, .. }, Desc::Shapes(strokes)) => {
                shapes.replace(&self.device, &self.kit, strokes);
            }
            (
                Kind::Feedback {
                    from,
                    swirl_uniforms,
                    ..
                },
                Desc::Feedback { from: next, swirl },
            ) => {
                *from = next;
                self.queue.write_buffer(
                    swirl_uniforms,
                    0,
                    bytemuck::bytes_of(&SwirlUniforms::new(swirl)),
                );
            }
            // Same-size cloud: only the forces and the paint changed — rewrite
            // the tiny uniforms and keep the particles' live positions.
            (Kind::Points { pass, .. }, Desc::Points { forces, paint, .. }) => {
                self.queue.write_buffer(
                    &pass.paint_uniforms,
                    0,
                    bytemuck::bytes_of(&PaintUniforms::new(paint, pass.alive)),
                );
                self.queue.write_buffer(
                    &pass.forces_uniforms,
                    0,
                    bytemuck::bytes_of(&encode_forces(&forces)),
                );
            }
            (Kind::Image { image, .. }, Desc::Image(next)) => *image = next,
            (Kind::Stream { stream, .. }, Desc::Stream(next)) => *stream = next,
            (Kind::Mix { inputs, .. }, Desc::Mix(descs)) => {
                if inputs.len() == descs.len() {
                    for (input, desc) in inputs.iter_mut().zip(descs) {
                        input.from = desc.from;
                        input.blend = desc.blend;
                        input.alpha = desc.alpha;
                    }
                } else {
                    *inputs = self.mix_inputs(descs);
                }
            }
            _ => unreachable!("Node::accepts vouches for the pairing"),
        }
    }

    fn build(&mut self, key: String, desc: Desc) -> Node {
        let (w, h) = (self.width, self.height);
        let kind = match desc {
            Desc::Shapes(strokes) => Kind::Shapes {
                shapes: ShapePass::new(&self.device, &self.kit, strokes),
                target: make_signal_texture(&self.device, w, h, "shapes target"),
            },
            Desc::Feedback { from, swirl } => Kind::Feedback {
                from,
                swirl_uniforms: uniform_buffer(
                    &self.device,
                    &self.queue,
                    "swirl uniforms",
                    &SwirlUniforms::new(swirl),
                ),
                ping_pong: PingPong::new(&self.device, w, h),
                loops: Loops::default(),
            },
            Desc::Points {
                count,
                forces,
                paint,
            } => Kind::Points {
                pass: Box::new(build_points(
                    &self.device,
                    &self.queue,
                    &self.frame_uniforms,
                    &self.kit,
                    [w, h],
                    count,
                    forces,
                    paint,
                )),
                target: make_signal_texture(&self.device, w, h, "points target"),
            },
            Desc::Image(image) => {
                let uniforms = uniform_buffer(
                    &self.device,
                    &self.queue,
                    "image quad",
                    &QuadUniforms::zeroed(),
                );
                let frames = image.frames.clone();
                let texs: Vec<_> = frames.iter().map(|path| self.image(path)).collect();
                Kind::Image {
                    image,
                    sizes: texs.iter().map(|t| t.size).collect(),
                    bgs: texs
                        .iter()
                        .map(|t| {
                            sampled_group(
                                &self.device,
                                &self.kit.sampled_layout,
                                &t.view,
                                &self.kit.sampler,
                                &uniforms,
                            )
                        })
                        .collect(),
                    uniforms,
                    target: make_signal_texture(&self.device, w, h, "image target"),
                }
            }
            Desc::Stream(stream) => Kind::Stream {
                stream,
                picture: None,
                uniforms: uniform_buffer(
                    &self.device,
                    &self.queue,
                    "stream quad",
                    &QuadUniforms::zeroed(),
                ),
                target: make_signal_texture(&self.device, w, h, "stream target"),
            },
            Desc::Mix(descs) => Kind::Mix {
                inputs: self.mix_inputs(descs),
                target: make_signal_texture(&self.device, w, h, "mix target"),
            },
        };
        self.generations += 1;
        Node {
            key,
            kind,
            generation: self.generations,
        }
    }

    fn mix_inputs(&self, descs: Vec<MixDesc>) -> Vec<MixInput> {
        descs
            .into_iter()
            .map(|desc| MixInput {
                from: desc.from,
                blend: desc.blend,
                alpha: desc.alpha,
                uniforms: uniform_buffer(
                    &self.device,
                    &self.queue,
                    "layer uniforms",
                    &LayerUniforms::zeroed(),
                ),
                sampled: Sampled::default(),
            })
            .collect()
    }

    /// The texture of an image file — decoded and uploaded once, then shared.
    /// A file that won't load is one clear pixel and one line on stderr: the
    /// picture goes on; `vybe check` is where it's an error.
    fn image(&mut self, path: &Path) -> Rc<ImageTex> {
        if let Some(tex) = self.images.get(path) {
            return tex.clone();
        }
        let pixels = media::load_png(path).unwrap_or_else(|e| {
            eprintln!("vybe: {e}");
            Pixels {
                width: 1,
                height: 1,
                rgba: vec![0; 4],
            }
        });
        let texture = upload_rgba(
            &self.device,
            &self.queue,
            None,
            [pixels.width, pixels.height],
            &pixels.rgba,
        );
        let tex = Rc::new(ImageTex {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            size: [pixels.width, pixels.height],
        });
        self.images.insert(path.to_owned(), tex.clone());
        tex
    }

    /// Only the signal textures are size-dependent; pipelines, knob buffers and
    /// particle clouds survive. (A feedback trail is lost; fine for now.)
    fn resize(&mut self, width: u32, height: u32) {
        (self.width, self.height) = (width, height);
        for node in &mut self.nodes {
            let fresh = |label| make_signal_texture(&self.device, width, height, label);
            match &mut node.kind {
                Kind::Shapes { target, .. } => *target = fresh("shapes target"),
                Kind::Points { target, pass } => {
                    *target = fresh("points target");
                    pass.light = Light::new(&self.device, &pass.light.layouts, width, height);
                }
                Kind::Image { target, .. } => *target = fresh("image target"),
                Kind::Stream { target, .. } => *target = fresh("stream target"),
                Kind::Mix { target, .. } => *target = fresh("mix target"),
                Kind::Feedback {
                    ping_pong, loops, ..
                } => {
                    *ping_pong = PingPong::new(&self.device, width, height);
                    *loops = Loops::default();
                }
            }
            self.generations += 1;
            node.generation = self.generations;
        }
    }

    /// Pixels (y-down, origin top-left) -> scene space (y-up, centered, the
    /// shorter edge spanning -0.5..+0.5). The sketch never sees a pixel.
    fn to_scene(&self, x: f32, y: f32) -> [f32; 2] {
        let (w, h) = (self.width as f32, self.height as f32);
        let unit = w.min(h);
        [(x - w * 0.5) / unit, (h * 0.5 - y) / unit]
    }

    /// Renders every node, in order, for the frame at `time`.
    fn render(&mut self, encoder: &mut wgpu::CommandEncoder, time: f32, dt: f32) {
        let u = FrameUniforms {
            resolution: [self.width as f32, self.height as f32],
            mouse: self.mouse,
            time,
            dt,
            _pad: [0.0; 2],
        };
        self.queue
            .write_buffer(&self.frame_uniforms, 0, bytemuck::bytes_of(&u));

        let Self {
            device,
            queue,
            kit,
            frame_bg,
            nodes,
            ..
        } = self;
        let (device, queue, kit, frame_bg) = (&*device, &*queue, &*kit, &*frame_bg);
        let frame_size = [u.resolution[0], u.resolution[1]];
        for i in 0..nodes.len() {
            // A node samples only nodes before it, so the list splits cleanly
            // into "already rendered this frame" and "this one".
            let (before, rest) = nodes.split_at_mut(i);
            let clear = wgpu::Color::TRANSPARENT;
            match &mut rest[0].kind {
                Kind::Shapes { shapes, target } => {
                    shapes.refresh(queue); // knobs are live
                    let mut pass = pass::begin(encoder, target, "shapes pass", clear);
                    shapes.draw(&mut pass, kit, frame_bg);
                }
                Kind::Feedback {
                    from,
                    swirl_uniforms,
                    ping_pong,
                    loops,
                } => {
                    let bg = loops.of(device, kit, &before[*from], ping_pong, swirl_uniforms);
                    {
                        let mut pass =
                            pass::begin(encoder, ping_pong.write(), "feedback pass", clear);
                        pass.set_pipeline(&kit.feedback_pipeline);
                        pass.set_bind_group(0, frame_bg, &[]);
                        pass.set_bind_group(1, bg, &[]);
                        pass.draw(0..3, 0..1); // fullscreen triangle
                    }
                    // Swap: what we wrote is this frame's output, and next
                    // frame's "previous".
                    ping_pong.swap();
                }
                Kind::Points { pass, target } => pass.render(encoder, target, frame_bg, clear),
                Kind::Image {
                    image,
                    sizes,
                    bgs,
                    uniforms,
                    target,
                } => {
                    let mut pass = pass::begin(encoder, target, "image pass", clear);
                    // An empty sequence draws nothing.
                    if !bgs.is_empty() {
                        let index = image.index.min(bgs.len() - 1);
                        let quad = fit_quad(
                            (image.fit, image.place, image.size, image.alpha),
                            sizes[index],
                            frame_size,
                        );
                        queue.write_buffer(uniforms, 0, bytemuck::bytes_of(&quad));
                        pass.set_pipeline(&kit.image_pipeline);
                        pass.set_bind_group(0, frame_bg, &[]);
                        pass.set_bind_group(1, &bgs[index], &[]);
                        pass.draw(0..6, 0..1);
                    }
                }
                Kind::Stream {
                    stream,
                    picture,
                    uniforms,
                    target,
                } => {
                    // A new frame? Refill the clip's texture (remaking it only
                    // if the frame changed size).
                    if let Some(frame) = stream.slot.take() {
                        let size = [frame.width.max(1), frame.height.max(1)];
                        let fits = frame.rgba.len() == 4 * size[0] as usize * size[1] as usize;
                        let reuse = picture.take().filter(|p| p.size == size);
                        if fits {
                            let texture = upload_rgba(
                                device,
                                queue,
                                reuse.as_ref().map(|p| &p.texture),
                                size,
                                &frame.rgba,
                            );
                            *picture = Some(match reuse {
                                Some(kept) => kept,
                                None => StreamPicture {
                                    bg: sampled_group(
                                        device,
                                        &kit.sampled_layout,
                                        &texture.create_view(&Default::default()),
                                        &kit.sampler,
                                        uniforms,
                                    ),
                                    texture,
                                    size,
                                },
                            });
                        } else {
                            *picture = reuse;
                        }
                    }
                    let mut pass = pass::begin(encoder, target, "stream pass", clear);
                    // Until its first frame arrives a clip draws nothing.
                    if let Some(picture) = picture {
                        let quad = fit_quad(
                            (stream.fit, stream.place, stream.size, stream.alpha),
                            picture.size,
                            frame_size,
                        );
                        queue.write_buffer(uniforms, 0, bytemuck::bytes_of(&quad));
                        pass.set_pipeline(&kit.image_pipeline);
                        pass.set_bind_group(0, frame_bg, &[]);
                        pass.set_bind_group(1, &picture.bg, &[]);
                        pass.draw(0..6, 0..1);
                    }
                }
                Kind::Mix { inputs, target } => {
                    // One pass draws the inputs bottom to top — the compositor
                    // is composite.wgsl, each input drawn with the pipeline for
                    // its own blend (over by alpha, or additive glow).
                    let mut pass = pass::begin(encoder, target, "mix pass", clear);
                    for input in inputs.iter_mut() {
                        let layer = LayerUniforms {
                            alpha: input.alpha,
                            _pad: [0.0; 3],
                        };
                        queue.write_buffer(&input.uniforms, 0, bytemuck::bytes_of(&layer));
                        let bg =
                            input
                                .sampled
                                .of(device, kit, &before[input.from], &input.uniforms);
                        pass.set_pipeline(kit.mix_pipeline(input.blend));
                        pass.set_bind_group(0, bg, &[]);
                        pass.draw(0..3, 0..1); // fullscreen triangle
                    }
                }
            }
        }
    }
}

/// A picture's quad — `(fit, place, scale, alpha)` — contained in its [`Fit`]
/// box, scaled, placed. Shared by stills and clips.
fn fit_quad(
    (fit, place, scale, alpha): (Fit, [f32; 2], f32, f32),
    size: [u32; 2],
    frame: [f32; 2],
) -> QuadUniforms {
    let unit = frame[0].min(frame[1]);
    let bounds = match fit {
        Fit::Unit => [1.0, 1.0],
        Fit::Frame => [frame[0] / unit, frame[1] / unit],
    };
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let scale = (bounds[0] / w).min(bounds[1] / h) * scale * 0.5;
    QuadUniforms {
        center: place,
        half: [w * scale, h * scale],
        alpha,
        _pad: [0.0; 3],
    }
}

/// Puts RGBA8 pixels (sRGB in the file, linear in the signal world: the sampler
/// decodes) into `into` — or into a new texture when there is none to refill.
fn upload_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    into: Option<&wgpu::Texture>,
    [width, height]: [u32; 2],
    rgba: &[u8],
) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = into.cloned().unwrap_or_else(|| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * width),
            rows_per_image: Some(height),
        },
        size,
    );
    texture
}

// ---------------------------------------------------------------------------
// Presenter — the stage's one pass: the final signal, through the warp, onto
// an output of some format.
// ---------------------------------------------------------------------------

struct Presenter {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    sampled: Sampled,
    warp: Warp,
    keep_alpha: bool,
}

impl Presenter {
    fn new(engine: &Engine, format: wgpu::TextureFormat, keep_alpha: bool) -> Self {
        let shader = engine
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("present.wgsl"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shaders/present.wgsl").into()),
            });
        Self {
            pipeline: bufferless_pipeline(
                &engine.device,
                &shader,
                &[&engine.kit.sampled_layout],
                format,
                None,
                "present pipeline",
            ),
            uniforms: uniform_buffer(
                &engine.device,
                &engine.queue,
                "warp uniforms",
                &WarpUniforms::zeroed(),
            ),
            sampled: Sampled::default(),
            warp: Warp::default(),
            keep_alpha,
        }
    }

    /// Draws the engine's last node into `view`. Outside the warped quad the
    /// output is black (or clear, when it keeps its alpha).
    fn present(
        &mut self,
        engine: &Engine,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        // `[x, y, width, height]` in pixels: draw into this part of `view` only.
        viewport: Option<[f32; 4]>,
    ) {
        let clear = if self.keep_alpha {
            wgpu::Color::TRANSPARENT
        } else {
            wgpu::Color::BLACK
        };
        let mut pass = pass::begin(encoder, view, "present pass", clear);
        let Some(picture) = engine.nodes.last() else {
            return;
        };
        let warp = WarpUniforms {
            rows: self.warp.rows(),
            feather: self.warp.feather,
            keep_alpha: if self.keep_alpha { 1.0 } else { 0.0 },
            _pad: [0.0; 2],
        };
        engine
            .queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&warp));
        let bg = self
            .sampled
            .of(&engine.device, &engine.kit, picture, &self.uniforms);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bg, &[]);
        if let Some([x, y, width, height]) = viewport {
            pass.set_viewport(x, y, width.max(1.0), height.max(1.0), 0.0, 1.0);
        }
        pass.draw(0..6, 0..1);
    }
}

// ---------------------------------------------------------------------------
// Overlay — the one seam for front-ends drawn over a running sketch (the
// tweak panel today; a node editor or debug HUD tomorrow). The core knows
// this trait and nothing else: no UI library ever touches the engine.
// ---------------------------------------------------------------------------

pub(crate) trait Overlay {
    /// Sees window events before the scene does. Return true to consume one
    /// (e.g. the pointer is over a slider).
    fn event(&mut self, window: &Window, event: &winit::event::WindowEvent) -> bool;
    /// Draws over the finished frame.
    fn frame(&mut self, ctx: OverlayFrame<'_>);
}

/// Everything an overlay may touch, for exactly one frame.
#[cfg_attr(not(feature = "tweak"), allow(dead_code))] // read only by overlays
pub(crate) struct OverlayFrame<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub view: &'a wgpu::TextureView,
    pub size_px: [u32; 2],
    pub window: &'a Window,
}

// ---------------------------------------------------------------------------
// State — the engine, presenting to a window.
// ---------------------------------------------------------------------------

pub(crate) struct State {
    engine: Engine,
    presenter: Presenter,
    overlay: Option<Box<dyn Overlay>>,
    /// A picture of a fixed size of its own (a face): the window may be any
    /// shape, the warp lands the picture in it. `false`: the picture *is* the
    /// window, and follows its size.
    fixed_picture: bool,
    /// The output's declared shape (width / height). A keystone's corners are
    /// fractions of *that*; on a screen of another shape (a laptop gone
    /// fullscreen) the output is letterboxed rather than stretched, or the
    /// calibration would lie.
    output_aspect: f32,
}

impl State {
    /// `picture`: render at this size whatever the window's (see
    /// [`Show::picture`](crate::shell::Show)); `None` renders at the window's.
    pub(crate) fn new(
        cx: &vybe_window::Context,
        recipe: Recipe,
        picture: Option<[u32; 2]>,
        output: [f32; 2],
    ) -> Self {
        let [width, height] = cx.size();
        let [picture_w, picture_h] = picture.unwrap_or([width, height]);
        let mut engine = Engine::new(
            cx.device().clone(),
            cx.queue().clone(),
            picture_w.max(1),
            picture_h.max(1),
        );
        engine.set_recipe(recipe);
        let presenter = Presenter::new(&engine, cx.format(), false);

        Self {
            fixed_picture: picture.is_some(),
            output_aspect: output[0] / output[1].max(1.0),
            engine,
            presenter,
            overlay: None,
        }
    }

    /// Attaches a front-end drawn over the running sketch.
    #[cfg_attr(not(feature = "tweak"), allow(dead_code))]
    pub(crate) fn set_overlay(&mut self, overlay: Box<dyn Overlay>) {
        self.overlay = Some(overlay);
    }

    /// Routes a window event to the overlay first. Returns true when consumed.
    pub(crate) fn overlay_event(
        &mut self,
        window: &Window,
        event: &winit::event::WindowEvent,
    ) -> bool {
        match &mut self.overlay {
            Some(overlay) => overlay.event(window, event),
            None => false,
        }
    }

    pub(crate) fn engine(&mut self) -> &mut Engine {
        &mut self.engine
    }

    pub(crate) fn set_warp(&mut self, warp: Warp) {
        self.presenter.warp = warp;
    }

    /// The window has a new size, in pixels.
    pub(crate) fn resize(&mut self, [width, height]: [u32; 2]) {
        if !self.fixed_picture {
            self.engine.resize(width, height);
        }
    }

    /// The pointer moved: returns where, in scene space, and feeds the mouse
    /// signal unless `hold` (an overlay owns the pointer right now).
    pub(crate) fn pointer(
        &mut self,
        position: winit::dpi::PhysicalPosition<f64>,
        hold: bool,
    ) -> [f32; 2] {
        let scene = self.engine.to_scene(position.x as f32, position.y as f32);
        if !hold {
            self.engine.mouse = scene;
        }
        scene
    }

    /// The mouse signal at rest: far away, so proximity effects go quiet when
    /// the cursor leaves the window (matches the start-up state).
    pub(crate) fn rest_mouse(&mut self) {
        self.engine.mouse = [1e9, 1e9];
    }

    /// Draws into a frame of the window, which is shown when it is handed back.
    pub(crate) fn render(&mut self, frame: &mut vybe_window::Frame<'_>, time: f32, dt: f32) {
        let (encoder, screen) = (&mut frame.encoder, &frame.view);
        self.engine.render(encoder, time, dt);
        let [w, h] = frame.size.map(|side| side as f32);
        let viewport = self.fixed_picture.then(|| {
            let width = w.min(h * self.output_aspect);
            let height = width / self.output_aspect;
            [(w - width) * 0.5, (h - height) * 0.5, width, height]
        });
        self.presenter
            .present(&self.engine, encoder, screen, viewport);

        // The overlay (if any) draws last, over the finished frame.
        if let Some(overlay) = &mut self.overlay {
            overlay.frame(OverlayFrame {
                device: &self.engine.device,
                queue: &self.engine.queue,
                encoder,
                view: screen,
                size_px: frame.size,
                window: frame.cx.window(),
            });
        }
    }
}

// ---------------------------------------------------------------------------
// Headless — the engine, presenting to a frame that can be read back. No
// window, no surface: what `vybe render` and the pixel-diff tests stand on.
// ---------------------------------------------------------------------------

pub(crate) struct Headless {
    engine: Engine,
    presenter: Presenter,
    /// The output — the picture's own size may differ (see [`Headless::new`]).
    capture: Capture,
}

impl Headless {
    /// `width × height` is the output. `picture`: render at this size instead,
    /// and let the warp land it in the output (`None`: the picture is the
    /// output). `keep_alpha`: frames keep their transparency (a PNG sequence
    /// another patch will layer) instead of landing on black.
    pub(crate) fn new(
        width: u32,
        height: u32,
        picture: Option<[u32; 2]>,
        keep_alpha: bool,
    ) -> Self {
        let instance = wgpu::Instance::default();
        let (_, device, queue) = pollster::block_on(vybe_core::device::request(&instance, None));
        Self::on(device, queue, [width, height], picture, keep_alpha)
    }

    /// [`Headless::new`] on a device the caller opened.
    fn on(
        device: wgpu::Device,
        queue: wgpu::Queue,
        [width, height]: [u32; 2],
        picture: Option<[u32; 2]>,
        keep_alpha: bool,
    ) -> Self {
        let capture = Capture::new(&device, width, height);

        let [width, height] = capture.size();
        let [picture_w, picture_h] = picture.unwrap_or([width, height]);
        let engine = Engine::new(device, queue, picture_w.max(1), picture_h.max(1));
        let presenter = Presenter::new(&engine, Capture::FORMAT, keep_alpha);
        Self {
            engine,
            presenter,
            capture,
        }
    }

    pub(crate) fn engine(&mut self) -> &mut Engine {
        &mut self.engine
    }

    pub(crate) fn set_warp(&mut self, warp: Warp) {
        self.presenter.warp = warp;
    }

    /// Renders the frame at `time`; with `capture`, reads it back. Every frame
    /// must be rendered even when only some are kept — a feedback loop is the
    /// sum of its past.
    pub(crate) fn render(&mut self, time: f32, dt: f32, capture: bool) -> Option<Pixels> {
        let mut encoder =
            self.engine
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("headless frame"),
                });
        self.engine.render(&mut encoder, time, dt);
        self.presenter
            .present(&self.engine, &mut encoder, self.capture.view(), None);
        if capture {
            self.capture.copy(&mut encoder);
        }
        self.engine.queue.submit(Some(encoder.finish()));
        if !capture {
            return None;
        }
        let [width, height] = self.capture.size();
        Some(Pixels {
            width,
            height,
            rgba: self.capture.read(&self.engine.device),
        })
    }
}

// ---------------------------------------------------------------------------
// Builders — turn recipe data into GPU resources.
// ---------------------------------------------------------------------------

/// The point-cloud pass: one compute pass moves the particles and adds the light
/// of each to the pixels it covers, in a buffer; a full-screen draw paints that
/// buffer. No triangle is made for a particle, which is what lets millions of
/// them run. Self-contained (owns its buffers and pipelines), it renders into a
/// signal texture like every other node — the rule that everything composes,
/// made literal.
struct PointsPass {
    step_pipeline: wgpu::ComputePipeline,
    splat_pipeline: wgpu::ComputePipeline,
    paint_pipeline: wgpu::RenderPipeline,
    compute_frame_bg: wgpu::BindGroup, // frame block, visible to compute
    step_particles_bg: wgpu::BindGroup, // storage, read_write
    splat_particles_bg: wgpu::BindGroup, // storage, read-only
    forces_bg: wgpu::BindGroup,        // the force stack (static uniform)
    forces_uniforms: wgpu::Buffer,     // kept so a tuned force can rewrite it
    paint_bg: wgpu::BindGroup,
    compute_paint_bg: wgpu::BindGroup,
    paint_uniforms: wgpu::Buffer, // kept so a tuned hue can rewrite it
    light: Light,
    /// What the sketch asked for, and what the machine holds of it.
    count: u32,
    alive: u32,
}

/// The light of a cloud on each pixel: as large as the picture, so it is made
/// again when the picture changes size.
struct Light {
    layouts: [wgpu::BindGroupLayout; 2], // to add to it, and to read it
    buffer: wgpu::Buffer,
    add_bg: wgpu::BindGroup,
    read_bg: wgpu::BindGroup,
}

impl Light {
    fn new(
        device: &wgpu::Device,
        layouts: &[wgpu::BindGroupLayout; 2],
        width: u32,
        height: u32,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloud light"),
            size: u64::from(width) * u64::from(height) * 4,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layouts: layouts.clone(),
            add_bg: whole_buffer(device, &layouts[0], &buffer, "cloud light, added to"),
            read_bg: whole_buffer(device, &layouts[1], &buffer, "cloud light, read"),
            buffer,
        }
    }
}

/// A bind group of one buffer, all of it, at binding 0.
fn whole_buffer(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    label: &str,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

/// Particles one workgroup takes, as `particles.wgsl` and `splat.wgsl` say it.
const PARTICLES_AT_ONCE: u32 = 256;

/// How many particles a device can hold and step in one dispatch.
fn most_particles(limits: &wgpu::Limits) -> u32 {
    let bytes = limits
        .max_storage_buffer_binding_size
        .min(limits.max_buffer_size);
    let held = (bytes / size_of::<Particle>() as u64).min(u64::from(u32::MAX)) as u32;
    held.min(limits.max_compute_workgroups_per_dimension * PARTICLES_AT_ONCE)
}

impl PointsPass {
    /// Step the cloud, then draw it into `target` (cleared to `clear`). The
    /// draw reads `frame_bg` for the size of the picture; the compute passes
    /// read their own.
    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        frame_bg: &wgpu::BindGroup,
        clear: wgpu::Color,
    ) {
        encoder.clear_buffer(&self.light.buffer, 0, None);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("particles"),
                timestamp_writes: None,
            });
            let groups = self.alive.div_ceil(PARTICLES_AT_ONCE);
            pass.set_pipeline(&self.step_pipeline);
            pass.set_bind_group(0, &self.compute_frame_bg, &[]);
            pass.set_bind_group(1, &self.step_particles_bg, &[]);
            pass.set_bind_group(2, &self.forces_bg, &[]);
            pass.dispatch_workgroups(groups, 1, 1);
            pass.set_pipeline(&self.splat_pipeline);
            pass.set_bind_group(1, &self.splat_particles_bg, &[]);
            pass.set_bind_group(2, &self.compute_paint_bg, &[]);
            pass.set_bind_group(3, &self.light.add_bg, &[]);
            pass.dispatch_workgroups(groups, 1, 1);
        }
        let mut pass = pass::begin(encoder, target, "points pass", clear);
        pass.set_pipeline(&self.paint_pipeline);
        pass.set_bind_group(0, frame_bg, &[]);
        pass.set_bind_group(1, &self.light.read_bg, &[]);
        pass.set_bind_group(2, &self.paint_bg, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Build a [`PointsPass`]: seeds the buffer and wires the step, the splat and
/// the draw. The draw is additive so the crowd glows within its own texture.
#[allow(clippy::too_many_arguments)]
fn build_points(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    frame_uniforms: &wgpu::Buffer,
    kit: &Kit,
    [width, height]: [u32; 2],
    count: u32,
    forces: Vec<Force>,
    paint: CloudPaint,
) -> PointsPass {
    // The particle state buffer, seeded once on the CPU, then owned by the GPU
    // (the compute step reads and writes it every frame).
    assert!(
        vybe_core::device::computes(device),
        "Particles need a GPU that runs compute shaders, and this one only draws."
    );
    let alive = count.min(most_particles(&device.limits()));
    let seed = seed_particles(alive);
    let particles = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("particles"),
        size: std::mem::size_of_val(seed.as_slice()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&particles, 0, bytemuck::cast_slice(&seed));

    // One buffer at binding 0: every group of this pass is that.
    let layout = |ty, visibility, label: &str| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility,
                ty: wgpu::BindingType::Buffer {
                    ty,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        })
    };
    use wgpu::BufferBindingType::{Storage, Uniform};
    use wgpu::ShaderStages;
    let uniform_layout = layout(Uniform, ShaderStages::COMPUTE, "cloud uniform");
    let write_layout = layout(
        Storage { read_only: false },
        ShaderStages::COMPUTE,
        "cloud storage, written",
    );
    let read_layout = layout(
        Storage { read_only: true },
        ShaderStages::COMPUTE,
        "cloud storage, read",
    );
    let light_layout = layout(
        Storage { read_only: true },
        ShaderStages::FRAGMENT,
        "cloud light, read",
    );

    let forces_uniforms = uniform_buffer(device, queue, "forces", &encode_forces(&forces));
    let paint_uniforms = uniform_buffer(
        device,
        queue,
        "cloud paint",
        &PaintUniforms::new(paint, alive),
    );

    let compute = |label: &str, code: &str, entry: &str, groups: &[&wgpu::BindGroupLayout]| {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        });
        let groups: Vec<_> = groups.iter().map(|group| Some(*group)).collect();
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        })
    };
    let step_pipeline = compute(
        "particles.wgsl",
        include_str!("shaders/particles.wgsl"),
        "step",
        &[&uniform_layout, &write_layout, &uniform_layout],
    );
    let splat_pipeline = compute(
        "splat.wgsl",
        include_str!("shaders/splat.wgsl"),
        "splat",
        &[
            &uniform_layout,
            &read_layout,
            &uniform_layout,
            &write_layout,
        ],
    );

    let points_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("points.wgsl"),
        source: wgpu::ShaderSource::Wgsl(
            concat!(
                include_str!("shaders/color.wgsl"),
                include_str!("shaders/points.wgsl")
            )
            .into(),
        ),
    });
    let paint_pipeline = bufferless_pipeline(
        device,
        &points_shader,
        &[&kit.frame_layout, &light_layout, &kit.knobs_layout],
        SIGNAL_FORMAT,
        Some(additive_blend()),
        "points pipeline",
    );

    PointsPass {
        step_pipeline,
        splat_pipeline,
        paint_pipeline,
        compute_frame_bg: whole_buffer(device, &uniform_layout, frame_uniforms, "cloud frame"),
        step_particles_bg: whole_buffer(device, &write_layout, &particles, "particles rw"),
        splat_particles_bg: whole_buffer(device, &read_layout, &particles, "particles ro"),
        forces_bg: whole_buffer(device, &uniform_layout, &forces_uniforms, "forces"),
        forces_uniforms,
        paint_bg: whole_buffer(device, &kit.knobs_layout, &paint_uniforms, "cloud paint"),
        compute_paint_bg: whole_buffer(device, &uniform_layout, &paint_uniforms, "cloud paint"),
        paint_uniforms,
        light: Light::new(device, &[write_layout, light_layout], width, height),
        count,
        alive,
    }
}

/// One uniform buffer + bind group per stroke. Values arrive via
/// [`ShapePass::refresh`], every frame.
fn build_strokes(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    count: usize,
) -> Vec<StrokeDraw> {
    (0..count)
        .map(|_| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("stroke uniforms"),
                size: std::mem::size_of::<StrokeUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("stroke bind group"),
                layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            StrokeDraw { buffer, bind_group }
        })
        .collect()
}

/// The compositor's blend state for a [`Blend`] mode. Signal textures are
/// premultiplied (geometry drawn with alpha onto transparent black), which is
/// what lets `over` read straight off them: `src + dst*(1 - src.a)`.
fn blend_state(blend: Blend) -> wgpu::BlendState {
    match blend {
        Blend::Add => additive_blend(),
        Blend::Over => over_blend(),
    }
}

fn make_signal_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    label: &str,
) -> wgpu::TextureView {
    target::sampled(device, width, height, SIGNAL_FORMAT, label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cloud_is_as_large_as_the_device_holds_and_no_larger() {
        let mut limits = wgpu::Limits::default();
        let bytes = u64::from(most_particles(&limits)) * size_of::<Particle>() as u64;
        assert!(bytes <= limits.max_storage_buffer_binding_size);
        // With all the memory it wants, one dispatch is what bounds it.
        limits.max_buffer_size = u64::MAX;
        limits.max_storage_buffer_binding_size = u64::MAX;
        assert_eq!(most_particles(&limits), 65_535 * PARTICLES_AT_ONCE);
    }

    #[test]
    fn the_light_of_a_whole_cloud_fits_one_pixel() {
        for alive in [1, 80_000, 4_000_000, 65_535 * PARTICLES_AT_ONCE] {
            let light = PaintUniforms::new(CloudPaint::default(), alive).light;
            assert!(light >= 1.0);
            assert!(f64::from(light) * f64::from(alive) <= f64::from(u32::MAX));
        }
    }

    #[test]
    fn the_paint_of_a_cloud_takes_any_number() {
        for value in [f32::NAN, f32::INFINITY, -1.0] {
            let paint = CloudPaint {
                size: value,
                alpha: value,
                ..Default::default()
            };
            let paint = PaintUniforms::new(paint, 1);
            assert!((0.0..=0.05).contains(&paint.size));
            assert!((0.0..=1.0).contains(&paint.alpha));
        }
    }

    /// All but the particles, which are compute and need more than this floor.
    #[test]
    fn what_a_sketch_draws_with_runs_on_webgl2() {
        for (name, source) in [
            (
                "shape",
                concat!(
                    include_str!("shaders/color.wgsl"),
                    include_str!("shaders/shape.wgsl")
                ),
            ),
            ("feedback", include_str!("shaders/feedback.wgsl")),
            ("composite", include_str!("shaders/composite.wgsl")),
            ("image", include_str!("shaders/image.wgsl")),
            ("present", include_str!("shaders/present.wgsl")),
        ] {
            if let Err(why) = vybe_core::floor::check(source) {
                panic!("{name}: {why}");
            }
        }
    }

    #[test]
    fn a_loop_is_as_bright_on_a_faster_screen() {
        use crate::sugar::{Flatten, Swirl, circle};
        use vybe_core::device;

        let instance = wgpu::Instance::default();
        if pollster::block_on(device::try_request(&instance, None)).is_err() {
            eprintln!("no GPU here: not checked");
            return;
        }
        let [slow, fast] = [60_u32, 240].map(|rate| {
            let mut gpu = Headless::new(64, 64, None, false);
            let still = Swirl {
                decay: 0.001,
                angle: 0.0,
                scale: 1.0,
            };
            let faint = circle(0.3).alpha(0.04).render().feedback(still);
            gpu.engine().set_recipe(faint.flatten());
            let rate = rate as f32;
            let frames = (0..=rate as u32).map(|i| gpu.render(i as f32 / rate, 1.0 / rate, true));
            let shown = frames.last().flatten().expect("captured").rgba;
            i32::from(shown[(32 * 64 + 32) * 4])
        });
        assert!((40..220).contains(&slow), "{slow}");
        assert!((slow - fast).abs() <= 12, "{slow} at 60, {fast} at 240");
    }

    #[test]
    fn a_device_at_the_floor_draws_the_same_picture() {
        use crate::sugar::{Flatten, Swirl, circle, layers, line};
        use vybe_core::device;

        let instance = wgpu::Instance::default();
        let Ok((adapter, whole, queue)) = pollster::block_on(device::try_request(&instance, None))
        else {
            eprintln!("no GPU here: not checked");
            return;
        };
        let floor = wgpu::Limits::downlevel_webgl2_defaults();
        let floor = pollster::block_on(device::open(&adapter, floor)).expect("the least there is");
        let [rich, poor] = [(whole, queue), floor].map(|(device, queue)| {
            let mut gpu = Headless::on(device, queue, [160, 90], None, false);
            let looped = circle(0.2).render().feedback(Swirl::default());
            gpu.engine()
                .set_recipe(layers([looped, line((-0.7, 0.3), (0.7, 0.3)).render()]).flatten());
            let frames = (0..5).map(|i| gpu.render(i as f32 / 60.0, 1.0 / 60.0, true));
            frames.last().flatten().expect("captured").rgba
        });
        assert!(rich.chunks(4).any(|pixel| pixel[0] > 100), "it drew");
        assert!(rich == poor, "the floor draws another picture");
    }
}
