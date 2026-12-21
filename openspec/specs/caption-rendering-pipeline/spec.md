# caption-rendering-pipeline Specification

## Requirements

### Requirement: Native Rust kinetic typography rendering
The system SHALL shape and rasterize caption chunks into RGBA pixel buffers using `cosmic-text` and `tiny-skia`, supporting CapCut-style active-word color highlighting, mixed font styles (bold sans-serif and italic serif), outlines, and drop shadows.

#### Scenario: Active word highlight transition
- **WHEN** playback timestamp `t` falls within word `i` (`start_ms <= t <= end_ms`) of a chunk
- **THEN** word `i` is rendered with the active highlight color while other words in the chunk use the base style

#### Scenario: Mixed font emphasis styling
- **WHEN** a word is marked with an emphasis hint (via heuristic rule or `captions.json` style tag)
- **THEN** that word is rendered using the paired emphasis font (e.g., italic serif) while surrounding words use the primary bold sans-serif font

### Requirement: Bounding-box overlay compositing via FFmpeg
The system SHALL render only the caption bounding-box region (not full-frame transparent overlays when unnecessary) and pipe RGBA frames to FFmpeg's `overlay` filter to composite captions onto the source video while preserving the original audio stream.

#### Scenario: Burn-in captions onto vertical 9:16 video
- **WHEN** rendering `captions.json` onto a 1080x1920 video
- **THEN** the output video contains the burned-in animated captions positioned in the safe lower-center zone with original audio preserved

#### Scenario: Silent/gap frames with no active caption
- **WHEN** the current video timestamp has no active caption chunk
- **THEN** the renderer emits an empty/transparent bounding-box frame (or reuses cached empty frame) without visual artifacts

### Requirement: Configurable style presets
The system SHALL provide built-in style presets (including a default CapCut-style preset) selectable via `--style <preset>`.

#### Scenario: Selecting a built-in preset
- **WHEN** user passes `--style capcut-pop`
- **THEN** the renderer applies the preset's colors, font pairing, outline/shadow, and pop animation parameters

### Requirement: Configurable vertical position override
The system SHALL allow callers to override a style preset's default `vertical_pos_ratio` with a custom ratio in `0.0..=1.0` (or named alias `top` = `0.15`, `center` = `0.50`, `bottom` = `0.85`), clamping the resulting overlay bounding box within the video frame bounds.

#### Scenario: Applying a custom numeric vertical position
- **WHEN** rendering captions onto a 1080x1920 video with `vertical_pos_ratio` overridden to `0.85`
- **THEN** `OverlayBox::for_video` centers the caption bounding box around `0.85 * 1920` (clamped within `[0, 1920 - height]`)

#### Scenario: Rejecting an out-of-range vertical position
- **WHEN** `parse_vertical_pos` is called with `"-0.1"`, `"1.5"`, `"NaN"`, or `"invalid"`
- **THEN** the system returns an error describing the valid range (`0.0` to `1.0`) and supported aliases (`top`, `center`, `bottom`)
