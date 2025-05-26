// src/nifti_loader.rs
use bevy::prelude::*;
use bevy::render::primitives::Aabb;
use nifti::{NiftiObject, NiftiVolume, ReaderOptions};
use std::path::Path;

#[derive(Debug, Clone, Resource)] // Make it a Resource for easy access
pub struct NiftiVolumeAsset {
    pub raw_data: Vec<f32>, // Normalized to f32 [0.0, 1.0]
    pub dimensions: UVec3,
    pub world_bounds: Aabb, // Pre-calculate world-space AABB
    // Store raw affine for potential use, though world_bounds might suffice for player collision
    pub nifti_affine: Mat4,
}

// Calculates world-space AABB from NIFTI dimensions and affine
fn calculate_world_aabb(dims: UVec3, affine: &Mat4) -> Aabb {
    let dims_f = dims.as_vec3();
    let corners_voxel = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(dims_f.x, 0.0, 0.0),
        Vec3::new(0.0, dims_f.y, 0.0),
        Vec3::new(0.0, 0.0, dims_f.z),
        Vec3::new(dims_f.x, dims_f.y, 0.0),
        Vec3::new(dims_f.x, 0.0, dims_f.z),
        Vec3::new(0.0, dims_f.y, dims_f.z),
        Vec3::new(dims_f.x, dims_f.y, dims_f.z),
    ];

    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);

    for corner in corners_voxel.iter() {
        // Transform voxel corner index to world space
        let world_pos = affine.transform_point3(*corner);
        min = min.min(world_pos);
        max = max.max(world_pos);
    }

    Aabb::from_min_max(min, max)
}

pub fn load_nifti_file(path: &Path) -> Result<NiftiVolumeAsset, String> {
    info!("Loading NIFTI file from: {:?}", path);

    let nifti_obj = ReaderOptions::new()
        .read_file(path)
        .map_err(|e| format!("Failed to read NIFTI file {:?}: {}", path, e))?;

    // In setup_volume_entity, after nifti_data is cloned:

    let volume = nifti_obj.volume();
    let header = nifti_obj.header();
    let dims = volume.dim();

    if dims.len() < 3 {
        return Err("NIFTI volume must have at least 3 dimensions.".to_string());
    }
    let dimensions = UVec3::new(dims[0] as u32, dims[1] as u32, dims[2] as u32);
    info!("Volume dimensions: {:?}", dimensions);

    // Get affine transform (prefer sform, then qform)
    let nifti_affine = Mat4::from_cols_array(&[
        header.srow_x[0],
        header.srow_x[1],
        header.srow_x[2],
        header.srow_x[3],
        header.srow_y[0],
        header.srow_y[1],
        header.srow_y[2],
        header.srow_y[3],
        header.srow_z[0],
        header.srow_z[1],
        header.srow_z[2],
        header.srow_z[3],
        0.0,
        0.0,
        0.0,
        1.0,
    ])
    .transpose();

    info!("NIFTI Affine: {:?}", nifti_affine);

    // Calculate world bounds
    let world_bounds = calculate_world_aabb(dimensions, &nifti_affine);
    info!(
        "Calculated World AABB: center: {:?}, half_extents: {:?}",
        world_bounds.center, world_bounds.half_extents
    );

    // --- Voxel Data Loading and Normalization ---
    let nifti_dtype = header.datatype;
    let bitpix = header.bitpix;
    info!("NIFTI Datatype code: {}, Bitpix: {}", nifti_dtype, bitpix);

    // It's often better to handle the specific data type rather than casting everything to f32 immediately.
    // Let's aim for normalized f32 in the end for the texture.
    let (normalized_data, min_val, max_val) = match (nifti_dtype, bitpix) {
        // Handle common types, normalize to [0, 1] based on type's range or observed range.
        // UINT8 -> [0, 255]
        (2, 8) => {
            let data: &[u8] = volume.raw_data();
            let min = 0.0;
            let max = 255.0;
            let norm_data: Vec<f32> = data
                .iter()
                .map(|&v| (v as f32 - min) / (max - min))
                .collect();
            (norm_data, min, max)
        }
        // INT16 -> Find min/max in data
        (4, 16) => {
            let data: &[i16] = bytemuck::cast_slice(volume.raw_data());
            let mut min = i16::MAX;
            let mut max = i16::MIN;
            for &v in data {
                if v < min {
                    min = v;
                }
                if v > max {
                    max = v;
                }
            }
            let min_f = min as f32;
            let max_f = max as f32;
            let range = (max_f - min_f).max(1e-6); // Avoid division by zero
            let norm_data = data.iter().map(|&v| (v as f32 - min_f) / range).collect();
            (norm_data, min_f, max_f)
        }
        // FLOAT32 -> Find min/max in data
        (16, 32) => {
            let data: &[f32] = bytemuck::cast_slice(volume.raw_data());
            let mut min = f32::MAX;
            let mut max = f32::MIN;
            for &v in data {
                if v < min {
                    min = v;
                }
                if v > max {
                    max = v;
                }
            }
            let range = (max - min).max(1e-6);
            let norm_data = data.iter().map(|&v| (v - min) / range).collect();
            (norm_data, min, max)
        }
        // Add other common types like UINT16 (datatype 512) if needed
        _ => {
            return Err(format!(
                "Unsupported NIFTI datatype: code={}, bitpix={}",
                nifti_dtype, bitpix
            ));
        }
    };

    info!("Normalization range: min={}, max={}", min_val, max_val);
    info!("Loaded and normalized {} voxels.", normalized_data.len());

    if normalized_data.len() != (dimensions.x * dimensions.y * dimensions.z) as usize {
        return Err(format!(
            "Data size mismatch: expected {}, got {}",
            dimensions.x * dimensions.y * dimensions.z,
            normalized_data.len()
        ));
    }

    Ok(NiftiVolumeAsset {
        raw_data: normalized_data,
        dimensions,
        world_bounds,
        nifti_affine,
    })
}
