# cli-caption-workflow Specification

## Requirements

### Requirement: 1-step direct captioning command
The system SHALL support a 1-step command (`autocap <input> -o <output>`) that runs transcription in memory and immediately renders the captioned output video without requiring manual JSON review.

#### Scenario: Quick 1-step caption generation
- **WHEN** user runs `autocap input.mp4 -o output.mp4 --lang id`
- **THEN** the system transcribes the audio, renders captions, and writes `output.mp4` in a single invocation

#### Scenario: 1-step with JSON backup
- **WHEN** user runs `autocap input.mp4 -o output.mp4 --save-json captions.json`
- **THEN** the system writes both `output.mp4` and `captions.json` for optional later re-rendering

### Requirement: 2-step transcribe and render subcommands
The system SHALL provide separate `transcribe` and `render` subcommands so users can inspect and edit `captions.json` before burning captions into video.

#### Scenario: 2-step workflow with manual typo correction
- **WHEN** user runs `autocap transcribe input.mp4 -o captions.json`, edits a misspelled word in `captions.json`, and then runs `autocap render input.mp4 -c captions.json -o output.mp4`
- **THEN** the rendered `output.mp4` reflects the edited text without re-running speech recognition

### Requirement: Modular core and CLI separation
The system SHALL encapsulate transcription, caption data modeling, setup/asset resolution, and rendering in a `core` library crate, with `cli` acting purely as argument parsing and terminal progress presentation.

#### Scenario: Core API independence from CLI
- **WHEN** inspecting `crates/core`
- **THEN** no `clap` or terminal-specific UI types are required in the core library public API
