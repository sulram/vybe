// Point paint: the light the splat added up on each pixel, in the cloud's colour.
// The whole cloud is one full-screen draw, whatever its count.

struct Frame {
    resolution: vec2<f32>,
    mouse: vec2<f32>,
    time: f32,
    dt: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> frame: Frame;

@group(1) @binding(0) var<storage, read> light: array<u32>;

// group(2): the cloud's paint. `sat` 0 = white (unpainted).
struct Paint {
    hue: f32,       // degrees on the color wheel
    hue_drift: f32, // degrees per second
    sat: f32,
    light: f32,     // what a full point adds to a pixel
    size: f32,
    alpha: f32,
};

@group(2) @binding(0) var<uniform> paint: Paint;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) color: vec3<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VsOut {
    var out: VsOut;
    out.pos = vec4<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
    out.color = hsv2rgb(paint.hue + paint.hue_drift * frame.time, paint.sat, 1.0);
    return out;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let pixel = vec2<u32>(in.pos.xy);
    let sum = f32(light[pixel.x + pixel.y * u32(frame.resolution.x)]) / paint.light;
    // Dimmed so that overlap reads as a glow gradient, not an instant white-out
    // (a dense cloud stacks many points per pixel).
    return vec4<f32>(in.color, 1.0) * sum * paint.alpha * 0.4;
}
