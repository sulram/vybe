// Splat (compute): every particle adds its light to the pixels it covers, in a
// buffer the size of the picture. A small quad costs the GPU its two triangles
// whatever its size; here a particle costs the pixels it touches and no more.
//
// Atomics add whole numbers, so the light is counted in units of 1/`paint.light`.

struct Frame {
    resolution: vec2<f32>,
    mouse: vec2<f32>,
    time: f32,
    dt: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> frame: Frame;

struct Particle {
    pos: vec2<f32>,
    vel: vec2<f32>,
};

@group(1) @binding(0) var<storage, read> particles: array<Particle>;

struct Paint {
    hue: f32,
    hue_drift: f32,
    sat: f32,
    light: f32,
    size: f32,
    alpha: f32,
};

@group(2) @binding(0) var<uniform> paint: Paint;

@group(3) @binding(0) var<storage, read_write> light: array<atomic<u32>>;

@compute @workgroup_size(256)
fn splat(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= arrayLength(&particles)) {
        return;
    }
    // Scene -> pixels: the shorter edge is one scene unit, y points up.
    let unit = min(frame.resolution.x, frame.resolution.y);
    // A point under a pixel wide is drawn a pixel wide and dimmer: it would slip
    // between the middles of the pixels.
    let wanted = max(paint.size, 0.0) * unit;
    let r = max(wanted, 1.0);
    let full = paint.light * min(wanted * wanted, 1.0);
    let center = 0.5 * frame.resolution + particles[gid.x].pos * vec2<f32>(unit, -unit);

    // The pixels whose middle lies within the point.
    let size = vec2<i32>(frame.resolution);
    let lo = max(vec2<i32>(ceil(center - r - 0.5)), vec2<i32>(0));
    let hi = min(vec2<i32>(floor(center + r - 0.5)), size - 1);
    for (var y = lo.y; y <= hi.y; y++) {
        for (var x = lo.x; x <= hi.x; x++) {
            // A soft round point: bright core fading to nothing at the rim.
            let d = length(vec2<f32>(vec2<i32>(x, y)) + 0.5 - center) / r;
            let units = u32((1.0 - smoothstep(0.0, 1.0, d)) * full + 0.5);
            if (units > 0u) {
                atomicAdd(&light[u32(x + y * size.x)], units);
            }
        }
    }
}
