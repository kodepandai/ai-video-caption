use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::{
    fontdb, Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, SwashCache,
    SwashContent, Weight,
};
use tiny_skia::Pixmap;

use crate::assets::{FONT_SANS_BOLD, FONT_SERIF_ITALIC};
use crate::caption::{CaptionChunk, WordStyle};
use crate::style::StylePreset;

/// Bounding box geometry for the caption overlay relative to the video frame.
#[derive(Debug, Clone, Copy)]
pub struct OverlayBox {
    pub width: u32,
    pub height: u32,
    pub x: u32,
    pub y: u32,
}

impl OverlayBox {
    /// Computes an even-dimensioned bounding box centered horizontally at `preset.vertical_pos_ratio`.
    pub fn for_video(video_width: u32, video_height: u32, preset: &StylePreset) -> Self {
        let font_size = (video_width as f32 * preset.font_size_ratio).clamp(24.0, 160.0);
        let raw_w = ((video_width as f32) * 0.92).round() as u32;
        let raw_h = (font_size * 3.4).round() as u32;

        // Ensure even dimensions for YUV420p compatibility.
        let width = (raw_w.max(64) & !1).min(video_width);
        let height = (raw_h.max(48) & !1).min(video_height);

        let x = (video_width.saturating_sub(width)) / 2;
        let center_y = (video_height as f32 * preset.vertical_pos_ratio).round() as u32;
        let y = center_y
            .saturating_sub(height / 2)
            .min(video_height.saturating_sub(height));

        Self {
            width,
            height,
            x,
            y,
        }
    }
}

/// Native Rust caption rasterizer powered by `cosmic-text` and `tiny-skia`.
pub struct CaptionRenderer {
    font_system: FontSystem,
    swash_cache: SwashCache,
    sans_family: String,
    serif_family: String,
    frame_cache: HashMap<(usize, Option<usize>, u8), Vec<u8>>,
    empty_frame: Vec<u8>,
}

impl CaptionRenderer {
    /// Initializes the renderer with embedded open-source fonts (zero OS font dependencies).
    pub fn new(box_width: u32, box_height: u32) -> Self {
        let mut db = fontdb::Database::new();
        db.load_font_source(fontdb::Source::Binary(Arc::new(FONT_SANS_BOLD.to_vec())));
        db.load_font_source(fontdb::Source::Binary(Arc::new(FONT_SERIF_ITALIC.to_vec())));

        let mut sans_family = "Noto Sans".to_string();
        let mut serif_family = "Noto Serif Display".to_string();

        for face in db.faces() {
            if let Some((name, _)) = face.families.first() {
                if face.style == fontdb::Style::Italic {
                    serif_family = name.clone();
                } else {
                    sans_family = name.clone();
                }
            }
        }

        let font_system = FontSystem::new_with_locale_and_db("en-US".to_string(), db);
        let swash_cache = SwashCache::new();
        let empty_frame = vec![0u8; (box_width * box_height * 4) as usize];

        Self {
            font_system,
            swash_cache,
            sans_family,
            serif_family,
            frame_cache: HashMap::new(),
            empty_frame,
        }
    }

    /// Returns a transparent RGBA frame for timestamps with no active caption.
    pub fn empty_rgba(&self) -> &[u8] {
        &self.empty_frame
    }

    /// Renders (or retrieves from cache) an RGBA buffer for the given chunk and timestamp.
    pub fn render_chunk_rgba(
        &mut self,
        chunk: &CaptionChunk,
        timestamp_ms: u64,
        overlay: OverlayBox,
        preset: &StylePreset,
    ) -> &[u8] {
        let active_idx = chunk
            .words
            .iter()
            .position(|w| timestamp_ms >= w.start_ms && timestamp_ms <= w.end_ms);

        // Subtle 3-step pop animation during the first 90ms of a chunk.
        let elapsed = timestamp_ms.saturating_sub(chunk.start_ms);
        let pop_step: u8 = if elapsed < 35 {
            0
        } else if elapsed < 75 {
            1
        } else {
            2
        };

        let key = (chunk.id, active_idx, pop_step);
        if !self.frame_cache.contains_key(&key) {
            let rgba = self.rasterize_chunk(chunk, active_idx, pop_step, overlay, preset);
            self.frame_cache.insert(key, rgba);
        }
        &self.frame_cache[&key]
    }

