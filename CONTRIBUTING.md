# Contributing to autocap

Thank you for your interest in contributing!

## Prerequisites (Building from Source)

Because `autocap` compiles `whisper.cpp` via `whisper-rs`, you will need:
- **Rust** (stable toolchain via `rustup`)
- **CMake**
- **Clang / LLVM** (`libclang` for `bindgen`)
- **FFmpeg** (or let `autocap setup` download a static build at runtime)

## Development Commands

```bash
# Run all unit tests
cargo test

# Format and lint
cargo fmt --check
cargo clippy --workspace --all-targets

# Build release binary
cargo build --release
```

## Architecture

- `crates/core`: Reusable library containing setup/asset resolution (`setup.rs`, `paths.rs`), audio extraction (`audio.rs`), local Whisper transcription & phrase chunking (`transcribe.rs`, `caption.rs`), and native `cosmic-text` + `tiny-skia` rendering + FFmpeg compositing (`render.rs`, `style.rs`, `video.rs`).
- `crates/cli`: Thin CLI wrapper using `clap` and `indicatif`.

## Pull Requests

1. Keep changes focused and add unit tests for new behavior in `crates/core`.
2. Ensure `cargo fmt --check`, `cargo clippy --workspace --all-targets`, and `cargo test` pass before opening a PR.
