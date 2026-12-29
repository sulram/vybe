// egui meshes over the finished frame. Vertices arrive in egui's coordinate
// space (points, y-down, origin top-left) with sRGB premultiplied colors; the
// vertex stage maps to clip space and the blend is premultiplied.

struct Uniforms {
    screen_size_points: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VsIn {
    @location(0) pos: vec2<f32>,   // points
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>, // sRGB, premultiplied (unorm from u8)
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>, // linear, premultiplied
};

fn srgb_to_linear(srgb: vec3<f32>) -> vec3<f32> {
    let cutoff = srgb < vec3<f32>(0.04045);
    let lower = srgb / 12.92;
    let higher = pow((srgb + 0.055) / 1.055, vec3<f32>(2.4));
    return select(higher, lower, cutoff);
}

@vertex
fn vs(in: VsIn) -> VsOut {
    var out: VsOut;
    out.pos = vec4<f32>(
        2.0 * in.pos.x / u.screen_size_points.x - 1.0,
        1.0 - 2.0 * in.pos.y / u.screen_size_points.y,
        0.0,
        1.0,
    );
    out.uv = in.uv;
    out.color = vec4<f32>(srgb_to_linear(in.color.rgb), in.color.a);
    return out;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    return in.color * textureSample(tex, samp, in.uv);
}

// Letters, icons and plain shapes, all in the atlas of the font. Light that is mixed
// thickens a light letter on dark and thins no dark one on light: a light one has its
// coverage bent to look as its font draws it. The colour and what it covers bend alike,
// so on a ground of its own colour a letter leaves no edge.
@fragment
fn fs_font(in: VsOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(tex, samp, in.uv).a;
    let light = dot(in.color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)) / max(in.color.a, 0.001);
    let bent = srgb_to_linear(vec3<f32>(coverage)).r;
    return in.color * mix(coverage, bent, sqrt(clamp(light, 0.0, 1.0)));
}