    fn rasterize_chunk(
        &mut self,
        chunk: &CaptionChunk,
        active_idx: Option<usize>,
        pop_step: u8,
        overlay: OverlayBox,
        preset: &StylePreset,
    ) -> Vec<u8> {
        let pop_factor = match pop_step {
            0 => 0.94,
            1 => 1.04,
            _ => 1.0,
        };
        let base_font_size =
            ((overlay.width as f32 / 0.92) * preset.font_size_ratio).clamp(24.0, 160.0);
        let font_size = base_font_size * pop_factor;
        let line_height = font_size * 1.25;

        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(font_size, line_height));
        buffer.set_size(
            &mut self.font_system,
            Some(overlay.width as f32),
            Some(overlay.height as f32),
        );

        let mut spans: Vec<(String, Attrs)> = Vec::with_capacity(chunk.words.len() * 2);
        for (i, word) in chunk.words.iter().enumerate() {
            if i > 0 {
                let space_attrs = Attrs::new()
                    .family(Family::Name(&self.sans_family))
                    .weight(Weight::BOLD)
                    .color(to_cosmic_color(preset.base_color));
                spans.push((" ".to_string(), space_attrs));
            }

            let is_active = active_idx == Some(i);
            let color = if is_active {
                to_cosmic_color(preset.active_color)
            } else {
                to_cosmic_color(preset.base_color)
            };

            let attrs = match word.style {
                WordStyle::Default => Attrs::new()
                    .family(Family::Name(&self.sans_family))
                    .weight(Weight::BOLD)
                    .style(Style::Normal)
                    .color(color),
                WordStyle::Emphasis => Attrs::new()
                    .family(Family::Name(&self.serif_family))
                    .weight(Weight::BOLD)
                    .style(Style::Italic)
                    .color(color),
            };
            spans.push((word.text.clone(), attrs));
        }

        let span_refs: Vec<(&str, Attrs)> = spans
            .iter()
            .map(|(text, attrs)| (text.as_str(), *attrs))
            .collect();

        let default_attrs = Attrs::new().family(Family::Name(&self.sans_family));
        buffer.set_rich_text(
            &mut self.font_system,
            span_refs,
            default_attrs,
            Shaping::Advanced,
        );
        for line in buffer.lines.iter_mut() {
            line.set_align(Some(Align::Center));
        }
        buffer.shape_until_scroll(&mut self.font_system, false);

        // Compute vertical centering offset inside the overlay box.
        let run_count = buffer.layout_runs().count().max(1) as f32;
        let total_text_h = run_count * line_height;
        let y_offset = ((overlay.height as f32 - total_text_h) * 0.5).max(0.0);

        let mut pixmap = Pixmap::new(overlay.width, overlay.height).expect("valid pixmap size");
        let outline_px = (font_size * preset.outline_ratio).round().clamp(1.0, 10.0) as i32;
        let shadow_px = (font_size * preset.shadow_offset_ratio)
            .round()
            .clamp(1.0, 12.0) as i32;

        // Collect glyph placements once so we can draw Shadow -> Outline -> Fill cleanly.
        struct GlyphDraw {
            x: i32,
            y: i32,
            w: u32,
            h: u32,
            alpha: Vec<u8>,
            fill: [u8; 4],
        }

        let mut draws = Vec::new();
        for run in buffer.layout_runs() {
            for glyph in run.glyphs.iter() {
                let physical = glyph.physical((0.0, y_offset + run.line_y), 1.0);
                let Some(image) = self
                    .swash_cache
                    .get_image(&mut self.font_system, physical.cache_key)
                else {
                    continue;
                };
                if image.placement.width == 0 || image.placement.height == 0 {
                    continue;
                }
                if image.content != SwashContent::Mask {
                    continue;
                }
                let fill = glyph
                    .color_opt
                    .map(|c| [c.r(), c.g(), c.b(), c.a()])
                    .unwrap_or(preset.base_color);

                draws.push(GlyphDraw {
                    x: physical.x + image.placement.left,
                    y: physical.y - image.placement.top,
                    w: image.placement.width,
                    h: image.placement.height,
                    alpha: image.data.clone(),
                    fill,
                });
            }
        }

        // Pass 1: Drop shadow
        for g in &draws {
            blit_mask(
                &mut pixmap,
                g.x + shadow_px,
                g.y + shadow_px,
                g.w,
                g.h,
                &g.alpha,
                preset.shadow_color,
            );
        }

        // Pass 2: Outline
        for g in &draws {
            for dy in -outline_px..=outline_px {
                for dx in -outline_px..=outline_px {
                    if dx * dx + dy * dy <= outline_px * outline_px {
                        blit_mask(
                            &mut pixmap,
                            g.x + dx,
                            g.y + dy,
                            g.w,
                            g.h,
                            &g.alpha,
                            preset.outline_color,
                        );
                    }
                }
            }
        }

        // Pass 3: Foreground fill
        for g in &draws {
            blit_mask(&mut pixmap, g.x, g.y, g.w, g.h, &g.alpha, g.fill);
        }

