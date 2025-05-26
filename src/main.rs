// src/main.rs
use bevy::{
    dev_tools::fps_overlay::FpsOverlayPlugin,
    log::LogPlugin,
    pbr::{PointLight, VolumetricLight},
    prelude::*,
    // render::view::RenderLayers, // Not currently used, can be removed or kept for future
};

// Define a SystemSet for NIFTI loading to control ordering
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct NiftiLoadingSystemSet;

mod config;
mod goal;
mod nifti_loader;
mod player;
mod volume_rendering;

fn main() -> Result<(), String> {
    // Return Result for error handling
    // Load config first, as it's needed by the startup system
    let app_config = config::load_config_from_cli();

    // NIFTI loading will now happen in a startup system

    App::new()
        // .insert_resource(DefaultOpaqueRendererMethod::forward()) // <-- Set default to Forward
        .add_plugins((
            DefaultPlugins.set(LogPlugin {
                level: bevy::log::Level::INFO,
                filter: "wgpu=error,naga=error,ct_navigator_bevy=info,bevy_render=info".to_string(), // Adjust log levels
                ..default()
            }),
            FpsOverlayPlugin::default(),
        ))
        .insert_resource(app_config) // Make config accessible for startup systems
        // NiftiVolumeAsset will be inserted by the load_nifti_on_startup system
        // Add custom plugins
        .add_plugins((
            volume_rendering::VolumeRenderingPlugin,
            player::PlayerPlugin,
            goal::GoalPlugin,
        ))
        // Add startup systems
        .add_systems(
            Startup,
            (
                load_nifti_on_startup.in_set(NiftiLoadingSystemSet), // NIFTI loading
                setup_simple_light, // Basic light
                // setup_debug_camera.after(NiftiLoadingSystemSet), // Temporarily disable debug camera
            ),
        )
        // Add system for simple cursor grab/release
        .add_systems(Update, toggle_cursor_grab)
        .run();

    Ok(()) // Indicate success
}

// Startup system to load NIFTI data
fn load_nifti_on_startup(
    mut commands: Commands,
    app_config: Res<config::AppConfig>, // Access the app configuration
) {
    info!("Attempting to load NIFTI file during app startup...");
    match nifti_loader::load_nifti_file(&app_config.nifti_file) {
        Ok(nifti_asset) => {
            info!(
                "NIFTI loading successful. Dimensions: {:?}, World Bounds: center={:?}, half_extents={:?}",
                nifti_asset.dimensions,
                nifti_asset.world_bounds.center,
                nifti_asset.world_bounds.half_extents
            );
            commands.insert_resource(nifti_asset);
        }
        Err(e) => {
            error!("Failed to load NIFTI file during startup: {}", e);
            // Depending on the application's needs, you might want to:
            // 1. Panic here to stop the app if NIFTI is critical: panic!("Critical error: {}", e);
            // 2. Insert a default/empty NiftiVolumeAsset and let other systems handle its absence.
            // 3. Simply log the error and let the app continue (current behavior),
            //    which might lead to issues in systems expecting the NiftiVolumeAsset.
        }
    }
}

// Renamed the original anonymous startup system for clarity
fn setup_simple_light(mut commands: Commands) {
    commands.spawn((
        PointLight {
            intensity: 5_000_000.0, // Increased intensity for potentially large scenes
            shadows_enabled: true,
            range: 1000.0, // Increased range
            ..default()
        },
        Transform::from_xyz(50.0, 50.0, 150.0), // Adjusted light position slightly
        VolumetricLight
    ));
}

// Startup system to set up a debug camera looking at the NIFTI volume
/* // Temporarily disabled to avoid conflict with player camera
fn setup_debug_camera(
    mut commands: Commands,
    nifti_asset_option: Option<Res<nifti_loader::NiftiVolumeAsset>>, // Use Option in case NIFTI loading failed
) {
    if let Some(nifti_asset) = nifti_asset_option {
        let volume_center = nifti_asset.world_bounds.center;
        // Calculate a camera position based on volume size
        // Ensure all components of half_extents are positive before using them for scaling
        let half_extents = nifti_asset.world_bounds.half_extents.abs();
        let max_extent = half_extents.x.max(half_extents.y).max(half_extents.z);
        
        // Position camera further back, scaled by the largest dimension of the AABB,
        // and ensure a minimum distance.
        let camera_distance = max_extent * 2.5 + 10.0; // Adjust multiplier as needed
        let camera_pos = Vec3::from(volume_center) + Vec3::new(0.0, max_extent * 0.5, camera_distance);
        let camera_transform = Transform::from_translation(camera_pos)
            .looking_at(volume_center.into(), Vec3::Y);

        commands.spawn((
            Camera3d::default(), // Spawn Camera3d component directly
            camera_transform,    // With its Transform
            // Bevy will add other necessary components like Projection, GlobalTransform, etc.
        ));
        info!(
            "[Main] Debug camera spawned at {:?} looking at {:?}. Max extent: {}, Camera distance: {}",
            camera_pos, volume_center, max_extent, camera_distance
        );
    } else {
        warn!("[Main] NiftiVolumeAsset not found, debug camera not spawned. Spawning a default camera.");
        // Fallback to a generic camera if NIFTI data isn't available
        commands.spawn((
            Camera3d::default(),
            Transform::from_xyz(0.0, 2.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    }
}
*/

// Simple system to toggle cursor grab with Escape key
fn toggle_cursor_grab(mut windows: Query<&mut Window>, keys: Res<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::Escape) {
        let mut window = windows.single_mut().unwrap();
        match window.cursor_options.grab_mode {
            bevy::window::CursorGrabMode::None => {
                window.cursor_options.grab_mode = bevy::window::CursorGrabMode::Locked;
                window.cursor_options.visible = false;
            }
            _ => {
                window.cursor_options.grab_mode = bevy::window::CursorGrabMode::None;
                window.cursor_options.visible = true;
            }
        }
    }
}
