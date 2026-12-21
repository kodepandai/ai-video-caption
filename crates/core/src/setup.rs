use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::error::{AutocapError, Result};
use crate::paths::AppPaths;

/// Metadata for a supported Whisper GGML model.
#[derive(Debug, Clone, Copy)]
pub struct ModelSpec {
    pub id: &'static str,
    pub filename: &'static str,
    pub url: &'static str,
    pub approx_size_mb: u64,
    pub description: &'static str,
}

/// Default Whisper model used when `--model` is omitted (fast + strong Indonesian/multilingual).
pub const DEFAULT_MODEL_ID: &str = "large-v3-turbo";

/// Built-in Whisper model registry hosted on Hugging Face (`ggerganov/whisper.cpp`).
pub const MODELS: &[ModelSpec] = &[
    ModelSpec {
        id: "small",
        filename: "ggml-small.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
        approx_size_mb: 488,
        description: "Fast multilingual model (~488 MB)",
    },
    ModelSpec {
        id: "medium",
        filename: "ggml-medium.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
        approx_size_mb: 1530,
        description: "High-accuracy multilingual model (~1.5 GB)",
    },
    ModelSpec {
        id: "large-v3-turbo",
        filename: "ggml-large-v3-turbo-q5_0.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
        approx_size_mb: 574,
        description: "Recommended: fast & accurate multilingual + Indonesian Q5 (~574 MB)",
    },
];

/// Looks up a model specification by id.
pub fn find_model(id: &str) -> Result<&'static ModelSpec> {
    MODELS
        .iter()
        .find(|m| m.id.eq_ignore_ascii_case(id))
        .ok_or_else(|| {
            let names = MODELS.iter().map(|m| m.id).collect::<Vec<_>>().join(", ");
            AutocapError::UnknownModel(id.to_string(), names)
        })
}

/// Finds an executable by name in the OS `PATH`.
pub fn find_in_path(binary_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let exe_name = if cfg!(windows) && !binary_name.ends_with(".exe") {
        format!("{binary_name}.exe")
    } else {
        binary_name.to_string()
    };

    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(&exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Resolves `ffmpeg` from `PATH` first, then the managed app data `bin` directory.
pub fn resolve_ffmpeg(paths: &AppPaths) -> Option<PathBuf> {
    if let Some(p) = find_in_path("ffmpeg") {
        return Some(p);
    }
    let managed = paths.ffmpeg_bin();
    if managed.is_file() {
        return Some(managed);
    }
    None
}

/// Resolves `ffprobe` from `PATH` first, then the managed app data `bin` directory.
pub fn resolve_ffprobe(paths: &AppPaths) -> Option<PathBuf> {
    if let Some(p) = find_in_path("ffprobe") {
        return Some(p);
    }
    let managed = paths.ffprobe_bin();
    if managed.is_file() {
        return Some(managed);
    }
    None
}

/// Ensures `ffmpeg` (and `ffprobe` when bundled) is available, downloading a static build if needed.
pub fn ensure_ffmpeg<F>(paths: &AppPaths, mut on_progress: F) -> Result<PathBuf>
where
    F: FnMut(u64, Option<u64>),
{
    if let Some(existing) = resolve_ffmpeg(paths) {
        return Ok(existing);
    }

    fs::create_dir_all(paths.bin_dir())?;

    let (url, kind) = static_ffmpeg_url()?;
    let tmp_archive = paths.bin_dir().join("ffmpeg-download.tmp");
    download_to_file(url, &tmp_archive, &mut on_progress)?;

    match kind {
        ArchiveKind::TarXz => extract_ffmpeg_tar_xz(&tmp_archive, &paths.bin_dir())?,
        ArchiveKind::Zip => extract_ffmpeg_zip(&tmp_archive, &paths.bin_dir())?,
    }
    let _ = fs::remove_file(&tmp_archive);

    resolve_ffmpeg(paths).ok_or_else(|| {
        AutocapError::FfmpegUnavailable("archive extracted but ffmpeg binary not found".into())
    })
}

/// Ensures the requested Whisper model exists in the cache, downloading it if missing.
pub fn ensure_model<F>(paths: &AppPaths, model_id: &str, mut on_progress: F) -> Result<PathBuf>
where
    F: FnMut(u64, Option<u64>),
{
    let spec = find_model(model_id)?;
    let target = paths.model_path(spec.filename);
    if target.is_file() {
        return Ok(target);
    }

    fs::create_dir_all(paths.models_dir())?;
    let part = paths.models_dir().join(format!("{}.part", spec.filename));
    download_to_file(spec.url, &part, &mut on_progress)?;
    fs::rename(&part, &target)?;
    Ok(target)
}

#[derive(Debug, Clone, Copy)]
enum ArchiveKind {
    TarXz,
    Zip,
}

fn static_ffmpeg_url() -> Result<(&'static str, ArchiveKind)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Ok((
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz",
            ArchiveKind::TarXz,
        )),
        ("linux", "aarch64") => Ok((
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linuxarm64-gpl.tar.xz",
            ArchiveKind::TarXz,
        )),
        ("windows", "x86_64") => Ok((
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
            ArchiveKind::Zip,
        )),
        ("macos", _) => Ok((
            "https://evermeet.cx/ffmpeg/getrelease/zip",
            ArchiveKind::Zip,
        )),
        (os, arch) => Err(AutocapError::FfmpegUnavailable(format!(
            "unsupported platform {os}/{arch}; please install ffmpeg manually in PATH"
        ))),
    }
}

fn download_to_file<F>(url: &str, dest: &Path, on_progress: &mut F) -> Result<()>
where
    F: FnMut(u64, Option<u64>),
{
    let client = reqwest::blocking::Client::builder()
        .timeout(None)
        .build()?;
    let mut resp = client.get(url).send()?.error_for_status()?;
    let total = resp.content_length();
    let mut file = File::create(dest)?;
    let mut buf = [0u8; 64 * 1024];
    let mut downloaded = 0u64;

    loop {
        let n = resp.read(&mut buf)?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        downloaded += n as u64;
        on_progress(downloaded, total);
    }
    file.flush()?;
    Ok(())
}

fn extract_ffmpeg_tar_xz(archive_path: &Path, out_dir: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let decompressor = xz2::read::XzDecoder::new(file);
    let mut archive = tar::Archive::new(decompressor);

    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?;
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == "ffmpeg" || name == "ffprobe" {
            let dest = out_dir.join(name);
            entry.unpack(&dest)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))?;
            }
        }
    }
    Ok(())
}

fn extract_ffmpeg_zip(archive_path: &Path, out_dir: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| AutocapError::FfmpegUnavailable(format!("invalid zip archive: {e}")))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| AutocapError::FfmpegUnavailable(format!("zip entry error: {e}")))?;
        let Some(name) = Path::new(entry.name())
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
        else {
            continue;
        };
        if name == "ffmpeg" || name == "ffmpeg.exe" || name == "ffprobe" || name == "ffprobe.exe" {
            let dest = out_dir.join(&name);
            let mut out = File::create(&dest)?;
            std::io::copy(&mut entry, &mut out)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))?;
            }
        }
    }
    Ok(())
}
