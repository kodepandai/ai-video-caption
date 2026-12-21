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

impl StylePreset {
    /// Returns a copy of this preset with `vertical_pos_ratio` overridden.
    pub fn with_vertical_pos(&self, ratio: f32) -> Self {
        let mut preset = self.clone();
        preset.vertical_pos_ratio = ratio;
        preset
    }
}

/// Resolves a built-in style preset by name.
pub fn find_preset(name: &str) -> Result<&'static StylePreset> {
    PRESETS
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| AutocapError::UnknownStyle(name.to_string()))
}

/// Parses a vertical caption position from either a ratio (`0.0..=1.0`) or a named alias (`top`, `center`, `bottom`).
pub fn parse_vertical_pos(value: &str) -> Result<f32> {
    let trimmed = value.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "top" => return Ok(0.15),
        "center" => return Ok(0.50),
        "bottom" => return Ok(0.85),
        _ => {}
    }

    let ratio: f32 = trimmed
        .parse()
        .map_err(|_| AutocapError::InvalidPosition(value.to_string()))?;
    if !ratio.is_finite() || !(0.0..=1.0).contains(&ratio) {
        return Err(AutocapError::InvalidPosition(value.to_string()));
    }
    Ok(ratio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numeric_positions_and_aliases() {
        assert_eq!(parse_vertical_pos("0.85").unwrap(), 0.85);
        assert_eq!(parse_vertical_pos("0.0").unwrap(), 0.0);
        assert_eq!(parse_vertical_pos("1.0").unwrap(), 1.0);
        assert_eq!(parse_vertical_pos("top").unwrap(), 0.15);
        assert_eq!(parse_vertical_pos("CENTER").unwrap(), 0.50);
        assert_eq!(parse_vertical_pos(" Bottom ").unwrap(), 0.85);
    }

    #[test]
    fn rejects_invalid_positions() {
        for bad in ["-0.1", "1.01", "NaN", "inf", "middle", ""] {
            assert!(
                matches!(parse_vertical_pos(bad), Err(AutocapError::InvalidPosition(_))),
                "expected InvalidPosition for '{bad}'"
            );
        }
    }

    #[test]
    fn with_vertical_pos_overrides_ratio() {
        let base = find_preset(DEFAULT_STYLE_ID).unwrap();
        let custom = base.with_vertical_pos(0.85);
        assert_eq!(custom.vertical_pos_ratio, 0.85);
        assert_eq!(custom.name, base.name);
    }
}
