// fn get_world_from_local(instance_index: u32) -> mat4x4<f32> {
//     return affine3_to_square(mesh[instance_index].world_from_local);
// }

// fn get_local_from_world(instance_index: u32) -> mat4x4<f32> {
// ...
// }

// fn get_previous_world_from_local(instance_index: u32) -> mat4x4<f32> {
//     return affine3_to_square(mesh[instance_index].previous_world_from_local);
// }

// It also includes functions such as mesh_position_local_to_world, mesh_position_local_to_clip, and mesh_position_normal_local_to_world
#import bevy_pbr::mesh_functions::{get_world_from_local, mesh_position_local_to_clip}
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::forward_io::FragmentOutput
#import bevy_pbr::mesh_view_bindings::view
#import bevy_pbr::pbr_bindings

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) data_back_pos: vec4<f32>,
    @location(2) data_near_pos: vec4<f32>,
    @location(3) data_far_pos: vec4<f32>,
    @location(4) @interpolate(flat) instance_index: u32,
};

struct RenderOutput {
    color: vec4<f32>,
    coord: vec3<f32>,
};

fn sample_vol(texcoord: vec3<f32>, sizef: vec3<f32>) -> vec4<f32> {
    // Assuming t_img is f32
    return textureSample(t_img, s_img, texcoord.xyz);
}

fn srgb2physical(color: vec3<f32>) -> vec3<f32> {
    let f = pow((color + 0.055) / 1.055, vec3<f32>(2.4));
    let t = color / 12.92;
    return select(f, t, color <= vec3<f32>(0.04045));
}


struct VolumeMaterialSettings {
    camera_world_position: vec3<f32>,
    inv_volume_model_matrix: mat4x4<f32>,
    volume_dimensions_voxels: vec3<f32>,
    step_size: f32,
    intensity_scale: f32,
    intensity_bias: f32
}

@group(2) @binding(0)
var <uniform> u_volume_material_settings: VolumeMaterialSettings;
@group(2) @binding(1)
var t_img: texture_3d<f32>;
@group(2) @binding(2)
var s_img: sampler;

@group(2) @binding(3)
var transfer_function: texture_1d<f32>;
@group(2) @binding(4)
var transfer_function_sampler: sampler;

@vertex
fn vertex(
    @builtin(vertex_index) vertex_index : u32,
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>
) -> Varyings {

    // Use the mesh's vertex position directly as the data_pos
    let data_pos = vec4<f32>(position, 1.0);


    // Sample position, and convert to world pos, and then to ndc
    let world_from_local = get_world_from_local(instance_index);
    let world_pos = world_from_local * data_pos;
    let ndc_pos = view.clip_from_world * world_pos;

    // Prepare inverse matrix
    let ndc_to_data = u_volume_material_settings.inv_volume_model_matrix * view.world_from_clip;

    var varyings: Varyings;

    // Store values for fragment shader
    varyings.position = vec4<f32>(ndc_pos);
    varyings.world_pos = vec3<f32>(world_pos.xyz);

    // The position on the face of the cube. We can say that it's the back face,
    // because we cull the front faces.
    // These positions are in data positions (voxels) rather than texcoords (0..1),
    // because distances make more sense in this space. In the fragment shader we
    // can consider it an isotropic volume, because any position, rotation,
    // and scaling of the volume is part of the world transform.
    varyings.data_back_pos = vec4<f32>(data_pos);

    // We calculate the NDC positions for the near and front clipping planes,
    // and transform these back to data coordinates. From these positions
    // we can construct the view vector in the fragment shader, which is then
    // resistant to perspective transforms. It also makes that if the camera
    // is inside the volume, only the part in front in rendered.
    // Note that the w component for these positions should be left intact.
    let ndc_pos1 = vec4<f32>(ndc_pos.xy, -ndc_pos.w, ndc_pos.w);
    let ndc_pos2 = vec4<f32>(ndc_pos.xy, ndc_pos.w, ndc_pos.w);
    varyings.data_near_pos = vec4<f32>(ndc_to_data * ndc_pos1);
    varyings.data_far_pos = vec4<f32>(ndc_to_data * ndc_pos2);

    varyings.instance_index = instance_index;

    return varyings;
}


