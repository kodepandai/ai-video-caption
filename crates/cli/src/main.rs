use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use autocap_core::audio::extract_pcm_16khz;
use autocap_core::caption::CaptionDocument;
use autocap_core::paths::AppPaths;
use autocap_core::setup::{
    ensure_ffmpeg, ensure_model, find_model, resolve_ffprobe, DEFAULT_MODEL_ID,
};
use autocap_core::style::{find_preset, parse_vertical_pos, DEFAULT_STYLE_ID};
use autocap_core::transcribe::{transcribe_pcm, TranscribeOptions};
use autocap_core::video::render_captioned_video;
use clap::{Args, Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};

#[derive(Parser)]
#[command(
    name = "autocap",
    version,
    about = "Local, high-performance CapCut-style auto-captions for video",
    args_conflicts_with_subcommands = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    #[command(flatten)]
    direct: DirectArgs,
}

#[derive(Args)]
struct DirectArgs {
    /// Input video file (for 1-step direct captioning)
    #[arg(value_name = "INPUT")]
    input: Option<PathBuf>,

    /// Output video path
    #[arg(short, long, value_name = "OUTPUT")]
    output: Option<PathBuf>,

    /// Spoken language code (e.g. "id", "en", or "auto")
    #[arg(short, long, default_value = "id")]
    lang: String,

    /// Whisper model tier ("small", "medium", "large-v3-turbo")
    #[arg(short, long, default_value = DEFAULT_MODEL_ID)]
    model: String,

    /// Caption style preset ("capcut-pop", "classic-yellow", "clean-white")
    #[arg(short, long, default_value = DEFAULT_STYLE_ID)]
    style: String,

    /// Vertical caption position: ratio in 0.0..=1.0 (e.g. 0.85) or alias ("top", "center", "bottom")
    #[arg(long, value_name = "VALUE")]
    pos: Option<String>,

    /// Optional path to also save the generated captions.json
    #[arg(long, value_name = "PATH")]
    save_json: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Commands {
    /// Download/verify FFmpeg and the Whisper model for offline use
    Setup {
        /// Whisper model tier to pre-download
        #[arg(short, long, default_value = DEFAULT_MODEL_ID)]
        model: String,
    },
    /// Step 1: Transcribe video audio to an editable captions.json file
    Transcribe {
        /// Input video file
        input: PathBuf,
        /// Output JSON path
        #[arg(short, long, default_value = "captions.json")]
        output: PathBuf,
        /// Spoken language code (e.g. "id", "en", or "auto")
        #[arg(short, long, default_value = "id")]
        lang: String,
        /// Whisper model tier ("small", "medium", "large-v3-turbo")
        #[arg(short, long, default_value = DEFAULT_MODEL_ID)]
        model: String,
    },
    /// Step 2: Render captions.json onto a video file
    Render {
        /// Input video file
        input: PathBuf,
        /// Path to captions.json
        #[arg(short, long)]
        captions: PathBuf,
        /// Output video path
        #[arg(short, long)]
        output: PathBuf,
        /// Caption style preset ("capcut-pop", "classic-yellow", "clean-white")
        #[arg(short, long, default_value = DEFAULT_STYLE_ID)]
        style: String,
        /// Vertical caption position: ratio in 0.0..=1.0 (e.g. 0.85) or alias ("top", "center", "bottom")
        #[arg(long, value_name = "VALUE")]
        pos: Option<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Setup { model }) => run_setup(&model),
        Some(Commands::Transcribe {
            input,
            output,
            lang,
            model,
        }) => run_transcribe(&input, &output, &lang, &model),
        Some(Commands::Render {
            input,
            captions,
            output,
            style,
            pos,
        }) => run_render(&input, &captions, &output, &style, pos.as_deref()),
        None => {
            let input = cli
                .direct
                .input
                .context("missing <INPUT> video path (run `autocap --help` for usage)")?;
            let output = cli
                .direct
                .output
                .unwrap_or_else(|| default_output_path(&input));
            run_direct(
                &input,
                &output,
                &cli.direct.lang,
                &cli.direct.model,
                &cli.direct.style,
                cli.direct.pos.as_deref(),
                cli.direct.save_json.as_deref(),
            )
        }
    }
}

fn default_output_path(input: &Path) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let ext = input.extension().and_then(|s| s.to_str()).unwrap_or("mp4");
    input.with_file_name(format!("{stem}_captioned.{ext}"))
}

fn run_setup(model_id: &str) -> Result<()> {
    let paths = AppPaths::resolve()?;
    let spec = find_model(model_id)?;

    println!("Checking FFmpeg...");
    let ffmpeg = ensure_ffmpeg_with_bar(&paths)?;
    println!("  FFmpeg ready: {}", ffmpeg.display());

    println!(
        "Checking Whisper model '{}' ({})...",
        spec.id, spec.description
    );
    let model_path = ensure_model_with_bar(&paths, model_id)?;
    println!("  Model ready: {}", model_path.display());

    println!("Setup complete. You are ready to run `autocap <video> -o <output>`.");
    Ok(())
}

fn run_transcribe(input: &Path, output: &Path, lang: &str, model_id: &str) -> Result<()> {
    let paths = AppPaths::resolve()?;
    let ffmpeg = ensure_ffmpeg_with_bar(&paths)?;
    let model_path = ensure_model_with_bar(&paths, model_id)?;

    let doc = transcribe_video_with_spinner(&ffmpeg, &model_path, input, lang)?;
    let json = serde_json::to_string_pretty(&doc)?;
    fs::write(output, json)?;
    println!(
        "Saved {} caption chunks to {}",
        doc.chunks.len(),
        output.display()
    );
    Ok(())
}

