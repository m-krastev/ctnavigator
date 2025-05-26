// src/goal.rs
use bevy::prelude::*;
use bevy::render::view::RenderLayers;
use crate::{config::AppConfig, player::PlayerCamera, volume_rendering::VolumeRenderedEntity};

#[derive(Component)]
pub struct Goal;

// Resource to track if goal is reached
#[derive(Resource, Default, PartialEq)]
pub struct GoalStatus {
    pub reached: bool,
}

pub struct GoalPlugin;

impl Plugin for GoalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GoalStatus>()
           .add_systems(Startup, setup_goal)
           .add_systems(Update, check_goal_reached.run_if(resource_equals(GoalStatus { reached: false }))); // Only run if not reached
    }
}

fn setup_goal(
    mut commands: Commands,
    config: Res<AppConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    // REMOVED: main_pass_layer: Option<RenderLayers>,
) {
    let goal_pos_world = config.end_pos_world();
    info!("Spawning goal at world coordinates: {:?}", goal_pos_world);

    let goal_mesh_handle = meshes.add(Sphere::new(0.5)); // Or your desired mesh shape
    let goal_material_handle = materials.add(StandardMaterial {
        base_color: Color::srgb(0.1, 1.0, 0.1), // Bright green
        emissive: Color::linear_rgb(0.3, 3.0, 0.3).into(), // Glowing green (use linear for emissive)
        ..default()
    });

    // Spawn using components since PbrBundle is deprecated
    let mut entity_cmds = commands.spawn((
        Mesh3d(goal_mesh_handle),        // Use Mesh3d component
        MeshMaterial3d(goal_material_handle), // Use MeshMaterial3d component
        Transform::from_translation(goal_pos_world),
        Goal,
    ));

    // Decide how to add RenderLayers here. Example: Always add to layer 0.
    let layer = RenderLayers::layer(0);
    entity_cmds.insert(layer);

    // If the layer should be configurable, you'd fetch it from a Resource here instead.
    // Example:
    // if let Some(layer_config) = world.get_resource::<MyLayerConfigResource>() {
    //     entity_cmds.insert(layer_config.goal_layer);
    // }
}

fn check_goal_reached(
    player_query: Query<&Transform, With<PlayerCamera>>, // Player is the camera
    goal_query: Query<&Transform, With<Goal>>,
    config: Res<AppConfig>,
    mut goal_status: ResMut<GoalStatus>, // Use resource to track state
    mut volume_visibility: Query<&mut Visibility, With<VolumeRenderedEntity>>, // Query to hide volume
    mut goal_visibility: Query<&mut Visibility, (With<Goal>, Without<VolumeRenderedEntity>)> // Query to hide goal
) {
    if let Ok(player_transform) = player_query.single() {
        // Goal position from config is more reliable than querying the entity's transform if it might move
        let goal_pos = config.end_pos_world();
        let distance_sq = player_transform.translation.distance_squared(goal_pos);
        let threshold = 1.0; // World units distance threshold
        let threshold_sq = threshold * threshold;

        if distance_sq < threshold_sq {
            if !goal_status.reached {
                info!("Goal Reached!");
                goal_status.reached = true;

                // --- Actions on goal reached ---
                // Example: Hide the volume and the goal marker
                if let Ok(mut vol_vis) = volume_visibility.single_mut() {
                    *vol_vis = Visibility::Hidden;
                     info!("Hiding volume.");
                } else {
                     warn!("Could not find volume entity to hide.");
                }
                 if let Ok(mut goal_vis) = goal_visibility.single_mut() {
                    *goal_vis = Visibility::Hidden;
                     info!("Hiding goal marker.");
                } else {
                    warn!("Could not find goal entity to hide.");
                }

                // TODO: Display a proper UI message instead of just logging
                // e.g., spawn a TextBundle entity
            }
        }
    }
}