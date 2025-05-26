#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view // Gives you e.g. view.view_from_world [vec4<f32>; 4] and view.projection_transform [mat4x4<f32>]
// Using fragment.shader_defs.push (from Rust Material.specialize function) you can access shader definitions in your shader code.
#import bevy_pbr::pbr_bindings


// impl Material for CustomMaterial {
//     fn fragment_shader() -> ShaderRef {
//         SHADER_ASSET_PATH.into()
//     }

//     fn specialize(
//         _pipeline: &MaterialPipeline<Self>,
//         descriptor: &mut RenderPipelineDescriptor,
//         _layout: &MeshVertexBufferLayoutRef,
//         key: MaterialPipelineKey<Self>,
//     ) -> Result<(), SpecializedMeshPipelineError> {
//         if key.bind_group_data.is_red {
//             let fragment = descriptor.fragment.as_mut().unwrap();
//             fragment.shader_defs.push("IS_RED".into());
//         }
//         Ok(())
//     }
// }

// // This is the struct that will be passed to your shader
// #[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
// #[bind_group_data(CustomMaterialKey)]
// struct CustomMaterial {
//     #[uniform(0)]
//     color: LinearRgba,
//     is_red: bool,
// }

// // This key is used to identify a specific permutation of this material pipeline.
// // In this case, we specialize on whether or not to configure the "IS_RED" shader def.
// // Specialization keys should be kept as small / cheap to hash as possible,
// // as they will be used to look up the pipeline for each drawn entity with this material type.
// #[derive(Eq, PartialEq, Hash, Clone)]
// struct CustomMaterialKey {
//     is_red: bool,
// }

// impl From<&CustomMaterial> for CustomMaterialKey {
//     fn from(material: &CustomMaterial) -> Self {
//         Self {
//             is_red: material.is_red,
//         }
//     }
// }
#import bevy_pbr::mesh_functions::{get_world_from_local, mesh_position_local_to_clip}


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

// #define_import_path bevy_pbr::forward_io
// struct Vertex {
//     @builtin(instance_index) instance_index: u32,
// #ifdef VERTEX_POSITIONS
//     @location(0) position: vec3<f32>,
// #endif
// #ifdef VERTEX_NORMALS
//     @location(1) normal: vec3<f32>,
// #endif
// #ifdef VERTEX_UVS_A
//     @location(2) uv: vec2<f32>,
// #endif
// #ifdef VERTEX_UVS_B
//     @location(3) uv_b: vec2<f32>,
// #endif
// #ifdef VERTEX_TANGENTS
//     @location(4) tangent: vec4<f32>,
// #endif
// #ifdef VERTEX_COLORS
//     @location(5) color: vec4<f32>,
// #endif
// #ifdef SKINNED
//     @location(6) joint_indices: vec4<u32>,
//     @location(7) joint_weights: vec4<f32>,
// #endif
// #ifdef MORPH_TARGETS
//     @builtin(vertex_index) index: u32,
// #endif
// };

// struct VertexOutput {
//     // This is `clip position` when the struct is used as a vertex stage output
//     // and `frag coord` when used as a fragment stage input
//     @builtin(position) position: vec4<f32>,
//     @location(0) world_position: vec4<f32>,
//     @location(1) world_normal: vec3<f32>,
// #ifdef VERTEX_UVS_A
//     @location(2) uv: vec2<f32>,
// #endif
// #ifdef VERTEX_UVS_B
//     @location(3) uv_b: vec2<f32>,
// #endif
// #ifdef VERTEX_TANGENTS
//     @location(4) world_tangent: vec4<f32>,
// #endif
// #ifdef VERTEX_COLORS
//     @location(5) color: vec4<f32>,
// #endif
// #ifdef VERTEX_OUTPUT_INSTANCE_INDEX
//     @location(6) @interpolate(flat) instance_index: u32,
// #endif
// #ifdef VISIBILITY_RANGE_DITHER
//     @location(7) @interpolate(flat) visibility_range_dither: i32,
// #endif
// }

// struct FragmentOutput {
//     @location(0) color: vec4<f32>,
// }
#import bevy_pbr::forward_io::VertexOutput


// Gives you e.g. view.view_from_world [vec4<f32>; 4] and view.projection_transform [mat4x4<f32>]; NOTE: view is a bound group variable, so you need to take that into account when writing your own bindings (the offset).
#import bevy_pbr::mesh_view_bindings::view

// #define_import_path bevy_pbr::pbr_bindings