@fragment
fn fragment(varyings: Varyings) -> FragmentOutput {

    // Get size of the volume
    let sizef = u_volume_material_settings.volume_dimensions_voxels;

    // Determine the stepsize as a float in pixels.
    // This value should be between ~ 0.1 and 1. Smaller values yield better
    // results at the cost of performance. With larger values you may miss
    // small structures (and corners of larger structures) because the step
    // may skip over them.
    // We could make this a user-facing property. But for now we scale between
    // 0.1 and 0.8 based on the (sqrt of the) volume size.
    // Using the step_size from the uniform instead
    let relative_step_size = u_volume_material_settings.step_size;

    // Positions in data coordinates
    let back_pos = varyings.data_back_pos.xyz / varyings.data_back_pos.w;
    let far_pos = varyings.data_far_pos.xyz / varyings.data_far_pos.w;
    let near_pos = varyings.data_near_pos.xyz / varyings.data_near_pos.w;

    // Calculate unit vector pointing in the view direction through this fragment.
    let view_ray = normalize(far_pos - near_pos);

    // Ray-box intersection (slab method)
    // Ray origin: near_pos (already in volume's local space)
    // Ray direction: view_ray (already in volume's local space)
    // Box min: vec3<f32>(-0.5, -0.5, -0.5)
    // Box max: vec3<f32>(0.5, 0.5, 0.5)

    let box_min = vec3<f32>(0.0, 0.0, 0.0);
    let box_max = sizef;

    var t_min_val = -1000000.0; // A very small number
    var t_max_val = 1000000.0;  // A very large number
    let epsilon = 1e-6; // Small epsilon for robustness

    for (var i = 0; i < 3; i = i + 1) {
        let inv_dir = 1.0 / (view_ray[i] + sign(view_ray[i]) * epsilon); // Add epsilon for robustness
        let t1 = (box_min[i] - near_pos[i]) * inv_dir;
        let t2 = (box_max[i] - near_pos[i]) * inv_dir;

        t_min_val = max(t_min_val, min(t1, t2));
        t_max_val = min(t_max_val, max(t1, t2));
    }

    // If t_min_val > t_max_val, no intersection or ray is going away from box
    if (t_min_val > t_max_val) {
        discard;
    }

    // If t_max_val < 0, box is behind ray origin
    if (t_max_val < 0.0) {
        discard;
    }

    // Clamp t_min_val to be at least 0 (start ray from origin if inside box)
    t_min_val = max(0.0, t_min_val);

    // Calculate actual entry and exit points in volume's local space
    let entry_point_local = near_pos + view_ray * t_min_val;
    let exit_point_local = near_pos + view_ray * t_max_val;

    // Calculate ray length inside the volume
    let ray_length = length(exit_point_local - entry_point_local);

    // Decide how many steps to take
    let nsteps = i32(ray_length / relative_step_size + 0.5);
    if( nsteps < 1 ) { discard; }

    // Convert entry_point_local to start_coord (texture coordinates)
    let start_coord = (entry_point_local * sizef + vec3<f32>(0.5, 0.5, 0.5)) / sizef;
    // Calculate step_coord based on the actual ray segment inside the volume
    let step_coord = ((exit_point_local * sizef - entry_point_local * sizef) / sizef) / f32(nsteps);

    // Render
    let render_out = raycast(sizef, nsteps, start_coord, step_coord);

    // Get world and ndc pos from the calculatex texture coordinate
    let data_pos = render_out.coord * sizef - vec3<f32>(0.5, 0.5, 0.5);
    let world_pos = get_world_from_local(varyings.instance_index) * vec4<f32>(data_pos, 1.0); // Using world_from_local to get to world space
    let ndc_pos = view.clip_from_world * world_pos;


    // Create fragment output.
    var out: FragmentOutput;
    out.color = render_out.color;
    // out.depth = ndc_pos.z / ndc_pos.w; // Depth calculation might need adjustment for Bevy

    return out;
}


// raycasting function for MIP rendering.
fn raycast(sizef: vec3<f32>, nsteps: i32, start_coord: vec3<f32>, step_coord: vec3<f32>) -> RenderOutput {
    let nstepsf = f32(nsteps);

    // Primary loop. The purpose is to find the approximate location where
    // the maximum is.
    var the_ref = -999999.0;
    var the_coord = start_coord;
    var the_value : vec4<f32>;
    for (var iter=0.0; iter<nstepsf; iter=iter+1.0) {
        let coord = start_coord + iter * step_coord;
        let value = sample_vol(coord, sizef);
        let reff = value.r;
        if (reff > the_ref) {
            the_ref = reff;
            the_coord = coord;
            the_value = value;
        }
    }

    // Secondary loop to close in on a more accurate position using
    // a divide-by-two approach.
    var substep_coord = step_coord;
    for (var iter2=0; iter2<4; iter2=iter2+1) {
        substep_coord = substep_coord * 0.5;
        let coord1 = the_coord - substep_coord;
        let coord2 = the_coord + substep_coord;
        let value1 = sample_vol(coord1, sizef);
        let value2 = sample_vol(coord2, sizef);
        let ref1 = value1.r;
        let ref2 = value2.r;
        if (ref1 >= the_ref) {  // deliberate larger-equal
            the_ref = ref1;
            the_coord = coord1;
            the_value = value1;
        } else if (ref2 > the_ref) {
            the_ref = ref2;
            the_coord = coord2;
            the_value = value2;
        }
    }

    // Apply the transfer function using the maximum intensity value
    let transfer_sample = textureSample(transfer_function, transfer_function_sampler, the_ref * u_volume_material_settings.intensity_scale + u_volume_material_settings.intensity_bias);
    let color = transfer_sample; // Assuming transfer function output is vec4<f32> (color + alpha)

    // Move to physical colorspace (linear photon count) so we can do math
    let physical_color = srgb2physical(color.rgb);
    let opacity = color.a; // Opacity is already in the transfer function alpha

    let out_color = vec4<f32>(physical_color, opacity);

    // Produce result
    var out: RenderOutput;
    out.color = out_color;
    out.coord = the_coord;
    return out;
}
