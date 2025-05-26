// src/player.rs
use bevy::{input::mouse::MouseMotion, pbr::VolumetricFog, prelude::*};
use crate::{config::AppConfig, nifti_loader::NiftiVolumeAsset, NiftiLoadingSystemSet}; // Import NiftiLoadingSystemSet

#[derive(Component)]
pub struct PlayerCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub speed: f32, // Speed in world units per second
    pub sensitivity: f32,
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_player.after(NiftiLoadingSystemSet)) // Ensure this runs after NIFTI is loaded
           .add_systems(Update, (player_look_system, player_move_system).chain());
    }
}

fn setup_player(
    mut commands: Commands,
    config: Res<AppConfig>,
    nifti_asset_option: Option<Res<NiftiVolumeAsset>>, // Access NIFTI asset
) {
    let (start_pos, look_target, calculated_yaw, calculated_pitch) =
        if let Some(nifti_asset) = nifti_asset_option {
            let volume_center = nifti_asset.world_bounds.center;
            let half_extents = nifti_asset.world_bounds.half_extents.abs();
            let max_extent = half_extents.x.max(half_extents.y).max(half_extents.z);

            // Position camera further back, scaled by the largest dimension of the AABB,
            // and ensure a minimum distance. Similar to the debug camera logic.
            let camera_distance = max_extent * 2.5 + 10.0; // Adjust multiplier as needed
            let initial_camera_pos = Vec3::from(volume_center) + Vec3::new(0.0, max_extent * 0.5, camera_distance);
            let initial_look_target = Vec3::from(volume_center);

            let temp_transform = Transform::from_translation(initial_camera_pos)
                .looking_at(initial_look_target, Vec3::Y);
            
            let euler_angles = temp_transform.rotation.to_euler(EulerRot::YXZ);
            let yaw = euler_angles.0.to_degrees();
            // Pitch from to_euler is often negated depending on convention; Bevy's look_at is usually correct.
            // For direct calculation:
            // let direction = (initial_look_target - initial_camera_pos).normalize();
            // let yaw = direction.x.atan2(direction.z).to_degrees(); // Check Bevy's coordinate system for yaw
            // let pitch = direction.y.asin().to_degrees();
            let pitch = euler_angles.1.to_degrees();

            info!("--- Player Setup with NIFTI Data ---");
            info!("NIFTI world_bounds.center: {:?}", nifti_asset.world_bounds.center);
            info!("NIFTI world_bounds.half_extents: {:?}", nifti_asset.world_bounds.half_extents);
            info!("NIFTI world_bounds.min: {:?}", nifti_asset.world_bounds.min());
            info!("NIFTI world_bounds.max: {:?}", nifti_asset.world_bounds.max());
            info!("Calculated max_extent: {}", max_extent);
            info!("Calculated camera_distance: {}", camera_distance);
            info!("Calculated initial_camera_pos: {:?}", initial_camera_pos);
            info!("Calculated initial_look_target: {:?}", initial_look_target);
            info!("Calculated yaw_degrees: {}", yaw);
            info!("Calculated pitch_degrees: {}", pitch);
            info!("--- End Player Setup with NIFTI Data ---");

            (initial_camera_pos, initial_look_target, yaw, pitch)
        } else {
            warn!("NiftiVolumeAsset not found during player setup. Using config start/end pos.");
            let start_pos_config = config.start_pos_world();
            let look_target_config = config.end_pos_world();
            let temp_transform = Transform::from_translation(start_pos_config)
                .looking_at(look_target_config, Vec3::Y);
            let euler_angles = temp_transform.rotation.to_euler(EulerRot::YXZ);
            (start_pos_config, look_target_config, euler_angles.0.to_degrees(), euler_angles.1.to_degrees())
        };

    let final_transform = Transform::from_translation(start_pos)
        .looking_at(look_target, Vec3::Y);

    commands.spawn((
        Camera3d::default(),
        final_transform,
        PlayerCamera {
            yaw: calculated_yaw, // Use calculated yaw
            pitch: calculated_pitch, // Use calculated pitch
            speed: 500.0, // Adjust based on volume size (e.g., if units are mm)
            sensitivity: 0.1,
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 60.0_f32.to_radians(),
            aspect_ratio: 16.0 / 9.0, // Default aspect ratio
            near: 0.1,
            far: 1000000.0, // Increased far plane
        }),
        VolumetricFog {
            ambient_color: Color::BLACK, // Usually no ambient light inside a body scan
            ambient_intensity: 0.0,
            step_count: 128, // Higher for better quality, impacts performance
            jitter: 0.5, // Can help with TAA if you enable it
            ..default()
        },
        // Msaa::Off,
        // Optional: Add RenderLayers if needed
        // RenderLayers::layer(0), // Assuming main camera is layer 0
    ));
    info!("Player camera spawned at {:?}, looking towards {:?}. Yaw: {}, Pitch: {}", start_pos, look_target, calculated_yaw, calculated_pitch);
}

