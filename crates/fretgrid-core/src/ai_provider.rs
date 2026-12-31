use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::chords::parse_chord_symbol;
use crate::song_ai::{choose_voice_led_voicing, estimate_key, suggest_capo, ChordSegment, SongAnalysis};
use crate::theory::Tuning;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AiProviderPreset {
    #[default]
    CheaperInferenceOpenAi,
    CheaperInferenceGemini,
    OpenRouter,
    GoogleGeminiDirect,
    OpenAi,
    CustomOpenAi,
}

impl AiProviderPreset {
    pub const ALL: [AiProviderPreset; 6] = [
        AiProviderPreset::CheaperInferenceOpenAi,
        AiProviderPreset::CheaperInferenceGemini,
        AiProviderPreset::OpenRouter,
        AiProviderPreset::GoogleGeminiDirect,
        AiProviderPreset::OpenAi,
        AiProviderPreset::CustomOpenAi,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AiProviderPreset::CheaperInferenceOpenAi => "CheaperInference (OpenAI API)",
            AiProviderPreset::CheaperInferenceGemini => "CheaperInference (Gemini Audio API)",
            AiProviderPreset::OpenRouter => "OpenRouter (Browser CORS OK)",
            AiProviderPreset::GoogleGeminiDirect => "Google Gemini Direct",
            AiProviderPreset::OpenAi => "OpenAI API",
            AiProviderPreset::CustomOpenAi => "Custom OpenAI-Compatible",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            AiProviderPreset::CheaperInferenceOpenAi => "https://api.cheaperinference.com/v1",
            AiProviderPreset::CheaperInferenceGemini => "https://api.cheaperinference.com/gemini/v1beta",
            AiProviderPreset::OpenRouter => "https://openrouter.ai/api/v1",
            AiProviderPreset::GoogleGeminiDirect => "https://generativelanguage.googleapis.com/v1beta",
            AiProviderPreset::OpenAi => "https://api.openai.com/v1",
            AiProviderPreset::CustomOpenAi => "http://localhost:11434/v1",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            AiProviderPreset::CheaperInferenceOpenAi => "gemini-2.5-flash",
            AiProviderPreset::CheaperInferenceGemini => "gemini-2.5-flash",
            AiProviderPreset::OpenRouter => "google/gemini-2.5-flash",
            AiProviderPreset::GoogleGeminiDirect => "gemini-2.5-flash",
            AiProviderPreset::OpenAi => "gpt-4o-mini",
            AiProviderPreset::CustomOpenAi => "llama3.2",
        }
    }

    pub fn is_gemini_protocol(self) -> bool {
        matches!(
            self,
            AiProviderPreset::CheaperInferenceGemini | AiProviderPreset::GoogleGeminiDirect
        )
    }

    pub fn needs_cors_proxy_hint(self) -> bool {
        matches!(
            self,
            AiProviderPreset::CheaperInferenceOpenAi | AiProviderPreset::CheaperInferenceGemini
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AiAnalysisMode {
    #[default]
    ChromaTextRefine,
    AudioPlusChroma,
}

impl AiAnalysisMode {
    pub fn label(self) -> &'static str {
        match self {
            AiAnalysisMode::ChromaTextRefine => "CHROMA → TEXT AI",
            AiAnalysisMode::AudioPlusChroma => "AUDIO + CHROMA",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthHeaderKind {
    Bearer,
    GoogApiKey,
}

/// Persisted AI configuration — API keys are intentionally NOT stored in `AiConfig` / `AppSettings`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiConfig {
    pub provider: AiProviderPreset,
    pub base_url_override: String,
    pub cors_proxy_url: String,
    pub model: String,
    pub analysis_mode: AiAnalysisMode,
    pub live_assist_enabled: bool,
    pub live_interval_sec: u16,
    pub persist_key_local: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: AiProviderPreset::CheaperInferenceOpenAi,
            base_url_override: String::new(),
            cors_proxy_url: String::new(),
            model: AiProviderPreset::CheaperInferenceOpenAi.default_model().into(),
            analysis_mode: AiAnalysisMode::ChromaTextRefine,
            live_assist_enabled: false,
            live_interval_sec: 12,
            persist_key_local: false,
        }
    }
}

impl AiConfig {
    pub fn effective_base_url(&self) -> String {
        let raw = if self.base_url_override.trim().is_empty() {
            self.provider.default_base_url()
        } else {
            self.base_url_override.trim()
        };
        raw.trim_end_matches('/').to_string()
    }

    pub fn effective_model(&self) -> String {
        if self.model.trim().is_empty() {
            self.provider.default_model().to_string()
        } else {
            self.model.trim().to_string()
        }
    }
}

/// Wraps a target API URL with an optional CORS proxy URL (supports `?url=` query mode or prefix path mode).
pub fn apply_proxy(proxy_url: &str, target_url: &str) -> String {
    let p = proxy_url.trim();
    if p.is_empty() {
        return target_url.to_string();
    }
    if p.ends_with("url=") || p.contains("?url=") {
        format!("{}{}", p, percent_encode_query(target_url))
    } else if p.ends_with('/') {
        format!("{}{}", p, target_url)
    } else {
        format!("{}/{}", p, target_url)
    }
}

fn percent_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push_str(&format!("{:02X}", b));
        }
    }
    out
}

