//! Waves, foam and color of the sea. `in.uv.x` is the depth of the water.

import super::noise::noise;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

/// How far one wave tilts the surface at a place
fn wave(place: vec2<f32>, direction: vec2<f32>, length: f32, speed: f32) -> vec2<f32> {
    let phase = dot(place, direction) * 6.2832 / length + globals.time * speed;
    return direction * cos(phase);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let depth = max(in.uv.x, 0.0);
    let time = globals.time;
    // Bends the waves, so that they do not look like straight lines.
    let bend = vec2(noise(in.world_position.xz * 0.15), noise(in.world_position.zx * 0.15 + 40.0)) * 5.0;
    let place = in.world_position.xz + bend;

    var tilt = wave(place, vec2(0.80, 0.60), 7.0, 1.1) * 0.35;
    tilt += wave(place, vec2(-0.45, 0.89), 4.3, 1.5) * 0.30;
    tilt += wave(place, vec2(0.96, -0.28), 2.6, 2.1) * 0.25;
    tilt += wave(place, vec2(-0.71, -0.70), 1.4, 2.9) * 0.20;
    // Far waves are smaller than a pixel and would flicker.
    let distance = length(view.world_position.xyz - in.world_position.xyz);
    let strength = 0.10 / (1.0 + distance * 0.02);

    var pbr = pbr_input_from_standard_material(in, is_front);
    pbr.N = normalize(vec3(-tilt.x * strength, 1.0, -tilt.y * strength));

    let shallow = vec3(0.10, 0.52, 0.48);
    let middle = vec3(0.015, 0.25, 0.33);
    let deep = vec3(0.004, 0.065, 0.14);
    var color = mix(shallow, middle, smoothstep(0.1, 2.0, depth));
    color = mix(color, deep, smoothstep(1.5, 7.0, depth));
    var alpha = mix(0.35, 1.0, smoothstep(0.0, 2.2, depth));

    // Foam rolls onto the beach in lines and breaks up into patches.
    let patches = noise(in.world_position.xz * 2.2 + vec2(time * 0.25, -time * 0.2));
    let line = sin(depth * 9.0 + time * 1.2 + patches * 2.5) * 0.5 + 0.5;
    let near_beach = 1.0 - smoothstep(0.05, 0.75, depth);
    let edge = 1.0 - smoothstep(0.02, 0.16, depth + (patches - 0.5) * 0.12);
    let foam = clamp(max(edge, smoothstep(0.72, 0.95, line) * near_beach * patches * 1.3), 0.0, 1.0);

    pbr.material.base_color = vec4(mix(color, vec3(0.92), foam), mix(alpha, 0.95, foam));
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.9, foam);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