// --- player_look_system (Mostly unchanged, seems standard) ---
fn player_look_system(
    mut player_query: Query<(&mut PlayerCamera, &mut Transform)>,
    mut mouse_motion_events: EventReader<MouseMotion>,
    // Optional: Query window for cursor lock/grab
    // windows: Query<&Window, With<PrimaryWindow>>,
) {
    // Optional: Grab cursor
    // let window = windows.single();
    // if window.cursor.grab_mode == CursorGrabMode::None { return; }

    if let Ok((mut player, mut transform)) = player_query.single_mut() {
        let mut delta: Vec2 = Vec2::ZERO;
        for event in mouse_motion_events.read() {
            delta += event.delta;
        }

        if delta.length_squared() > 1e-6 { // Check if there was motion
            let mouse_x = -delta.x * player.sensitivity;
            let mouse_y = -delta.y * player.sensitivity;

            player.yaw += mouse_x;
            player.pitch = (player.pitch + mouse_y).clamp(-89.9, 89.9); // Prevent looking straight up/down

            // Update rotation based on yaw and pitch
            transform.rotation = Quat::from_axis_angle(Vec3::Y, player.yaw.to_radians())
                * Quat::from_axis_angle(Vec3::X, player.pitch.to_radians());
        }
    }
}

// --- player_move_system (Using AABB collision) ---
fn player_move_system(
    mut player_query: Query<(&PlayerCamera, &mut Transform)>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    nifti_asset: Res<NiftiVolumeAsset>, // Access world bounds here
) {
    if let Ok((player, mut transform)) = player_query.single_mut() {
        let local_z = transform.local_z(); // Back direction
        let forward = -local_z;
        let right = transform.local_x();
        // let up = transform.local_y(); // Flying mode up
        let up = Vec3::Y; // Global up/down for simplicity

        let mut direction = Vec3::ZERO;

        if keyboard_input.pressed(KeyCode::KeyW) { direction += *forward; }
        if keyboard_input.pressed(KeyCode::KeyS) { direction -= *forward; }
        if keyboard_input.pressed(KeyCode::KeyA) { direction -= *right; }
        if keyboard_input.pressed(KeyCode::KeyD) { direction += *right; }
        if keyboard_input.pressed(KeyCode::Space) { direction += up; } // E key or Space for Up
        if keyboard_input.pressed(KeyCode::ShiftLeft) { direction -= up; } // Q key or Shift for Down


        if direction != Vec3::ZERO {
            direction = direction.normalize();
            let desired_move = direction * player.speed * time.delta_secs();
            let next_position = transform.translation + desired_move;

            // Use the pre-calculated world AABB for collision
            let world_min = nifti_asset.world_bounds.min();
            let world_max = nifti_asset.world_bounds.max();

            // Clamp the next position within the AABB
            let clamped_position = next_position.clamp(world_min.into(), world_max.into());

            // Check if the move was actually possible (or partially possible)
            // Simple approach: just move to clamped position.
            // More complex: slide along boundaries if hitting a wall.
            transform.translation = clamped_position;
        }
    }
}