pub fn models_endpoint(cfg: &AiConfig) -> (String, AuthHeaderKind) {
    let base = cfg.effective_base_url();
    let (target, auth) = if cfg.provider.is_gemini_protocol() {
        (format!("{}/models", base), AuthHeaderKind::GoogApiKey)
    } else {
        (format!("{}/models", base), AuthHeaderKind::Bearer)
    };
    (apply_proxy(&cfg.cors_proxy_url, &target), auth)
}

pub fn inference_endpoint(cfg: &AiConfig) -> (String, AuthHeaderKind) {
    let base = cfg.effective_base_url();
    let model = cfg.effective_model();
    let (target, auth) = if cfg.provider.is_gemini_protocol() {
        (
            format!("{}/models/{}:generateContent", base, model),
            AuthHeaderKind::GoogApiKey,
        )
    } else {
        (format!("{}/chat/completions", base), AuthHeaderKind::Bearer)
    };
    (apply_proxy(&cfg.cors_proxy_url, &target), auth)
}

fn build_prompt(draft: &SongAnalysis, has_audio: bool) -> String {
    let draft_segs: Vec<Value> = draft
        .segments
        .iter()
        .take(64)
        .map(|s| {
            json!({
                "start_sec": (s.start_sec * 100.0).round() / 100.0,
                "end_sec": (s.end_sec * 100.0).round() / 100.0,
                "chord": s.label,
                "confidence": (s.confidence * 100.0).round() / 100.0,
            })
        })
        .collect();

    let is_guitar_stem = draft.source_tag.contains("STEM");
    let mode_note = match (has_audio, is_guitar_stem) {
        (true, true) => {
            "Analyze the attached 16kHz isolated guitar-stem WAV clip (vocals, bass, and drums separated out) together with this Rust DSP guitar-stem chord draft. Focus on guitar harmony, ignore any residual vocal bleed, and correct any wrong chords, extensions (7, maj7, m7, sus2, sus4, dim, aug, 5), key, or BPM."
        }
        (true, false) => {
            "Analyze the attached 16kHz audio WAV clip together with this Rust DSP draft chord timeline. Focus on guitar harmony rather than vocal melody, and correct any wrong chords, extensions (7, maj7, m7, sus2, sus4, dim, aug, 5), key, or BPM."
        }
        (false, true) => {
            "Refine this Rust DSP isolated guitar-stem chord draft. Smooth impossible passing blips, infer likely harmonic key/progression extensions (7, m7, maj7, sus4) only where musically strong, add song sections, and suggest strumming/capo tips."
        }
        (false, false) => {
            "Refine this Rust DSP full-mix chord draft. Smooth impossible passing blips, infer likely harmonic key/progression extensions (7, m7, maj7, sus4) only where musically strong, add song sections, and suggest strumming/capo tips."
        }
    };

    format!(
        "{}\n\nRespond ONLY with valid JSON (no prose) matching this exact schema:\n\
{{\"key\":\"E Minor\",\"bpm\":120,\"capo\":0,\"strumming_pattern\":\"D D U U D U\",\"guitar_tips\":\"short tip\",\"segments\":[{{\"start_sec\":0.0,\"end_sec\":3.2,\"chord\":\"Em\",\"section\":\"Intro\"}}]}}\n\n\
Draft metadata: title={:?}, duration_sec={:.2}, bpm={}, key={}\nDraft segments: {}",
        mode_note,
        draft.title,
        draft.duration_sec,
        draft.bpm,
        draft.key_label,
        serde_json::to_string(&draft_segs).unwrap_or_else(|_| "[]".into())
    )
}

