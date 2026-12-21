use std::path::Path;
use std::process::{Command, Stdio};

use crate::error::{AutocapError, Result};

/// Extracts the audio track from `video_path` into 16kHz mono `f32` PCM samples.
pub fn extract_pcm_16khz(ffmpeg_bin: &Path, video_path: &Path) -> Result<Vec<f32>> {
    let output = Command::new(ffmpeg_bin)
        .args([
            "-v",
            "error",
            "-i",
            video_path.to_string_lossy().as_ref(),
            "-vn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-f",
            "f32le",
            "-acodec",
            "pcm_f32le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("does not contain any stream")
            || stderr.contains("Output file does not contain any stream")
        {
            return Err(AutocapError::NoAudioStream);
        }
        return Err(AutocapError::FfmpegFailed(stderr.trim().to_string()));
    }

    if output.stdout.is_empty() {
        return Err(AutocapError::NoAudioStream);
    }

    let samples = output
        .stdout
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    Ok(samples)
}
