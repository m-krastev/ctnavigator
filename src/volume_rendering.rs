// src/volume_rendering.rs
use crate::NiftiLoadingSystemSet; // Import the SystemSet from main.rs
use crate::nifti_loader::NiftiVolumeAsset;
use bevy::{
    asset::Handle,
    core_pipeline::core_3d::Camera3d,
    ecs::{
        query::{QueryData, QueryFilter},
        system::lifetimeless::{Read, SRes},
    },
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    platform::collections::hash_map::HashMap,
    prelude::*,
    reflect::TypePath,
    render::{
        camera::ExtractedCamera, // For camera position
        mesh::{MeshVertexBufferLayout, MeshVertexBufferLayoutRef}, // MeshVertexBufferLayoutRef might be needed for specialize
        render_asset::RenderAssetUsages,
        render_resource::*,
        view::{ExtractedView, ViewUniformOffset, ViewUniforms}, // For camera
    }, // Ensure these are imported for Image::new
};

// Component to tag the volume entity for easy querying
#[derive(Component, Debug)]
pub struct VolumeRenderedEntity;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Component)]
pub struct VolumeMaterial {
    #[uniform(0)]
    pub settings: VolumeMaterialSettings,

    #[texture(1, dimension = "3d")]
    #[sampler(2)]
    pub volume_texture: Handle<Image>,

    #[texture(3, dimension = "1d")]
    #[sampler(4)]
    pub transfer_function: Handle<Image>,
}

#[derive(ShaderType, Debug, Clone, Default)]
pub struct VolumeMaterialSettings {
    // Transformed to view space for stability, or use world + inverse view matrix in shader
    camera_world_position: Vec3,    // Camera's position in world space
    inv_volume_model_matrix: Mat4,  // Model matrix of the volume entity
    volume_dimensions_voxels: Vec3, // Dimensions of the volume in voxels
    step_size: f32, // Step size for raymarching, in texture coordinates (e.g., 1.0 / max_dim)
    intensity_scale: f32,
    intensity_bias: f32,
}

// Bevy Material trait implementation
impl Material for VolumeMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/volume_raymarch.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/volume_raymarch.wgsl".into()
    }

    // Enable alpha blending
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend // Or Add, Premultiplied, etc. depending on shader output
    }

    // Disable backface culling as the camera can be inside the volume
    fn specialize(
        _pipeline: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef, // Changed from Layout<ShaderDefVal>
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

// Plugin setup
pub struct VolumeRenderingPlugin;

impl Plugin for VolumeRenderingPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<VolumeMaterial>::default())
            .add_systems(Startup, setup_volume_entity.after(NiftiLoadingSystemSet))
            .add_systems(Update, update_volume_material_settings)
            ;
    }
}