pub fn build_analysis_payload(
    cfg: &AiConfig,
    draft: &SongAnalysis,
    wav_b64: Option<&str>,
) -> String {
    let use_audio = cfg.analysis_mode == AiAnalysisMode::AudioPlusChroma && wav_b64.is_some();
    let prompt = build_prompt(draft, use_audio);

    if cfg.provider.is_gemini_protocol() {
        let mut parts = vec![json!({ "text": prompt })];
        if let (true, Some(b64)) = (use_audio, wav_b64) {
            parts.push(json!({
                "inlineData": {
                    "mimeType": "audio/wav",
                    "data": b64
                }
            }));
        }
        serde_json::to_string(&json!({
            "contents": [{ "role": "user", "parts": parts }],
            "generationConfig": {
                "temperature": 0.1,
                "responseMimeType": "application/json"
            }
        }))
        .unwrap_or_default()
    } else {
        let user_content = if let (true, Some(b64)) = (use_audio, wav_b64) {
            json!([
                { "type": "text", "text": prompt },
                { "type": "input_audio", "input_audio": { "data": b64, "format": "wav" } }
            ])
        } else {
            json!(prompt)
        };
        serde_json::to_string(&json!({
            "model": cfg.effective_model(),
            "temperature": 0.1,
            "messages": [
                {
                    "role": "system",
                    "content": "You are an expert guitar chord transcription assistant. Reply with valid JSON only."
                },
                {
                    "role": "user",
                    "content": user_content
                }
            ]
        }))
        .unwrap_or_default()
    }
}

/// Parses model IDs from either OpenAI `{ data: [{ id }] }` or Gemini `{ models: [{ name }] }`.
pub fn parse_models_list(raw_json: &str) -> Result<Vec<String>, String> {
    let v: Value =
        serde_json::from_str(raw_json).map_err(|e| format!("Invalid JSON from /models: {}", e))?;
    if let Some(err_msg) = v
        .get("error")
        .and_then(|e| e.get("message"))
        .and_then(Value::as_str)
    {
        return Err(err_msg.to_string());
    }
    let mut ids = Vec::new();
    if let Some(arr) = v.get("data").and_then(Value::as_array) {
        for item in arr {
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                ids.push(id.to_string());
            }
        }
    } else if let Some(arr) = v.get("models").and_then(Value::as_array) {
        for item in arr {
            if let Some(name) = item.get("name").and_then(Value::as_str) {
                ids.push(name.trim_start_matches("models/").to_string());
            }
        }
    }
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Err("Provider returned no model IDs.".into());
    }
    Ok(ids)
}

/// Extracts model response text from OpenAI Chat Completions or Gemini `generateContent`.
pub fn extract_model_text(raw_json: &str) -> Result<String, String> {
    let v: Value =
        serde_json::from_str(raw_json).map_err(|e| format!("Invalid AI response JSON: {}", e))?;
    if let Some(err_msg) = v
        .get("error")
        .and_then(|e| e.get("message"))
        .and_then(Value::as_str)
    {
        return Err(err_msg.to_string());
    }
    if let Some(text) = v
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
    {
        return Ok(text.to_string());
    }
    if let Some(text) = v
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(Value::as_array)
        .and_then(|p| p.first())
        .and_then(|p| p.get("text"))
        .and_then(Value::as_str)
    {
        return Ok(text.to_string());
    }
    Err("Could not locate text output in provider response.".into())
}

