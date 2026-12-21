use std::path::PathBuf;

use directories::ProjectDirs;

use crate::error::{AutocapError, Result};

/// OS-standard directories for `autocap` binaries, models, and config.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl AppPaths {
    /// Resolves OS-standard directories via `directories::ProjectDirs`.
    pub fn resolve() -> Result<Self> {
        let proj =
            ProjectDirs::from("io", "autocap", "autocap").ok_or(AutocapError::MissingAppDirs)?;
        Ok(Self {
            data_dir: proj.data_local_dir().to_path_buf(),
            cache_dir: proj.cache_dir().to_path_buf(),
        })
    }

    /// Directory where auto-downloaded `ffmpeg` / `ffprobe` binaries are stored.
    pub fn bin_dir(&self) -> PathBuf {
        self.data_dir.join("bin")
    }

    /// Expected path for the managed `ffmpeg` executable.
    pub fn ffmpeg_bin(&self) -> PathBuf {
        let name = if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        };
        self.bin_dir().join(name)
    }

    /// Expected path for the managed `ffprobe` executable.
    pub fn ffprobe_bin(&self) -> PathBuf {
        let name = if cfg!(windows) {
            "ffprobe.exe"
        } else {
            "ffprobe"
        };
        self.bin_dir().join(name)
    }

    /// Directory where Whisper GGML/GGUF models are cached.
    pub fn models_dir(&self) -> PathBuf {
        self.cache_dir.join("models")
    }

    /// Full path for a cached model filename.
    pub fn model_path(&self, filename: &str) -> PathBuf {
        self.models_dir().join(filename)
    }
}
