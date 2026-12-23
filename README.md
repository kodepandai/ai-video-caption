# autocap

Fast, 100% local, cross-platform **CapCut-style auto-captions** CLI written in Rust.

`autocap` transcribes speech offline with word-level timestamps (`whisper-rs`) and renders kinetic typography (active-word color highlights, mixed bold sans-serif + italic serif emphasis, outlines, drop shadows, and pop animations) directly in Rust (`cosmic-text` + `tiny-skia`) before compositing onto your video with FFmpeg.

## Features

- **100% Offline & Local**: Runs Whisper locally (CPU, with optional `cuda`, `vulkan`, or `metal` GPU acceleration). No API keys or cloud subscriptions required.
- **CapCut-Style Kinetic Typography**:
  - Word-level active highlighting (e.g. lime green or classic yellow).
  - Mixed typography per word (bold sans-serif paired with italic serif emphasis).
  - Crisp outlines, drop shadows, and subtle pop animations.
  - Phrase-aware chunking (2–4 words) that avoids orphaned punctuation or dangling connectors.
- **Zero-Friction Cross-Platform Setup**: `autocap setup` auto-resolves or downloads static FFmpeg and Whisper models, and default fonts are embedded inside the binary.
- **1-Step or 2-Step Workflow**:
  - **1-step**: `autocap video.mp4 -o out.mp4` for instant results.
  - **2-step**: `autocap transcribe` → edit `captions.json` → `autocap render` to fix typos or customize per-word `"style": "emphasis"` without re-running AI transcription.

## Installation

### Option 1: Prebuilt Binaries (Recommended)

Download the archive for your OS from [GitHub Releases](https://github.com/kodepandai/autocap/releases):

- **Linux (`autocap-linux-x86_64.tar.gz`)**
  ```bash
  tar -xzf autocap-linux-x86_64.tar.gz
  chmod +x autocap
  sudo mv autocap /usr/local/bin/
  ```
- **macOS (`autocap-macos-arm64.tar.gz`, Apple Silicon)**
  ```bash
  tar -xzf autocap-macos-arm64.tar.gz
  chmod +x autocap
  xattr -d com.apple.quarantine autocap 2>/dev/null || true
  sudo mv autocap /usr/local/bin/
  ```
- **Windows (`autocap-windows-x86_64.zip`)**
  1. Right-click the `.zip` file and select **Extract All...**.
  2. *(Optional)* Move `autocap.exe` to a permanent folder (e.g., `C:\Program Files\autocap\`) and add that folder to your **System Environment Variables → `Path`** so you can run `autocap` from any terminal.
  3. If you don't add it to `Path`, open a terminal inside the extracted folder and run `autocap setup` (Command Prompt) or `.\autocap setup` (PowerShell) — both `autocap` and `autocap.exe` work.

### Option 2: Build from Source

Prerequisites: **Rust** (1.80+), **CMake**, and **Clang** (`libclang` for `whisper-rs` bindings).

```bash
git clone https://github.com/kodepandai/autocap.git
cd autocap
cargo install --path crates/cli
```

*(Optional GPU acceleration: pass `--features cuda`, `--features vulkan`, or `--features metal`.)*

## Quick Start

### 1. First-Time Setup

Downloads the default multilingual Whisper model (`large-v3-turbo`, ~574 MB) and ensures FFmpeg is available:

```bash
autocap setup
```

### 2. Fast 1-Step Captioning

```bash
# Default: Indonesian (--lang id), CapCut pop style (--style capcut-pop)
autocap input.mp4 -o output.mp4

# Auto-detect language and also save editable captions.json
autocap input.mp4 -o output.mp4 --lang auto --save-json captions.json
```

### 3. 2-Step Workflow (Review & Edit Before Rendering)

```bash
# Step 1: Transcribe audio to captions.json
autocap transcribe input.mp4 -o captions.json --lang id

# (Optional) Open captions.json to fix words or set "style": "emphasis"

# Step 2: Render captions onto video
autocap render input.mp4 -c captions.json -o output.mp4 --style capcut-pop
```

## CLI Options

- `--lang <CODE>`: Spoken language (`id` default, `en`, `auto`, or any Whisper ISO code).
- `--model <TIER>`: Whisper model (`large-v3-turbo` default, `small`, `medium`).
- `--style <PRESET>`: Visual preset (`capcut-pop` default, `classic-yellow`, `clean-white`).
- `--pos <VALUE>`: Vertical caption position as a ratio in `0.0..=1.0` (e.g. `0.85`) or alias (`top`, `center`, `bottom`). Defaults to the preset's built-in position (`0.72` / `0.74`).
- `--save-json <PATH>`: Save `captions.json` during a 1-step run.

## Contributing

Contributions are welcome! Please see [CONTRIBUTING.md](CONTRIBUTING.md) for build setup and guidelines.

## License

Licensed under the [MIT License](LICENSE). See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for bundled font notices.
