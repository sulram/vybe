// Paint shared by every world that takes a hue. Joined in front of the shaders
// that use it (WGSL has no include), so the colour wheel has one home.

// Hue (degrees) + saturation + value -> RGB.
fn hsv2rgb(h: f32, s: f32, v: f32) -> vec3<f32> {
    let p = abs(fract(vec3<f32>(h / 360.0) + vec3<f32>(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0);
    return v * mix(vec3<f32>(1.0), clamp(p - 1.0, vec3<f32>(0.0), vec3<f32>(1.0)), s);
}

