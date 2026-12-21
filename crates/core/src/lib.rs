//! Core library for `autocap` local video auto-captioning.

pub mod audio;
pub mod caption;
pub mod error;
pub mod paths;
pub mod render;
pub mod setup;
pub mod style;
pub mod transcribe;
pub mod video;

pub mod assets {
    /// Embedded bold sans-serif font bytes (`NotoSans-Bold.ttf`).
    pub const FONT_SANS_BOLD: &[u8] = include_bytes!("../assets/fonts/NotoSans-Bold.ttf");

    /// Embedded bold italic serif font bytes (`NotoSerifDisplay-BoldItalic.ttf`).
    pub const FONT_SERIF_ITALIC: &[u8] =
        include_bytes!("../assets/fonts/NotoSerifDisplay-BoldItalic.ttf");
}
