use serde::{Deserialize, Serialize};

/// Current schema version for `captions.json`.
pub const CAPTION_SCHEMA_VERSION: u32 = 1;

/// Soft character budget per on-screen caption chunk for natural phrasing.
const MAX_CHUNK_CHARS: usize = 22;

/// Root serializable caption document (`captions.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CaptionDocument {
    pub version: u32,
    pub language: String,
    pub chunks: Vec<CaptionChunk>,
}

/// A short display group of words shown together on screen.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CaptionChunk {
    pub id: usize,
    pub start_ms: u64,
    pub end_ms: u64,
    pub words: Vec<CaptionWord>,
}

/// Individual spoken word with millisecond timestamps and optional visual style hint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CaptionWord {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
    #[serde(default)]
    pub style: WordStyle,
}

/// Visual typography role for a single word.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum WordStyle {
    #[default]
    Default,
    Emphasis,
}

struct PreparedWord {
    word: CaptionWord,
    ends_sentence: bool,
    ends_clause: bool,
}

/// Groups raw word-level timestamps into natural CapCut-style phrase chunks
/// (avoiding orphaned punctuation, dangling connectors, and split "X dan Y" pairs).
pub fn build_caption_document(
    language: impl Into<String>,
    raw_words: Vec<CaptionWord>,
    max_words_per_chunk: usize,
    max_pause_ms: u64,
) -> CaptionDocument {
    // 1. Merge any standalone punctuation tokens into the preceding word.
    let mut merged: Vec<CaptionWord> = Vec::with_capacity(raw_words.len());
    for mut word in raw_words {
        let trimmed = word.text.trim().to_string();
        if trimmed.is_empty() {
            continue;
        }
        if is_punctuation_only(&trimmed) {
            if let Some(prev) = merged.last_mut() {
                prev.text.push_str(&trimmed);
                prev.end_ms = prev.end_ms.max(word.end_ms);
            }
            continue;
        }
        word.text = trimmed;
        merged.push(word);
    }

    // 2. Capture sentence/clause boundaries, then strip `.` `,` `;` `:` for clean CapCut styling.
    let prepared: Vec<PreparedWord> = merged
        .into_iter()
        .map(|mut w| {
            let sent = ends_sentence(&w.text);
            let clause = ends_clause(&w.text);
            let cleaned = w
                .text
                .trim_end_matches(|c| matches!(c, '.' | ',' | ';' | ':'))
                .to_string();
            if !cleaned.is_empty() {
                w.text = cleaned;
            }
            PreparedWord {
                word: w,
                ends_sentence: sent,
                ends_clause: clause,
            }
        })
        .collect();

    let max_words = max_words_per_chunk.max(1);
    let mut chunks = Vec::new();
    let mut current: Vec<PreparedWord> = Vec::new();

    for idx in 0..prepared.len() {
        let item = &prepared[idx];
        let next_text = prepared.get(idx + 1).map(|n| n.word.text.as_str());

        if let Some(prev) = current.last() {
            let pause = item.word.start_ms.saturating_sub(prev.word.end_ms);
            let current_chars: usize = current.iter().map(|p| p.word.text.len() + 1).sum();
            let projected_chars = current_chars + item.word.text.len();

            let hit_hard_pause = pause > max_pause_ms;
            let hit_sentence_end = prev.ends_sentence;
            let hit_clause_comma =
                prev.ends_clause && (current.len() >= 2 || prev.word.text.len() >= 8);

            // Keep "X dan/atau Y" pairs together when we already have >= 2 words.
            let starts_paired_conjunction = current.len() >= 2
                && !is_connector(&item.word.text)
                && next_text.is_some_and(is_pairing_conjunction);

            let prev_is_connector = is_connector(&prev.word.text);
            let over_word_limit = if prev_is_connector && projected_chars <= MAX_CHUNK_CHARS {
                current.len() > max_words
            } else {
                current.len() >= max_words
                    || (current.len() >= 2 && projected_chars > MAX_CHUNK_CHARS)
            };

            if hit_hard_pause
                || hit_sentence_end
                || hit_clause_comma
                || starts_paired_conjunction
                || over_word_limit
            {
                // Avoid leaving a dangling connector at the end of a chunk.
                if !hit_hard_pause
                    && !hit_sentence_end
                    && !hit_clause_comma
                    && current.len() >= 2
                    && prev_is_connector
                {
                    let carried = current.pop().unwrap();
                    push_chunk(&mut chunks, std::mem::take(&mut current));
                    current.push(carried);
                } else {
                    push_chunk(&mut chunks, std::mem::take(&mut current));
                }
            }
        }

        current.push(PreparedWord {
            word: item.word.clone(),
            ends_sentence: item.ends_sentence,
            ends_clause: item.ends_clause,
        });
    }

    if !current.is_empty() {
        push_chunk(&mut chunks, current);
    }

    CaptionDocument {
        version: CAPTION_SCHEMA_VERSION,
        language: language.into(),
        chunks,
    }
}

fn is_punctuation_only(s: &str) -> bool {
    s.chars()
        .all(|c| matches!(c, '.' | ',' | '!' | '?' | ';' | ':'))
}

fn ends_sentence(word: &str) -> bool {
    word.ends_with('.') || word.ends_with('!') || word.ends_with('?')
}