fn strip_code_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    let without_open = if let Some(rest) = trimmed.strip_prefix("```json") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("```") {
        rest
    } else {
        trimmed
    };
    without_open
        .trim()
        .strip_suffix("```")
        .unwrap_or(without_open)
        .trim()
}

pub fn parse_ai_chord_response(
    raw_text: &str,
    base: &SongAnalysis,
    tuning: &Tuning,
    capo: u8,
) -> Result<SongAnalysis, String> {
    let cleaned = strip_code_fences(raw_text);
    let json_slice = match (cleaned.find('{'), cleaned.rfind('}')) {
        (Some(start), Some(end)) if end >= start => &cleaned[start..=end],
        _ => cleaned,
    };
    let v: Value = serde_json::from_str(json_slice)
        .map_err(|e| format!("AI did not return valid JSON chord sheet: {}", e))?;

    let mut segments = Vec::new();
    let mut prev_frets = None;
    let mut chroma_sum = [0.0_f32; 12];

    if let Some(arr) = v.get("segments").and_then(Value::as_array) {
        for item in arr {
            let Some(chord_str) = item.get("chord").and_then(Value::as_str) else {
                continue;
            };
            let Some((root, quality)) = parse_chord_symbol(chord_str) else {
                continue;
            };
            let start_sec = item
                .get("start_sec")
                .and_then(Value::as_f64)
                .unwrap_or(0.0) as f32;
            let end_sec = item
                .get("end_sec")
                .and_then(Value::as_f64)
                .unwrap_or((start_sec + 2.0) as f64) as f32;
            let section = item
                .get("section")
                .and_then(Value::as_str)
                .map(str::to_string);
            let dur = (end_sec - start_sec).max(0.25);
            for &iv in quality.intervals() {
                chroma_sum[root.transpose(iv as i32).index()] += dur;
            }
            let (voicing_frets, capo_shape_label) =
                choose_voice_led_voicing(root, quality, tuning, capo, prev_frets);
            prev_frets = Some(voicing_frets);
            segments.push(ChordSegment {
                start_sec: start_sec.max(0.0),
                end_sec: end_sec.max(start_sec + 0.25),
                root,
                quality,
                label: quality.format_chord(root),
                confidence: 0.95,
                section,
                capo_shape_label: Some(capo_shape_label),
                voicing_frets,
            });
        }
    }

    if segments.is_empty() {
        return Err("AI JSON contained no recognizable guitar chords.".into());
    }

    let (est_root, est_minor, est_key_label) = estimate_key(&chroma_sum);
    let key_label = v
        .get("key")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .unwrap_or(est_key_label);
    let bpm = v
        .get("bpm")
        .and_then(Value::as_u64)
        .map(|n| n.clamp(40, 220) as u16)
        .unwrap_or(base.bpm);
    let suggested_capo = suggest_capo(&segments);
    let strumming_pattern = v
        .get("strumming_pattern")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| base.strumming_pattern.clone());
    let guitar_tips = v
        .get("guitar_tips")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| base.guitar_tips.clone());

    Ok(SongAnalysis {
        title: base.title.clone(),
        duration_sec: base.duration_sec,
        bpm,
        key_root: est_root,
        key_is_minor: est_minor,
        key_label,
        suggested_capo,
        segments,
        strumming_pattern,
        guitar_tips,
        source_tag: if base.source_tag.contains("STEM") {
            "AI REFINED (GUITAR STEM)".into()
        } else {
            "AI REFINED".into()
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_ai::CapoSuggestion;
    use crate::theory::{PitchClass, TuningId};

    fn sample_draft() -> SongAnalysis {
        SongAnalysis {
            title: "Test".into(),
            duration_sec: 8.0,
            bpm: 120,
            key_root: PitchClass::E,
            key_is_minor: true,
            key_label: "E Minor".into(),
            suggested_capo: CapoSuggestion {
                capo_fret: 0,
                easy_score: 1.0,
                sample_shapes: vec!["Em".into()],
            },
            segments: Vec::new(),
            strumming_pattern: None,
            guitar_tips: None,
            source_tag: "LOCAL".into(),
        }
    }

    #[test]
    fn builds_openai_and_gemini_payloads_and_proxy_urls() {
        let mut cfg = AiConfig {
            provider: AiProviderPreset::CheaperInferenceOpenAi,
            cors_proxy_url: "https://proxy.example.workers.dev/?url=".into(),
            analysis_mode: AiAnalysisMode::AudioPlusChroma,
            ..Default::default()
        };
        let (url, auth) = inference_endpoint(&cfg);
        assert!(url.starts_with("https://proxy.example.workers.dev/?url=https%3A%2F%2Fapi.cheaperinference.com%2Fv1%2Fchat%2Fcompletions"));
        assert_eq!(auth, AuthHeaderKind::Bearer);

        let draft = sample_draft();
        let oa_body = build_analysis_payload(&cfg, &draft, Some("UklGRg=="));
        assert!(oa_body.contains("input_audio"));

        cfg.provider = AiProviderPreset::CheaperInferenceGemini;
        cfg.cors_proxy_url.clear();
        let (g_url, g_auth) = inference_endpoint(&cfg);
        assert_eq!(
            g_url,
            "https://api.cheaperinference.com/gemini/v1beta/models/gemini-2.5-flash:generateContent"
        );
        assert_eq!(g_auth, AuthHeaderKind::GoogApiKey);
        let gm_body = build_analysis_payload(&cfg, &draft, Some("UklGRg=="));
        assert!(gm_body.contains("inlineData"));
    }

    #[test]
    fn parses_models_and_fenced_ai_chord_json() {
        let oa_models = r#"{"data":[{"id":"gemini-2.5-flash"},{"id":"gpt-4o-mini"}]}"#;
        assert_eq!(
            parse_models_list(oa_models).unwrap(),
            vec!["gemini-2.5-flash", "gpt-4o-mini"]
        );
        let gm_models = r#"{"models":[{"name":"models/gemini-2.5-flash"}]}"#;
        assert_eq!(
            parse_models_list(gm_models).unwrap(),
            vec!["gemini-2.5-flash"]
        );

        let resp = r#"{"choices":[{"message":{"content":"```json\n{\"key\":\"E Minor\",\"bpm\":118,\"strumming_pattern\":\"D DU UDU\",\"guitar_tips\":\"Accent beat 2\",\"segments\":[{\"start_sec\":0.0,\"end_sec\":4.0,\"chord\":\"Em7\",\"section\":\"Intro\"},{\"start_sec\":4.0,\"end_sec\":8.0,\"chord\":\"G\",\"section\":\"Verse\"}]}\n```"}}]}"#;
        let text = extract_model_text(resp).unwrap();
        let refined = parse_ai_chord_response(
            &text,
            &sample_draft(),
            &TuningId::StandardE.tuning(),
            0,
        )
        .unwrap();
        assert_eq!(refined.bpm, 118);
        assert_eq!(refined.segments.len(), 2);
        assert_eq!(refined.segments[0].label, "Em7");
        assert_eq!(refined.strumming_pattern.as_deref(), Some("D DU UDU"));
        assert_eq!(refined.source_tag, "AI REFINED");
    }

    #[test]
    fn guitar_stem_draft_updates_ai_prompt_and_source_tag() {
        let mut draft = sample_draft();
        draft.source_tag = "GUITAR STEM + VITERBI".into();
        let cfg = AiConfig {
            provider: AiProviderPreset::CheaperInferenceOpenAi,
            analysis_mode: AiAnalysisMode::AudioPlusChroma,
            ..Default::default()
        };
        let body = build_analysis_payload(&cfg, &draft, Some("UklGRg=="));
        assert!(body.contains("isolated guitar-stem WAV clip"));

        let resp = r#"{"choices":[{"message":{"content":"{\"key\":\"E Minor\",\"bpm\":120,\"segments\":[{\"start_sec\":0.0,\"end_sec\":4.0,\"chord\":\"Em\"}]}"}}]}"#;
        let text = extract_model_text(resp).unwrap();
        let refined =
            parse_ai_chord_response(&text, &draft, &TuningId::StandardE.tuning(), 0).unwrap();
        assert_eq!(refined.source_tag, "AI REFINED (GUITAR STEM)");
    }
}