// System to set up the volume entity once NIFTI data is available
fn setup_volume_entity(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut volume_materials: ResMut<Assets<VolumeMaterial>>,
    nifti_asset_option: Option<Res<NiftiVolumeAsset>>, // Use Option
) {
    let nifti_asset = match nifti_asset_option {
        Some(asset) => asset,
        None => {
            warn!("NiftiVolumeAsset not found. Skipping volume entity setup.");
            return;
        }
    };

    info!("Setting up volume entity for ray marching...");

    // 1. Create Bevy Image (3D texture) for the volume
    let volume_image_data_bytes = bytemuck::cast_slice(&nifti_asset.raw_data).to_vec();
    let mut volume_density_texture = Image::new(
        Extent3d {
            width: nifti_asset.dimensions.x,
            height: nifti_asset.dimensions.y,
            depth_or_array_layers: nifti_asset.dimensions.z,
        },
        TextureDimension::D3,
        volume_image_data_bytes,
        TextureFormat::R32Float,
        RenderAssetUsages::RENDER_WORLD, // Ensure usage includes binding
    );

    volume_density_texture.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Nearest, // No mipmaps for 3D data typically
        address_mode_u: ImageAddressMode::ClampToBorder, // Use ClampToBorder with transparent black for safety
        address_mode_v: ImageAddressMode::ClampToBorder,
        address_mode_w: ImageAddressMode::ClampToBorder,
        border_color: Some(bevy::image::ImageSamplerBorderColor::Zero),
        ..default()
    });
    let density_texture_handle = images.add(volume_density_texture);
    info!(
        "Volume texture handle created: {:?}",
        density_texture_handle.id()
    );

    // 2. Create a 1D Transfer Function Texture
    let tf_width = 256u32;
    let mut tf_data_bytes = Vec::with_capacity((tf_width * 4) as usize); // RGBA8
    for i in 0..tf_width {
        let intensity_norm = i as f32 / (tf_width - 1) as f32;
        // Example: Simple ramp for CT bone/soft tissue-like window
        let r_val: u8;
        let g_val: u8;
        let b_val: u8;
        let a_val: u8;

        if intensity_norm < 0.1 {
            // Mostly transparent air
            r_val = 10;
            g_val = 10;
            b_val = 20;
            a_val = (0.0 * 10.0 * 25.0) as u8; // Very faint blueish
        } else if intensity_norm < 0.35 {
            // Soft tissue - grayish
            r_val = (intensity_norm * 150.0) as u8;
            g_val = (intensity_norm * 150.0) as u8;
            b_val = (intensity_norm * 160.0) as u8;
            a_val = ((intensity_norm - 0.1) * 0.2 / 0.25 * 70.0 + 10.0) as u8; // Ramp up opacity
        } else if intensity_norm < 0.6 {
            // Denser tissue / contrast - brighter
            r_val = (intensity_norm * 220.0) as u8;
            g_val = (intensity_norm * 210.0) as u8;
            b_val = (intensity_norm * 200.0) as u8;
            a_val = ((intensity_norm - 0.35) * 0.2 / 0.25 * 100.0 + 40.0) as u8;
        } else {
            // Bone - white and opaque
            r_val = (intensity_norm * 255.0) as u8;
            g_val = (intensity_norm * 255.0) as u8;
            b_val = (intensity_norm * 240.0) as u8;
            a_val = ((intensity_norm - 0.6) / 0.4 * 150.0 + 100.0).min(255.0) as u8;
        }
        tf_data_bytes.extend_from_slice(&[r_val, g_val, b_val, a_val]);
    }

    let mut tf_image = Image::new(
        Extent3d {
            width: tf_width,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D1,
        tf_data_bytes,
        TextureFormat::Rgba8Unorm, // Using Unorm, shader will get 0-1 values
        RenderAssetUsages::RENDER_WORLD,
    );
    tf_image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    let tf_handle = images.add(tf_image);
    info!(
        "Transfer function texture handle created: {:?}",
        tf_handle.id()
    );

    // 3. Create the VolumeMaterial asset
    // The proxy cube is a unit cube (-0.5 to 0.5). The transform will scale it.
    // Create a local transform to map the unit cube mesh (from -0.5 to 0.5)
    // to the NIFTI voxel coordinate system (from 0 to dimensions).
    let local_mesh_to_voxel_transform =
        Transform::from_translation(Vec3::splat(0.5)).with_scale(nifti_asset.dimensions.as_vec3());

    // Combine the NIFTI affine matrix with the local mesh-to-voxel transform.
    // This ensures the volume is correctly oriented, scaled, and positioned
    // in Bevy's world space according to the NIFTI header.
    let volume_transform = Transform::from_matrix(
        nifti_asset.nifti_affine * local_mesh_to_voxel_transform.compute_matrix(),
    );

    let initial_settings = VolumeMaterialSettings {
        camera_world_position: Vec3::ZERO, // Will be updated by system
        inv_volume_model_matrix: volume_transform.compute_matrix().inverse(),
        volume_dimensions_voxels: nifti_asset.dimensions.as_vec3(),
        // step_size should be relative to the texture dimensions, e.g., 1.0 / max_dimension
        step_size: 1.0 / nifti_asset.dimensions.as_vec3().max_element().max(1.0),
        intensity_scale: 1.0,
        intensity_bias: 0.0,
        ..default()
    };

    let material_handle = MeshMaterial3d(volume_materials.add(VolumeMaterial {
        settings: initial_settings,
        volume_texture: density_texture_handle,
        transfer_function: tf_handle,
    }));

    // 4. Spawn the volume entity with a unit cube mesh and the material
    // Use the size of the NIFTI volume to scale the unit cube mesh
    // let [width, height, depth] = nifti_asset.dimensions.as_vec3().to_array();
    // let mesh_handle = meshes.add(Cuboid::new(width, height, depth));

    // For some reason, the unit cube mesh causes the performance to not degrade as much as the other mesh.
    let mesh_handle: Handle<Mesh> = meshes.add(Cuboid::new(1.0, 1.0, 1.0)); // Unit cube mesh
    commands.spawn((
        VolumeRenderedEntity,
        volume_transform,
        Mesh3d(mesh_handle), // Unit cube mesh
        material_handle,
        // Optional: RenderLayers if you need to control which cameras see this
        // RenderLayers::layer(0),
    ));

    info!(
        "Volume entity spawned for ray marching at {:?}, scaled by {:?}.",
        volume_transform.translation, volume_transform.scale
    );
}

// System to update material settings, primarily camera position and inverse model matrix
fn update_volume_material_settings(
    camera_query: Query<&GlobalTransform, With<Camera3d>>, // Query for the primary camera
    mut volume_query: Query<(&GlobalTransform, &mut VolumeMaterial), With<VolumeRenderedEntity>>,
    mut material_assets: ResMut<Assets<VolumeMaterial>>,
) {
    if let Ok(camera_g_transform) = camera_query.single() {
        let cam_world_pos = camera_g_transform.translation();

        for (volume_g_transform, mut material) in &mut volume_query.iter_mut() {
            let new_inv_model_matrix = volume_g_transform.compute_matrix().inverse();
            let mut changed = false;

            // Material is &VolumeMaterial, however, we need to modify the value behind the reference
            if material
                .settings
                .camera_world_position
                .distance_squared(cam_world_pos)
                > 1e-4
            {
                material.settings.camera_world_position = cam_world_pos;
                changed = true;
            }
            if material.settings.inv_volume_model_matrix != new_inv_model_matrix {
                material.settings.inv_volume_model_matrix = new_inv_model_matrix;
                changed = true;
            }

            if changed {
                material_assets.set_changed(); // Mark the material as dirty to update it
            }
        }
    }
}