fn run_render(
    input: &Path,
    captions_path: &Path,
    output: &Path,
    style_id: &str,
    pos: Option<&str>,
) -> Result<()> {
    let paths = AppPaths::resolve()?;
    let ffmpeg = ensure_ffmpeg_with_bar(&paths)?;
    let ffprobe = resolve_ffprobe(&paths);
    let mut preset = find_preset(style_id)?.clone();
    if let Some(pos_str) = pos {
        preset = preset.with_vertical_pos(parse_vertical_pos(pos_str)?);
    }

    let raw = fs::read_to_string(captions_path)
        .with_context(|| format!("failed to read {}", captions_path.display()))?;
    let doc: CaptionDocument = serde_json::from_str(&raw)
        .with_context(|| format!("invalid JSON in {}", captions_path.display()))?;

    render_video_with_bar(&ffmpeg, ffprobe.as_deref(), input, output, &doc, &preset)?;
    println!("Rendered captioned video to {}", output.display());
    Ok(())
}

fn run_direct(
    input: &Path,
    output: &Path,
    lang: &str,
    model_id: &str,
    style_id: &str,
    pos: Option<&str>,
    save_json: Option<&Path>,
) -> Result<()> {
    let paths = AppPaths::resolve()?;
    let ffmpeg = ensure_ffmpeg_with_bar(&paths)?;
    let ffprobe = resolve_ffprobe(&paths);
    let model_path = ensure_model_with_bar(&paths, model_id)?;
    let mut preset = find_preset(style_id)?.clone();
    if let Some(pos_str) = pos {
        preset = preset.with_vertical_pos(parse_vertical_pos(pos_str)?);
    }

    let doc = transcribe_video_with_spinner(&ffmpeg, &model_path, input, lang)?;
    if let Some(json_path) = save_json {
        fs::write(json_path, serde_json::to_string_pretty(&doc)?)?;
        println!("Saved captions JSON to {}", json_path.display());
    }

    render_video_with_bar(&ffmpeg, ffprobe.as_deref(), input, output, &doc, &preset)?;
    println!("Done! Output written to {}", output.display());
    Ok(())
}

fn ensure_ffmpeg_with_bar(paths: &AppPaths) -> Result<PathBuf> {
    let mut pb: Option<ProgressBar> = None;
    let bin = ensure_ffmpeg(paths, |downloaded, total| {
        let bar = pb.get_or_insert_with(|| make_download_bar("Downloading FFmpeg", total));
        bar.set_position(downloaded);
    })?;
    if let Some(bar) = pb {
        bar.finish_with_message("FFmpeg downloaded");
    }
    Ok(bin)
}

fn ensure_model_with_bar(paths: &AppPaths, model_id: &str) -> Result<PathBuf> {
    let mut pb: Option<ProgressBar> = None;
    let label = format!("Downloading Whisper ({model_id})");
    let path = ensure_model(paths, model_id, |downloaded, total| {
        let bar = pb.get_or_insert_with(|| make_download_bar(&label, total));
        bar.set_position(downloaded);
    })?;
    if let Some(bar) = pb {
        bar.finish_with_message("Model downloaded");
    }
    Ok(path)
}

fn transcribe_video_with_spinner(
    ffmpeg: &Path,
    model_path: &Path,
    input: &Path,
    lang: &str,
) -> Result<CaptionDocument> {
    let spinner = ProgressBar::new_spinner();
    spinner.set_style(
        ProgressStyle::default_spinner()
            .template("{spinner:.green} {msg}")
            .unwrap(),
    );
    spinner.enable_steady_tick(std::time::Duration::from_millis(80));
    spinner.set_message("Extracting audio (16kHz PCM)...");

    let pcm = extract_pcm_16khz(ffmpeg, input)?;
    spinner.set_message(format!(
        "Transcribing locally with Whisper (lang={lang})..."
    ));

    let doc = transcribe_pcm(
        model_path,
        &pcm,
        &TranscribeOptions {
            language: lang.to_string(),
            ..Default::default()
        },
    )?;
    spinner.finish_with_message(format!("Transcribed {} chunks", doc.chunks.len()));
    Ok(doc)
}

fn render_video_with_bar(
    ffmpeg: &Path,
    ffprobe: Option<&Path>,
    input: &Path,
    output: &Path,
    doc: &CaptionDocument,
    preset: &autocap_core::style::StylePreset,
) -> Result<()> {
    let mut pb: Option<ProgressBar> = None;
    render_captioned_video(
        ffmpeg,
        ffprobe,
        input,
        output,
        doc,
        preset,
        |current, total| {
            let bar = pb.get_or_insert_with(|| {
                let b = ProgressBar::new(total);
                b.set_style(
                    ProgressStyle::default_bar()
                        .template("{spinner:.cyan} Rendering [{bar:32.cyan/blue}] {pos}/{len} frames ({eta})")
                        .unwrap()
                        .progress_chars("##-"),
                );
                b
            });
            bar.set_position(current);
        },
    )?;
    if let Some(bar) = pb {
        bar.finish_with_message("Video rendered");
    }
    Ok(())
}

fn make_download_bar(label: &str, total: Option<u64>) -> ProgressBar {
    let bar = match total {
        Some(len) => {
            let b = ProgressBar::new(len);
            b.set_style(
                ProgressStyle::default_bar()
                    .template(&format!(
                        "{{spinner:.yellow}} {label} [{{bar:30.yellow/blue}}] {{bytes}}/{{total_bytes}} ({{eta}})"
                    ))
                    .unwrap()
                    .progress_chars("##-"),
            );
            b
        }
        None => {
            let b = ProgressBar::new_spinner();
            b.set_style(
                ProgressStyle::default_spinner()
                    .template(&format!("{{spinner:.yellow}} {label} {{bytes}}"))
                    .unwrap(),
            );
            b
        }
    };
    bar
}
