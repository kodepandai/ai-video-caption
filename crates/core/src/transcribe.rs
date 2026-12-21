use std::path::Path;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::caption::{build_caption_document, CaptionDocument, CaptionWord, WordStyle};
use crate::error::{AutocapError, Result};

/// Options controlling local Whisper transcription.
#[derive(Debug, Clone)]
pub struct TranscribeOptions {
    /// Language code (e.g. `"id"`, `"en"`, or `"auto"` for auto-detection).
    pub language: String,
    /// Maximum words per display chunk (default: 3).
    pub max_words_per_chunk: usize,
    /// Silence gap in ms that forces a new chunk (default: 450).
    pub max_pause_ms: u64,
}

impl Default for TranscribeOptions {
    fn default() -> Self {
        Self {
            language: "id".to_string(),
            max_words_per_chunk: 3,
            max_pause_ms: 450,
        }
    }
}

/// Runs local `whisper-rs` transcription on 16kHz mono `f32` PCM samples
/// and returns a chunked `CaptionDocument` with word-level timestamps.
pub fn transcribe_pcm(
    model_path: &Path,
    pcm_samples: &[f32],
    opts: &TranscribeOptions,
) -> Result<CaptionDocument> {
    let ctx = WhisperContext::new_with_params(
        model_path.to_string_lossy().as_ref(),
        WhisperContextParameters::default(),
    )
    .map_err(|e| AutocapError::WhisperFailed(format!("failed to load model: {e}")))?;

    let mut state = ctx
        .create_state()
        .map_err(|e| AutocapError::WhisperFailed(format!("failed to create state: {e}")))?;

    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_token_timestamps(true);
    params.set_split_on_word(true);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);

    let lang = opts.language.trim();
    if lang.eq_ignore_ascii_case("auto") || lang.is_empty() {
        params.set_language(None);
    } else {
        params.set_language(Some(lang));
    }

    state
        .full(params, pcm_samples)
        .map_err(|e| AutocapError::WhisperFailed(format!("inference failed: {e}")))?;

    let mut raw_words: Vec<CaptionWord> = Vec::new();

    for segment in state.as_iter() {
        let seg_start_ms = (segment.start_timestamp().max(0) as u64) * 10;
        let seg_end_ms = (segment.end_timestamp().max(0) as u64) * 10;

        let n_tokens = segment.n_tokens();
        for tok_idx in 0..n_tokens {
            let Some(token) = segment.get_token(tok_idx) else {
                continue;
            };
            let Ok(tok_text) = token.to_str_lossy() else {
                continue;
            };

            // Skip Whisper control/special tokens like `[_BEG_]`, `[_TT_100]`, `[BLANK_AUDIO]`.
            let trimmed = tok_text.trim();
            if trimmed.is_empty() || (trimmed.starts_with('[') && trimmed.ends_with(']')) {
                continue;
            }

            let tdata = token.token_data();
            let mut start_ms = (tdata.t0.max(0) as u64) * 10;
            let mut end_ms = (tdata.t1.max(0) as u64) * 10;
            if start_ms == 0 && end_ms == 0 {
                start_ms = seg_start_ms;
                end_ms = seg_end_ms;
            }
            if end_ms < start_ms {
                end_ms = start_ms;
            }

            // Attach punctuation directly to the preceding word so it never hangs alone.
            if is_standalone_punct(trimmed) {
                if let Some(prev) = raw_words.last_mut() {
                    prev.text.push_str(trimmed);
                    prev.end_ms = prev.end_ms.max(end_ms);
                }
                continue;
            }

            let starts_new_word = tok_text.starts_with(' ') || raw_words.is_empty();

            if starts_new_word {
                raw_words.push(CaptionWord {
                    text: trimmed.to_string(),
                    start_ms,
                    end_ms,
                    style: WordStyle::Default,
                });
            } else if let Some(prev) = raw_words.last_mut() {
                prev.text.push_str(trimmed);
                prev.end_ms = prev.end_ms.max(end_ms);
            }
        }
    }

    let detected_lang = if lang.eq_ignore_ascii_case("auto") {
        let lang_id = state.full_lang_id_from_state();
        whisper_rs::get_lang_str(lang_id)
            .unwrap_or("auto")
            .to_string()
    } else {
        lang.to_string()
    };

    Ok(build_caption_document(
        detected_lang,
        raw_words,
        opts.max_words_per_chunk,
        opts.max_pause_ms,
    ))
}

fn is_standalone_punct(s: &str) -> bool {
    matches!(s, "." | "," | "!" | "?" | ";" | ":")
}
