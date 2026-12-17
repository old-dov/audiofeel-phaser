//! Factory presets. Each one lists a value for every user-facing parameter (plain values, in the
//! units shown in the plugin). The editor applies them through the host so they are automatable
//! and saved with the project.

use crate::StageCount;

pub struct Preset {
    pub name: &'static str,
    pub rate_hz: f32,
    pub depth_oct: f32,
    pub center_hz: f32,
    pub feedback: f32,
    pub stereo_deg: f32,
    pub stages: StageCount,
    pub mix: f32,
    pub invert: bool,
}

pub const PRESETS: &[Preset] = &[
    Preset { name: "Init", rate_hz: 0.5, depth_oct: 1.5, center_hz: 800.0, feedback: 0.3, stereo_deg: 90.0, stages: StageCount::Four, mix: 0.7, invert: false },
    Preset { name: "Slow Sweep", rate_hz: 0.15, depth_oct: 2.0, center_hz: 700.0, feedback: 0.45, stereo_deg: 120.0, stages: StageCount::Six, mix: 0.8, invert: false },
    Preset { name: "Vintage 4", rate_hz: 0.6, depth_oct: 1.6, center_hz: 900.0, feedback: 0.2, stereo_deg: 0.0, stages: StageCount::Four, mix: 0.7, invert: false },
    Preset { name: "Small Stone", rate_hz: 0.9, depth_oct: 1.8, center_hz: 1000.0, feedback: 0.6, stereo_deg: 0.0, stages: StageCount::Four, mix: 0.85, invert: false },
    Preset { name: "Jet Flange", rate_hz: 0.25, depth_oct: 2.6, center_hz: 1400.0, feedback: 0.85, stereo_deg: 60.0, stages: StageCount::Twelve, mix: 1.0, invert: true },
    Preset { name: "Deep Space", rate_hz: 0.08, depth_oct: 2.8, center_hz: 500.0, feedback: 0.7, stereo_deg: 180.0, stages: StageCount::Twelve, mix: 0.9, invert: false },
    Preset { name: "Throb", rate_hz: 4.5, depth_oct: 1.2, center_hz: 900.0, feedback: 0.4, stereo_deg: 90.0, stages: StageCount::Six, mix: 0.75, invert: false },
    Preset { name: "Wide Shimmer", rate_hz: 0.4, depth_oct: 1.0, center_hz: 2500.0, feedback: -0.5, stereo_deg: 180.0, stages: StageCount::Eight, mix: 0.6, invert: false },
    Preset { name: "Hollow Vowel", rate_hz: 0.3, depth_oct: 0.8, center_hz: 600.0, feedback: -0.8, stereo_deg: 45.0, stages: StageCount::Eight, mix: 1.0, invert: false },
];
