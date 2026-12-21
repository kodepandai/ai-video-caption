# cli-setup-onboarding Specification

## Requirements

### Requirement: Cross-platform setup subcommand
The system SHALL provide an `autocap setup` subcommand that prepares the local runtime environment (FFmpeg binary and default Whisper model) without requiring `make`, shell scripts, or manual `PATH` configuration on Linux, macOS, or Windows.

#### Scenario: Successful first-time setup
- **WHEN** user runs `autocap setup` on a machine without cached models or FFmpeg in `PATH`
- **THEN** the system resolves or downloads a static FFmpeg binary into the OS-standard app data directory and downloads the default multilingual Whisper model into the OS-standard cache directory with progress output

#### Scenario: Idempotent re-run
- **WHEN** user runs `autocap setup` when FFmpeg and the requested Whisper model are already present
- **THEN** the system verifies their presence and skips redundant downloads

### Requirement: FFmpeg binary resolution
The system SHALL resolve the FFmpeg executable by checking `PATH` first, then the app data binary directory, and SHALL auto-download a platform-appropriate static build if neither exists.

#### Scenario: FFmpeg already installed in PATH
- **WHEN** `ffmpeg` is available in the user's `PATH`
- **THEN** the system uses the existing `ffmpeg` executable without downloading a duplicate binary

#### Scenario: FFmpeg missing on Windows or Linux
- **WHEN** `ffmpeg` is not found in `PATH` or the app data directory
- **THEN** the system downloads and extracts the static FFmpeg binary for the current OS and architecture into the app data directory

### Requirement: Whisper model cache management
The system SHALL support selecting a Whisper model tier (e.g., `small`, `medium`, `large-v3-turbo`) via `--model` and downloading missing GGML/GGUF model files into the user's cache directory.

#### Scenario: Missing model on transcribe or 1-step run
- **WHEN** user runs a transcription command specifying a model not yet in the local cache
- **THEN** the system prompts or automatically downloads the model file with progress feedback before starting transcription

### Requirement: Embedded default fonts
The system SHALL embed default open-source fonts (at minimum one bold sans-serif and one italic serif font) directly inside the compiled binary so caption rendering requires zero OS font installation.

#### Scenario: Rendering on a minimal OS without user-installed fonts
- **WHEN** user runs caption rendering on a fresh Linux, macOS, or Windows environment
- **THEN** the renderer loads the embedded fonts from memory and produces identical typography