        // Convert tiny-skia premultiplied RGBA back to straight RGBA for FFmpeg `rgba` pipe.
        let mut out = pixmap.take();
        for px in out.chunks_exact_mut(4) {
            let a = px[3];
            if a > 0 && a < 255 {
                let af = a as f32 / 255.0;
                px[0] = ((px[0] as f32 / af).min(255.0)) as u8;
                px[1] = ((px[1] as f32 / af).min(255.0)) as u8;
                px[2] = ((px[2] as f32 / af).min(255.0)) as u8;
            }
        }
        out
    }
}

fn to_cosmic_color(c: [u8; 4]) -> Color {
    Color::rgba(c[0], c[1], c[2], c[3])
}

/// Blits an 8-bit alpha mask onto a premultiplied `tiny_skia::Pixmap`.
fn blit_mask(
    pixmap: &mut Pixmap,
    dst_x: i32,
    dst_y: i32,
    mask_w: u32,
    mask_h: u32,
    alpha_mask: &[u8],
    rgba: [u8; 4],
) {
    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let data = pixmap.data_mut();

    for my in 0..mask_h as i32 {
        let py = dst_y + my;
        if py < 0 || py >= ph {
            continue;
        }
        for mx in 0..mask_w as i32 {
            let px = dst_x + mx;
            if px < 0 || px >= pw {
                continue;
            }
            let mask_a = alpha_mask[(my as u32 * mask_w + mx as u32) as usize];
            if mask_a == 0 {
                continue;
            }
            let src_a = ((mask_a as u16 * rgba[3] as u16) / 255) as u8;
            if src_a == 0 {
                continue;
            }

            let idx = ((py * pw + px) * 4) as usize;
            let sa = src_a as f32 / 255.0;
            let inv_sa = 1.0 - sa;

            let sr = rgba[0] as f32 * sa;
            let sg = rgba[1] as f32 * sa;
            let sb = rgba[2] as f32 * sa;

            data[idx] = (sr + data[idx] as f32 * inv_sa).min(255.0) as u8;
            data[idx + 1] = (sg + data[idx + 1] as f32 * inv_sa).min(255.0) as u8;
            data[idx + 2] = (sb + data[idx + 2] as f32 * inv_sa).min(255.0) as u8;
            data[idx + 3] = ((src_a as f32) + (data[idx + 3] as f32 * inv_sa)).min(255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::caption::CaptionWord;
    use crate::style::{find_preset, DEFAULT_STYLE_ID};

    #[test]
    fn renders_active_word_transition_and_mixed_styles() {
        let preset = find_preset(DEFAULT_STYLE_ID).unwrap();
        let overlay = OverlayBox::for_video(1080, 1920, preset);
        let mut renderer = CaptionRenderer::new(overlay.width, overlay.height);

        let chunk = CaptionChunk {
            id: 1,
            start_ms: 0,
            end_ms: 900,
            words: vec![
                CaptionWord {
                    text: "are".to_string(),
                    start_ms: 0,
                    end_ms: 300,
                    style: WordStyle::Default,
                },
                CaptionWord {
                    text: "not".to_string(),
                    start_ms: 301,
                    end_ms: 600,
                    style: WordStyle::Default,
                },
                CaptionWord {
                    text: "free".to_string(),
                    start_ms: 601,
                    end_ms: 900,
                    style: WordStyle::Emphasis,
                },
            ],
        };

        let frame_word1 = renderer
            .render_chunk_rgba(&chunk, 150, overlay, preset)
            .to_vec();
        let frame_word3 = renderer
            .render_chunk_rgba(&chunk, 750, overlay, preset)
            .to_vec();

        // Both frames must contain non-transparent rendered pixels.
        assert!(frame_word1.chunks_exact(4).any(|px| px[3] > 0));
        assert!(frame_word3.chunks_exact(4).any(|px| px[3] > 0));
        // Active-word highlight must visibly change pixel output between word 1 and word 3.
        assert_ne!(frame_word1, frame_word3);
    }

    #[test]
    fn overlay_box_respects_overridden_vertical_pos() {
        let base = find_preset(DEFAULT_STYLE_ID).unwrap();
        let default_box = OverlayBox::for_video(1080, 1920, base);
        let lower_preset = base.with_vertical_pos(0.85);
        let lower_box = OverlayBox::for_video(1080, 1920, &lower_preset);

        assert!(lower_box.y > default_box.y);
        assert_eq!(lower_box.width, default_box.width);
        assert_eq!(lower_box.height, default_box.height);
        assert!(lower_box.y + lower_box.height <= 1920);
    }
}
