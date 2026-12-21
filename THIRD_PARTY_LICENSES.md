# Third-Party Licenses & Notices

## Bundled Fonts (`crates/core/assets/fonts/`)

`autocap` embeds the following open-source fonts directly in the binary so caption rendering works identically across Linux, macOS, and Windows without requiring system font installation:

- **`NotoSans-Bold.ttf`** — Copyright © Google LLC. Licensed under the **SIL Open Font License, Version 1.1 (OFL-1.1)**.
- **`NotoSerifDisplay-BoldItalic.ttf`** — Copyright © Google LLC. Licensed under the **SIL Open Font License, Version 1.1 (OFL-1.1)**.

Full SIL OFL 1.1 text: <https://scripts.sil.org/OFL>

## Runtime Dependencies

- **whisper.cpp** (via `whisper-rs`) — MIT License.
- **FFmpeg** (resolved from `PATH` or auto-downloaded during `autocap setup`) — GPL/LGPL depending on build configuration.
