use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::caption::CaptionDocument;
use crate::error::{AutocapError, Result};
use crate::render::{CaptionRenderer, OverlayBox};
use crate::style::StylePreset;

/// Probed metadata for an input video.
#[derive(Debug, Clone, Copy)]
pub struct VideoMeta {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration_ms: u64,
}

#[derive(Deserialize)]
struct FfprobeOutput {
    streams: Vec<FfprobeStream>,
    format: FfprobeFormat,
}

#[derive(Deserialize)]
struct FfprobeStream {
    width: Option<u32>,
    height: Option<u32>,
    r_frame_rate: Option<String>,
}

#[derive(Deserialize)]
struct FfprobeFormat {
    duration: Option<String>,
}

/// Probes video dimensions, FPS, and duration using `ffprobe` (or falls back to `ffmpeg`).
pub fn probe_video(ffprobe_bin: Option<&Path>, video_path: &Path) -> Result<VideoMeta> {
    let bin = ffprobe_bin
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| Path::new("ffprobe").to_path_buf());

    let output = Command::new(&bin)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,r_frame_rate",
            "-show_entries",
            "format=duration",
            "-of",
            "json",
            video_path.to_string_lossy().as_ref(),
        ])
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AutocapError::InvalidVideoMetadata(
            stderr.trim().to_string(),
        ));
    }

    let parsed: FfprobeOutput = serde_json::from_slice(&output.stdout)?;
    let stream = parsed
        .streams
        .first()
        .ok_or_else(|| AutocapError::InvalidVideoMetadata("no video stream found".into()))?;

    let width = stream
        .width
        .ok_or_else(|| AutocapError::InvalidVideoMetadata("missing video width".into()))?;
    let height = stream
        .height
        .ok_or_else(|| AutocapError::InvalidVideoMetadata("missing video height".into()))?;

    let fps = stream
        .r_frame_rate
        .as_deref()
        .and_then(parse_rate)
        .unwrap_or(30.0);

    let duration_secs = parsed
        .format
        .duration
        .as_deref()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);
    let duration_ms = (duration_secs * 1000.0).round() as u64;

    Ok(VideoMeta {
        width,
        height,
        fps,
        duration_ms,
    })
}

fn parse_rate(rate: &str) -> Option<f64> {
    if let Some((num, den)) = rate.split_once('/') {
        let n: f64 = num.parse().ok()?;
        let d: f64 = den.parse().ok()?;
        if d > 0.0 {
            return Some((n / d).clamp(1.0, 240.0));
        }
    }
    rate.parse::<f64>().ok().map(|v| v.clamp(1.0, 240.0))
}

/// Renders `doc` captions onto `video_path` and writes `output_path` via FFmpeg overlay pipe.
pub fn render_captioned_video<F>(
    ffmpeg_bin: &Path,
    ffprobe_bin: Option<&Path>,
    video_path: &Path,
    output_path: &Path,
    doc: &CaptionDocument,
    preset: &StylePreset,
    mut on_progress: F,
) -> Result<()>
where
    F: FnMut(u64, u64),
{
    let meta = probe_video(ffprobe_bin, video_path)?;
    let overlay = OverlayBox::for_video(meta.width, meta.height, preset);
    let mut renderer = CaptionRenderer::new(overlay.width, overlay.height);

    let total_frames = ((meta.duration_ms as f64 / 1000.0) * meta.fps)
        .ceil()
        .max(1.0) as u64;

    let size_arg = format!("{}x{}", overlay.width, overlay.height);
    let fps_arg = format!("{:.3}", meta.fps);
    let filter_arg = format!("[0:v][1:v]overlay={}:{}:shortest=1", overlay.x, overlay.y);

    let mut child = Command::new(ffmpeg_bin)
        .args([
            "-y",
            "-v",
            "error",
            "-i",
            video_path.to_string_lossy().as_ref(),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &size_arg,
            "-r",
            &fps_arg,
            "-i",
            "pipe:0",
            "-filter_complex",
            &filter_arg,
            "-map",
            "0:a?",
            "-c:a",
            "copy",
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "18",
            "-pix_fmt",
            "yuv420p",
            output_path.to_string_lossy().as_ref(),
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| AutocapError::FfmpegFailed("failed to open ffmpeg stdin".into()))?;

    let mut chunk_cursor = 0usize;
    for frame_idx in 0..total_frames {
        let t_ms = ((frame_idx as f64 / meta.fps) * 1000.0).round() as u64;

        while chunk_cursor < doc.chunks.len() && doc.chunks[chunk_cursor].end_ms < t_ms {
            chunk_cursor += 1;
        }

        let rgba = if let Some(chunk) = doc.chunks.get(chunk_cursor) {
            if t_ms >= chunk.start_ms && t_ms <= chunk.end_ms {
                renderer.render_chunk_rgba(chunk, t_ms, overlay, preset)
            } else {
                renderer.empty_rgba()
            }
        } else {
            renderer.empty_rgba()
        };

        if let Err(e) = stdin.write_all(rgba) {
            if e.kind() == std::io::ErrorKind::BrokenPipe {
                break;
            }
            return Err(AutocapError::Io(e));
        }

        on_progress(frame_idx + 1, total_frames);
    }

    drop(stdin);
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AutocapError::FfmpegFailed(stderr.trim().to_string()));
    }

    Ok(())
}
