use crate::error::{AutocapError, Result};

/// Visual styling preset for CapCut-style captions.
#[derive(Debug, Clone)]
pub struct StylePreset {
    pub name: &'static str,
    /// RGBA color for non-active words.
    pub base_color: [u8; 4],
    /// RGBA color for the currently spoken word.
    pub active_color: [u8; 4],
    /// RGBA color for text outline/stroke.
    pub outline_color: [u8; 4],
    /// RGBA color for drop shadow.
    pub shadow_color: [u8; 4],
    /// Font size as a fraction of video width (e.g., 0.068 => ~73px on 1080p vertical).
    pub font_size_ratio: f32,
    /// Outline thickness as a fraction of font size.
    pub outline_ratio: f32,
    /// Shadow offset as a fraction of font size.
    pub shadow_offset_ratio: f32,
    /// Vertical center position as a fraction of video height (0.0 top .. 1.0 bottom).
    pub vertical_pos_ratio: f32,
}

pub const DEFAULT_STYLE_ID: &str = "capcut-pop";

pub const PRESETS: &[StylePreset] = &[
    StylePreset {
        name: "capcut-pop",
        base_color: [255, 255, 255, 255],
        active_color: [132, 235, 72, 255], // Lime green highlight
        outline_color: [12, 12, 12, 255],
        shadow_color: [0, 0, 0, 175],
        font_size_ratio: 0.068,
        outline_ratio: 0.07,
        shadow_offset_ratio: 0.06,
        vertical_pos_ratio: 0.72,
    },
    StylePreset {
        name: "classic-yellow",
        base_color: [255, 255, 255, 255],
        active_color: [255, 224, 51, 255],
        outline_color: [10, 10, 10, 255],
        shadow_color: [0, 0, 0, 185],
        font_size_ratio: 0.068,
        outline_ratio: 0.07,
        shadow_offset_ratio: 0.06,
        vertical_pos_ratio: 0.72,
    },
    StylePreset {
        name: "clean-white",
        base_color: [220, 220, 220, 230],
        active_color: [255, 255, 255, 255],
        outline_color: [15, 15, 15, 220],
        shadow_color: [0, 0, 0, 150],
        font_size_ratio: 0.064,
        outline_ratio: 0.05,
        shadow_offset_ratio: 0.05,
        vertical_pos_ratio: 0.74,
    },
];

/// Resolves a built-in style preset by name.
pub fn find_preset(name: &str) -> Result<&'static StylePreset> {
    PRESETS
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| AutocapError::UnknownStyle(name.to_string()))
}
