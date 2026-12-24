//! Random patterns that the shaders of the scenery share

fn random(cell: vec2<f32>) -> f32 {
    let p = fract(cell * vec2(0.1031, 0.1030));
    let q = p + dot(p, p.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

/// Smooth patches from 0 to 1, about one unit wide
fn noise(place: vec2<f32>) -> f32 {
    let cell = floor(place);
    let part = fract(place);
    let blend = part * part * (3.0 - 2.0 * part);
    return mix(
        mix(random(cell), random(cell + vec2(1.0, 0.0)), blend.x),
        mix(random(cell + vec2(0.0, 1.0)), random(cell + vec2(1.0, 1.0)), blend.x),
        blend.y,
    );
}
