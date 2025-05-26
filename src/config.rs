// src/config.rs
use bevy::prelude::*;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug, Resource, Clone)]
#[clap(author, version, about, long_about = None)]
pub struct AppConfig {
    #[clap(long)]
    pub nifti_file: PathBuf,

    #[clap(long, default_value_t = 0.0)]
    pub start_x: f32,
    #[clap(long, default_value_t = 0.0)]
    pub start_y: f32,
    #[clap(long, default_value_t = 0.0)]
    pub start_z: f32,

    #[clap(long, default_value_t = 10.0)] // Default to a different location
    pub end_x: f32,
    #[clap(long, default_value_t = 10.0)]
    pub end_y: f32,
    #[clap(long, default_value_t = 10.0)]
    pub end_z: f32,
}

impl AppConfig {
    pub fn start_pos_world(&self) -> Vec3 {
        Vec3::new(self.start_x, self.start_y, self.start_z)
    }
    pub fn end_pos_world(&self) -> Vec3 {
        Vec3::new(self.end_x, self.end_y, self.end_z)
    }
}

pub fn load_config_from_cli() -> AppConfig {
    AppConfig::parse()
}