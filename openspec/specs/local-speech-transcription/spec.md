# local-speech-transcription Specification

## Requirements

### Requirement: Audio extraction to Whisper PCM format
The system SHALL extract the audio track from any FFmpeg-supported input video into 16kHz mono 32-bit float PCM suitable for `whisper-rs`.

#### Scenario: Valid video with audio track
- **WHEN** a valid `.mp4` or `.mov` video with an audio stream is provided
- **THEN** the system extracts 16kHz mono PCM audio without writing uncleaned temporary files on completion

#### Scenario: Video without audio stream
- **WHEN** an input video has no audio stream
- **THEN** the system fails fast with a clear, actionable error message

### Requirement: Local multilingual speech-to-text with word timestamps
The system SHALL transcribe extracted audio locally using `whisper-rs` with multilingual models, defaulting to Indonesian (`--lang id`) while supporting `auto` and other ISO language codes, and SHALL produce word-level start and end timestamps in milliseconds.

#### Scenario: Indonesian speech transcription
- **WHEN** user runs transcription with `--lang id` on an Indonesian talking-head video
- **THEN** the system produces word entries each containing `word`, `start_ms`, and `end_ms`

#### Scenario: Multilingual auto-detection
- **WHEN** user runs transcription with `--lang auto`
- **THEN** the system detects the spoken language and outputs word-level timestamps

### Requirement: Structured captions JSON output
The system SHALL serialize transcribed captions into a versioned `captions.json` format organized into display chunks (2-4 words per chunk by default) containing per-word timestamps and optional style metadata (`emphasis`, `highlight`).

#### Scenario: Export editable captions JSON
- **WHEN** transcription completes
- **THEN** each chunk in `captions.json` contains a list of words with `text`, `start_ms`, `end_ms`, and optional `style` hint fields that users or future LLM passes can edit
