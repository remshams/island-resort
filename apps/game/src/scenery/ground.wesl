//! Adds blades of grass and grains of sand to the colors of the ground mesh.

import super::noise::noise;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let place = in.world_position.xz;
    let distance = length(view.world_position.xyz - in.world_position.xyz);
    // Details that are smaller than a pixel would flicker.
    let near = 1.0 - smoothstep(20.0, 70.0, distance);
    let patches = noise(place * 0.45) - 0.5;
    let tufts = noise(place * 2.3 + 17.0) - 0.5;
    let blades = noise(place * vec2(13.0, 9.0)) - 0.5;
    let detail = patches * 0.35 + tufts * 0.35 + blades * 0.45 * near;

    var pbr = pbr_input_from_standard_material(in, is_front);
    // Sand has more red than green, and its grains differ less than grass.
    let sandy = smoothstep(-0.05, 0.1, in.color.r - in.color.g);
    pbr.material.base_color = vec4(in.color.rgb * (1.0 + detail * mix(1.0, 0.22, sandy)), 1.0);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