// #import bevy_pbr::pbr_types::StandardMaterial
// #ifdef BINDLESS
// struct StandardMaterialBindings {
//     material: u32,                      // 0
//     base_color_texture: u32,            // 1
//     base_color_sampler: u32,            // 2
//     emissive_texture: u32,              // 3
//     emissive_sampler: u32,              // 4
//     metallic_roughness_texture: u32,    // 5
//     metallic_roughness_sampler: u32,    // 6
//     occlusion_texture: u32,             // 7
//     occlusion_sampler: u32,             // 8
//     normal_map_texture: u32,            // 9
//     normal_map_sampler: u32,            // 10
//     depth_map_texture: u32,             // 11
//     depth_map_sampler: u32,             // 12
//     anisotropy_texture: u32,            // 13
//     anisotropy_sampler: u32,            // 14
//     specular_transmission_texture: u32, // 15
//     specular_transmission_sampler: u32, // 16
//     thickness_texture: u32,             // 17
//     thickness_sampler: u32,             // 18
//     diffuse_transmission_texture: u32,  // 19
//     diffuse_transmission_sampler: u32,  // 20
//     clearcoat_texture: u32,             // 21
//     clearcoat_sampler: u32,             // 22
//     clearcoat_roughness_texture: u32,   // 23
//     clearcoat_roughness_sampler: u32,   // 24
//     clearcoat_normal_texture: u32,      // 25
//     clearcoat_normal_sampler: u32,      // 26
//     specular_texture: u32,              // 27
//     specular_sampler: u32,              // 28
//     specular_tint_texture: u32,         // 29
//     specular_tint_sampler: u32,         // 30
// }

// @group(2) @binding(0) var<storage> material_indices: array<StandardMaterialBindings>;
// @group(2) @binding(10) var<storage> material_array: array<StandardMaterial>;

// #else   // BINDLESS

// @group(2) @binding(0) var<uniform> material: StandardMaterial;
// @group(2) @binding(1) var base_color_texture: texture_2d<f32>;
// @group(2) @binding(2) var base_color_sampler: sampler;
// @group(2) @binding(3) var emissive_texture: texture_2d<f32>;
// @group(2) @binding(4) var emissive_sampler: sampler;
// @group(2) @binding(5) var metallic_roughness_texture: texture_2d<f32>;
// @group(2) @binding(6) var metallic_roughness_sampler: sampler;
// @group(2) @binding(7) var occlusion_texture: texture_2d<f32>;
// @group(2) @binding(8) var occlusion_sampler: sampler;
// @group(2) @binding(9) var normal_map_texture: texture_2d<f32>;
// @group(2) @binding(10) var normal_map_sampler: sampler;
// @group(2) @binding(11) var depth_map_texture: texture_2d<f32>;
// @group(2) @binding(12) var depth_map_sampler: sampler;

// #ifdef PBR_ANISOTROPY_TEXTURE_SUPPORTED
// @group(2) @binding(13) var anisotropy_texture: texture_2d<f32>;
// @group(2) @binding(14) var anisotropy_sampler: sampler;
// #endif  // PBR_ANISOTROPY_TEXTURE_SUPPORTED

// #ifdef PBR_TRANSMISSION_TEXTURES_SUPPORTED
// @group(2) @binding(15) var specular_transmission_texture: texture_2d<f32>;
// @group(2) @binding(16) var specular_transmission_sampler: sampler;
// @group(2) @binding(17) var thickness_texture: texture_2d<f32>;
// @group(2) @binding(18) var thickness_sampler: sampler;
// @group(2) @binding(19) var diffuse_transmission_texture: texture_2d<f32>;
// @group(2) @binding(20) var diffuse_transmission_sampler: sampler;
// #endif  // PBR_TRANSMISSION_TEXTURES_SUPPORTED

// #ifdef PBR_MULTI_LAYER_MATERIAL_TEXTURES_SUPPORTED
// @group(2) @binding(21) var clearcoat_texture: texture_2d<f32>;
// @group(2) @binding(22) var clearcoat_sampler: sampler;
// @group(2) @binding(23) var clearcoat_roughness_texture: texture_2d<f32>;
// @group(2) @binding(24) var clearcoat_roughness_sampler: sampler;
// @group(2) @binding(25) var clearcoat_normal_texture: texture_2d<f32>;
// @group(2) @binding(26) var clearcoat_normal_sampler: sampler;
// #endif  // PBR_MULTI_LAYER_MATERIAL_TEXTURES_SUPPORTED

// #ifdef PBR_SPECULAR_TEXTURES_SUPPORTED
// @group(2) @binding(27) var specular_texture: texture_2d<f32>;
// @group(2) @binding(28) var specular_sampler: sampler;
// @group(2) @binding(29) var specular_tint_texture: texture_2d<f32>;
// @group(2) @binding(30) var specular_tint_sampler: sampler;
// #endif  // PBR_SPECULAR_TEXTURES_SUPPORTED

// #endif  // BINDLESS
#import bevy_pbr::pbr_bindings




// we can import items from shader modules in the assets folder with a quoted path
// #import "shaders/custom_material_import.wgsl"::COLOR_MULTIPLIER

@group(2) @binding(0) var<uniform> material_color: vec4<f32>;
@group(2) @binding(1) var material_color_texture: texture_2d<f32>;
@group(2) @binding(2) var material_color_sampler: sampler;

@fragment
fn fragment(
    mesh: VertexOutput,
) -> @location(0) vec4<f32> {
    return material_color * textureSample(material_color_texture, material_color_sampler, mesh.uv) * vec4<f32>(1.0, 1.0, 0.5, 0.5);
}