use thiserror::Error;

/// Errors returned by `autocap-core`.
#[derive(Debug, Error)]
pub enum AutocapError {
    #[error("could not determine OS application directories")]
    MissingAppDirs,

    #[error("FFmpeg binary not found and auto-download failed: {0}")]
    FfmpegUnavailable(String),

    #[error("FFmpeg command failed: {0}")]
    FfmpegFailed(String),

    #[error("input video has no audio stream")]
    NoAudioStream,

    #[error("unknown Whisper model '{0}'. Available models: {1}")]
    UnknownModel(String, String),

    #[error(
        "Whisper model '{0}' is not downloaded yet; run `autocap setup` or allow auto-download"
    )]
    ModelNotCached(String),

    #[error("Whisper transcription error: {0}")]
    WhisperFailed(String),

    #[error("unknown style preset '{0}'")]
    UnknownStyle(String),

    #[error("invalid caption position '{0}': expected a ratio in 0.0..=1.0 or one of: top, center, bottom")]
    InvalidPosition(String),

    #[error("invalid video metadata from ffprobe: {0}")]
    InvalidVideoMetadata(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, AutocapError>;
