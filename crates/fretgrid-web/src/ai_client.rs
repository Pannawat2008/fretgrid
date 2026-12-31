use fretgrid_core::ai_provider::{
    build_analysis_payload, extract_model_text, inference_endpoint, models_endpoint,
    parse_ai_chord_response, parse_models_list,
};
use fretgrid_core::{AiConfig, AuthHeaderKind, SongAnalysis, Tuning};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{window, Headers, Request, RequestInit, RequestMode, Response};

fn apply_auth_header(headers: &Headers, kind: AuthHeaderKind, api_key: &str) -> Result<(), String> {
    match kind {
        AuthHeaderKind::Bearer => headers
            .set("Authorization", &format!("Bearer {}", api_key))
            .map_err(|e| format!("Failed setting Authorization header: {:?}", e)),
        AuthHeaderKind::GoogApiKey => headers
            .set("x-goog-api-key", api_key)
            .map_err(|e| format!("Failed setting x-goog-api-key header: {:?}", e)),
    }
}

fn friendly_fetch_error(cfg: &AiConfig, raw: String) -> String {
    if cfg.cors_proxy_url.trim().is_empty() && cfg.provider.needs_cors_proxy_hint() {
        format!(
            "Network/CORS error calling {} ({}). CheaperInference POST endpoints do not currently send browser CORS headers from GitHub Pages. Add your CORS Proxy URL (see workers/cors-proxy.js below) or switch provider to OpenRouter / Google Gemini Direct.",
            cfg.provider.label(),
            raw
        )
    } else if cfg.cors_proxy_url.trim().is_empty() {
        format!(
            "Request failed ({}). Verify your API key, network connection, or configure a CORS Proxy URL if this provider blocks browser requests.",
            raw
        )
    } else {
        format!("Request via proxy failed: {}", raw)
    }
}

async fn send_request(
    method: &str,
    url: &str,
    auth: AuthHeaderKind,
    api_key: &str,
    body: Option<&str>,
    cfg: &AiConfig,
) -> Result<(u16, String), String> {
    let win = window().ok_or_else(|| "Browser window unavailable.".to_string())?;
    let opts = RequestInit::new();
    opts.set_method(method);
    opts.set_mode(RequestMode::Cors);

    let headers = Headers::new().map_err(|e| format!("Headers init failed: {:?}", e))?;
    apply_auth_header(&headers, auth, api_key)?;
    if body.is_some() {
        headers
            .set("Content-Type", "application/json")
            .map_err(|e| format!("Content-Type header error: {:?}", e))?;
    }
    opts.set_headers(&headers);

    if let Some(b) = body {
        opts.set_body(&wasm_bindgen::JsValue::from_str(b));
    }

    let request = Request::new_with_str_and_init(url, &opts)
        .map_err(|e| format!("Invalid URL/request ({}): {:?}", url, e))?;

    let resp_val = JsFuture::from(win.fetch_with_request(&request))
        .await
        .map_err(|e| friendly_fetch_error(cfg, format!("{:?}", e)))?;
    let resp: Response = resp_val
        .dyn_into()
        .map_err(|_| "Invalid fetch response object.".to_string())?;
    let status = resp.status();
    let text_promise = resp
        .text()
        .map_err(|e| format!("Failed reading response text: {:?}", e))?;
    let text = JsFuture::from(text_promise)
        .await
        .map_err(|e| format!("Failed decoding response body: {:?}", e))?
        .as_string()
        .unwrap_or_default();
    Ok((status, text))
}

pub async fn fetch_models(cfg: &AiConfig, api_key: &str) -> Result<Vec<String>, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("Enter your API key first before fetching models.".into());
    }
    let (url, auth) = models_endpoint(cfg);
    let (status, body) = send_request("GET", &url, auth, key, None, cfg).await?;
    if !(200..300).contains(&status) {
        let detail = extract_model_text(&body).err().unwrap_or_else(|| {
            body.chars().take(180).collect::<String>()
        });
        return Err(format!("HTTP {} from /models: {}", status, detail));
    }
    parse_models_list(&body)
}

pub async fn refine_song_with_ai(
    cfg: &AiConfig,
    api_key: &str,
    draft: &SongAnalysis,
    wav_b64: Option<&str>,
    tuning: &Tuning,
    capo: u8,
) -> Result<SongAnalysis, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err(
            "Enter an API key first (e.g. CheaperInference ci_live_..., OpenRouter, or Gemini key)."
                .into(),
        );
    }
    let (url, auth) = inference_endpoint(cfg);
    let payload = build_analysis_payload(cfg, draft, wav_b64);
    let (status, body) = send_request("POST", &url, auth, key, Some(&payload), cfg).await?;
    if !(200..300).contains(&status) {
        let detail = extract_model_text(&body).err().unwrap_or_else(|| {
            body.chars().take(240).collect::<String>()
        });
        return Err(format!("HTTP {} from provider: {}", status, detail));
    }
    let text = extract_model_text(&body)?;
    parse_ai_chord_response(&text, draft, tuning, capo)
}