fn ends_clause(word: &str) -> bool {
    word.ends_with(',') || word.ends_with(';') || word.ends_with(':')
}

fn is_pairing_conjunction(word: &str) -> bool {
    let bare = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_ascii_lowercase();
    matches!(bare.as_str(), "dan" | "atau" | "and" | "or")
}

fn is_connector(word: &str) -> bool {
    let bare = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_ascii_lowercase();
    matches!(
        bare.as_str(),
        "ke" | "di"
            | "dari"
            | "yang"
            | "dan"
            | "atau"
            | "dengan"
            | "untuk"
            | "pada"
            | "tapi"
            | "karena"
            | "to"
            | "the"
            | "a"
            | "an"
            | "in"
            | "on"
            | "of"
            | "and"
            | "or"
            | "for"
    )
}

fn push_chunk(chunks: &mut Vec<CaptionChunk>, items: Vec<PreparedWord>) {
    if items.is_empty() {
        return;
    }

    let mut words: Vec<CaptionWord> = items.into_iter().map(|p| p.word).collect();

    // Apply CapCut-style heuristic emphasis if no explicit style was set:
    // prefer the last non-connector word in multi-word chunks.
    let has_explicit_emphasis = words.iter().any(|w| w.style == WordStyle::Emphasis);
    if !has_explicit_emphasis && words.len() >= 2 {
        let target_idx = words
            .iter()
            .rposition(|w| !is_connector(&w.text))
            .unwrap_or(words.len() - 1);
        words[target_idx].style = WordStyle::Emphasis;
    }

    let start_ms = words.first().map(|w| w.start_ms).unwrap_or(0);
    let end_ms = words
        .last()
        .map(|w| w.end_ms.max(w.start_ms))
        .unwrap_or(start_ms);

    let id = chunks.len() + 1;
    chunks.push(CaptionChunk {
        id,
        start_ms,
        end_ms,
        words,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, start_ms: u64, end_ms: u64) -> CaptionWord {
        CaptionWord {
            text: text.to_string(),
            start_ms,
            end_ms,
            style: WordStyle::Default,
        }
    }

    #[test]
    fn keeps_paired_conjunctions_and_carries_connectors() {
        let raw = vec![
            word("tapi", 3320, 3620),
            word("tidak", 3620, 4000),
            word("atas", 4000, 4300),
            word("dan", 4300, 4530),
            word("bawah.", 4530, 4940),
            word("belakang", 17310, 17810),
            word("yang", 17810, 18070),
            word("berbalik.", 18070, 18860),
        ];

        let doc = build_caption_document("id", raw, 3, 450);
        let texts: Vec<Vec<&str>> = doc
            .chunks
            .iter()
            .map(|c| c.words.iter().map(|w| w.text.as_str()).collect())
            .collect();

        assert_eq!(
            texts,
            vec![
                vec!["tapi", "tidak"],
                vec!["atas", "dan", "bawah"],
                vec!["belakang", "yang", "berbalik"],
            ]
        );
    }

    #[test]
    fn attaches_punctuation_and_avoids_dangling_connectors() {
        let raw = vec![
            word("Panah", 100, 300),
            word("merah", 300, 500),
            word("ke", 500, 600),
            word("kanan", 600, 800),
            word(",", 800, 820),
            word("hijau", 830, 1000),
            word("ke", 1000, 1100),
            word("atas", 1100, 1300),
            word(".", 1300, 1350),
        ];

        let doc = build_caption_document("id", raw, 3, 450);

        for chunk in &doc.chunks {
            for w in &chunk.words {
                assert!(!is_punctuation_only(&w.text), "orphaned punct: {}", w.text);
            }
        }

        assert_eq!(
            doc.chunks[0]
                .words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>(),
            vec!["Panah", "merah", "ke", "kanan"]
        );
        assert_eq!(
            doc.chunks[1]
                .words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>(),
            vec!["hijau", "ke", "atas"]
        );
    }

    #[test]
    fn groups_words_into_chunks_and_splits_on_pauses() {
        let raw = vec![
            word("are", 100, 300),
            word("not", 310, 500),
            word("free", 520, 800),
            word("ini", 1500, 1700),
            word("contoh", 1720, 2000),
        ];

        let doc = build_caption_document("id", raw, 3, 450);
        assert_eq!(doc.version, CAPTION_SCHEMA_VERSION);
        assert_eq!(doc.chunks.len(), 2);

        assert_eq!(doc.chunks[0].words.len(), 3);
        assert_eq!(doc.chunks[0].start_ms, 100);
        assert_eq!(doc.chunks[0].end_ms, 800);
        assert_eq!(doc.chunks[0].words[2].style, WordStyle::Emphasis);

        assert_eq!(doc.chunks[1].words.len(), 2);
        assert_eq!(doc.chunks[1].start_ms, 1500);
        assert_eq!(doc.chunks[1].end_ms, 2000);
    }

    #[test]
    fn captions_json_roundtrip() {
        let raw = vec![word("halo", 0, 200), word("dunia", 220, 500)];
        let doc = build_caption_document("id", raw, 3, 450);
        let json = serde_json::to_string_pretty(&doc).expect("serialize");
        let parsed: CaptionDocument = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(doc, parsed);
    }
}
