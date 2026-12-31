use fretgrid_core::ai_provider::apply_proxy;
use fretgrid_core::song_ai::base64_encode;
use fretgrid_core::stems::{
    build_replicate_demucs_payload, parse_custom_demucs_response, parse_replicate_prediction,
    replicate_files_url, replicate_predictions_url, NeuralStemUrls,
};
use fretgrid_core::{StemBackendPreset, StemBuffers, StemConfig, STEM_SAMPLE_RATE};
use js_sys::{Array, Function, Promise, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    window, Blob, BlobPropertyBag, FormData, Headers, Request, RequestInit, RequestMode, Response,
};

use crate::audio::decode_audio_bytes_mono;

struct FetchOpts<'a> {
    method: &'a str,
    url: &'a str,
    api_key: &'a str,
    content_type: Option<&'a str>,
    prefer_wait: bool,
    body_str: Option<&'a str>,
    body_form: Option<&'a FormData>,
    proxy_hint: &'a str,
}

async fn sleep_ms(ms: i32) {
    let promise = Promise::new(&mut |resolve, _reject| {
        if let Some(win) = window() {
            let cb = resolve.clone();
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.unchecked_ref::<Function>(),
                ms,
            );
        } else {
            let _ = resolve.call0(&wasm_bindgen::JsValue::UNDEFINED);
        }
    });
    let _ = JsFuture::from(promise).await;
}

fn wav_blob(wav_bytes: &[u8]) -> Result<Blob, String> {
    let arr = Uint8Array::from(wav_bytes);
    let parts = Array::new();
    parts.push(&arr.buffer());
    let bag = BlobPropertyBag::new();
    bag.set_type("audio/wav");
    Blob::new_with_buffer_source_sequence_and_options(&parts, &bag)
        .map_err(|e| format!("WAV Blob failed: {:?}", e))
}

fn friendly_stem_error(shared_proxy: &str, raw: String) -> String {
    if shared_proxy.trim().is_empty() {
        format!(
            "Stem API network/CORS error ({}). Replicate API requests from GitHub Pages typically require your CORS Proxy URL (workers/cors-proxy.js with api.replicate.com allowlisted).",
            raw
        )
    } else {
        format!("Stem API request via proxy failed: {}", raw)
    }
}

async fn fetch_text(req_opts: FetchOpts<'_>) -> Result<(u16, String), String> {
    let win = window().ok_or_else(|| "Browser window unavailable.".to_string())?;
    let opts = RequestInit::new();
    opts.set_method(req_opts.method);
    opts.set_mode(RequestMode::Cors);

    let headers = Headers::new().map_err(|e| format!("Headers init failed: {:?}", e))?;
    if !req_opts.api_key.trim().is_empty() {
        let _ = headers.set("Authorization", &format!("Bearer {}", req_opts.api_key.trim()));
    }
    if let Some(ct) = req_opts.content_type {
        let _ = headers.set("Content-Type", ct);
    }
    if req_opts.prefer_wait {
        let _ = headers.set("Prefer", "wait=60");
    }
    opts.set_headers(&headers);

    if let Some(b) = req_opts.body_str {
        opts.set_body(&wasm_bindgen::JsValue::from_str(b));
    } else if let Some(fd) = req_opts.body_form {
        opts.set_body(fd);
    }

    let req = Request::new_with_str_and_init(req_opts.url, &opts)
        .map_err(|e| format!("Invalid stem request URL ({}): {:?}", req_opts.url, e))?;
    let resp_val = JsFuture::from(win.fetch_with_request(&req))
        .await
        .map_err(|e| friendly_stem_error(req_opts.proxy_hint, format!("{:?}", e)))?;
    let resp: Response = resp_val
        .dyn_into()
        .map_err(|_| "Invalid fetch response object.".to_string())?;
    let status = resp.status();
    let txt_p = resp
        .text()
        .map_err(|e| format!("Reading response text failed: {:?}", e))?;
    let text = JsFuture::from(txt_p)
        .await
        .map_err(|e| format!("Decoding response body failed: {:?}", e))?
        .as_string()
        .unwrap_or_default();
    Ok((status, text))
}

async fn fetch_and_decode_stem(
    url_or_data: &str,
    cors_proxy: &str,
) -> Result<(Vec<f32>, f32), String> {
    let win = window().ok_or_else(|| "Browser window unavailable.".to_string())?;
    let target = if url_or_data.starts_with("data:") {
        url_or_data.to_string()
    } else {
        apply_proxy(cors_proxy, url_or_data)
    };
    let opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);
    let req = Request::new_with_str_and_init(&target, &opts)
        .map_err(|e| format!("Invalid stem download URL: {:?}", e))?;
    let resp_val = JsFuture::from(win.fetch_with_request(&req))
        .await
        .map_err(|e| friendly_stem_error(cors_proxy, format!("{:?}", e)))?;
    let resp: Response = resp_val
        .dyn_into()
        .map_err(|_| "Invalid stem download response.".to_string())?;
    if !resp.ok() {
        return Err(format!("HTTP {} downloading stem {}", resp.status(), url_or_data));
    }
    let ab_p = resp
        .array_buffer()
        .map_err(|e| format!("Stem arrayBuffer failed: {:?}", e))?;
    let ab_val = JsFuture::from(ab_p)
        .await
        .map_err(|e| format!("Stem bytes read failed: {:?}", e))?;
    let arr = Uint8Array::new(&ab_val);
    let bytes = arr.to_vec();
    decode_audio_bytes_mono(&bytes).await
}

fn resample_to(input: &[f32], src_sr: f32, dst_sr: f32, target_len: usize) -> Vec<f32> {
    if input.is_empty() || target_len == 0 {
        return vec![0.0; target_len];
    }
    let ratio = src_sr.max(8_000.0) as f64 / dst_sr.max(8_000.0) as f64;
    let mut out = Vec::with_capacity(target_len);
    for i in 0..target_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        if idx >= input.len() {
            out.push(0.0);
        } else {
            let frac = (pos - idx as f64) as f32;
            let s0 = input[idx];
            let s1 = input.get(idx + 1).copied().unwrap_or(s0);
            out.push(s0 * (1.0 - frac) + s1 * frac);
        }
    }
    out
}

async fn download_neural_stems(
    urls: NeuralStemUrls,
    cors_proxy: &str,
    source_tag: &str,
) -> Result<StemBuffers, String> {
    let g_url = urls
        .guitar
        .ok_or_else(|| "Neural model response did not include a 'guitar' stem URL.".to_string())?;
    let (g_raw, g_sr) = fetch_and_decode_stem(&g_url, cors_proxy).await?;
    let target_sr = STEM_SAMPLE_RATE;
    let target_len =
        ((g_raw.len() as f64) * (target_sr as f64 / g_sr.max(8_000.0) as f64)).round() as usize;
    let guitar = resample_to(&g_raw, g_sr, target_sr, target_len);

    let bass = if let Some(u) = urls.bass {
        let (b, sr) = fetch_and_decode_stem(&u, cors_proxy).await?;
        resample_to(&b, sr, target_sr, target_len)
    } else {
        vec![0.0; target_len]
    };

    let drums = if let Some(u) = urls.drums {
        let (d, sr) = fetch_and_decode_stem(&u, cors_proxy).await?;
        resample_to(&d, sr, target_sr, target_len)
    } else {
        vec![0.0; target_len]
    };

    let mut vocals_other = vec![0.0_f32; target_len];
    for u in [urls.vocals, urls.piano, urls.other].into_iter().flatten() {
        if let Ok((pcm, sr)) = fetch_and_decode_stem(&u, cors_proxy).await {
            let rs = resample_to(&pcm, sr, target_sr, target_len);
            for (dst, &s) in vocals_other.iter_mut().zip(rs.iter()) {
                *dst = (*dst + s).clamp(-1.0, 1.0);
            }
        }
    }

    Ok(StemBuffers {
        sample_rate: target_sr,
        guitar,
        bass,
        drums,
        vocals_other,
        source_tag: source_tag.to_string(),
        duration_sec: target_len as f32 / target_sr,
    })
}

pub async fn separate_stems_cloud(
    cfg: &StemConfig,
    shared_cors_proxy: &str,
    api_key: &str,
    wav_bytes: &[u8],
) -> Result<StemBuffers, String> {
    if wav_bytes.is_empty() {
        return Err("Load an audio file or Demo Backing Track first.".into());
    }
    match cfg.backend {
        StemBackendPreset::LocalDsp => {
            Err("Local DSP runs directly in browser Rust/WASM — no API call needed.".into())
        }
        StemBackendPreset::ReplicateHtdemucs6s => {
            let key = api_key.trim();
            if key.is_empty() {
                return Err(
                    "Enter your Replicate API token (r8_...) first in the Cloud Neural 6-Stem drawer."
                        .into(),
                );
            }
            let audio_uri = if wav_bytes.len() <= 850_000 {
                format!("data:audio/wav;base64,{}", base64_encode(wav_bytes))
            } else {
                let blob = wav_blob(wav_bytes)?;
                let fd = FormData::new().map_err(|e| format!("FormData failed: {:?}", e))?;
                fd.append_with_blob_and_filename("content", &blob, "song.wav")
                    .map_err(|e| format!("FormData append failed: {:?}", e))?;
                let upload_url = replicate_files_url(shared_cors_proxy);
                let (st, body) = fetch_text(FetchOpts {
                    method: "POST",
                    url: &upload_url,
                    api_key: key,
                    content_type: None,
                    prefer_wait: false,
                    body_str: None,
                    body_form: Some(&fd),
                    proxy_hint: shared_cors_proxy,
                })
                .await?;
                if !(200..300).contains(&st) {
                    return Err(format!(
                        "HTTP {} uploading audio to Replicate /v1/files: {}",
                        st,
                        body.chars().take(200).collect::<String>()
                    ));
                }
                let v: serde_json::Value = serde_json::from_str(&body)
                    .map_err(|e| format!("Invalid Replicate /v1/files JSON: {}", e))?;
                v.get("urls")
                    .and_then(|u| u.get("get"))
                    .and_then(|s| s.as_str())
                    .ok_or_else(|| "Replicate file upload response missing urls.get".to_string())?
                    .to_string()
            };

            let pred_url = replicate_predictions_url(shared_cors_proxy);
            let payload = build_replicate_demucs_payload(&cfg.replicate_version, &audio_uri);
            let (status, body) = fetch_text(FetchOpts {
                method: "POST",
                url: &pred_url,
                api_key: key,
                content_type: Some("application/json"),
                prefer_wait: true,
                body_str: Some(&payload),
                body_form: None,
                proxy_hint: shared_cors_proxy,
            })
            .await?;
            if !(200..300).contains(&status) {
                return Err(format!(
                    "HTTP {} from Replicate predictions: {}",
                    status,
                    body.chars().take(240).collect::<String>()
                ));
            }
            let mut pred = parse_replicate_prediction(&body)?;
            let mut polls = 0u32;
            while matches!(pred.status.as_str(), "starting" | "processing") && polls < 90 {
                let Some(ref get_url) = pred.poll_url else {
                    break;
                };
                sleep_ms(2000).await;
                let proxied = apply_proxy(shared_cors_proxy, get_url);
                let (ps, pbody) = fetch_text(FetchOpts {
                    method: "GET",
                    url: &proxied,
                    api_key: key,
                    content_type: None,
                    prefer_wait: false,
                    body_str: None,
                    body_form: None,
                    proxy_hint: shared_cors_proxy,
                })
                .await?;
                if !(200..300).contains(&ps) {
                    return Err(format!(
                        "HTTP {} polling Replicate prediction: {}",
                        ps,
                        pbody.chars().take(180).collect::<String>()
                    ));
                }
                pred = parse_replicate_prediction(&pbody)?;
                polls += 1;
            }
            if pred.status != "succeeded" {
                return Err(format!(
                    "Replicate separation ended with status '{}': {}",
                    pred.status,
                    pred.error.unwrap_or_else(|| "no details".into())
                ));
            }
            let urls = pred
                .stem_urls
                .ok_or_else(|| "Replicate succeeded but returned no stem URLs.".to_string())?;
            download_neural_stems(urls, shared_cors_proxy, "NEURAL HTDEMUCS_6S").await
        }
        StemBackendPreset::CustomDemucsHttp => {
            let endpoint = cfg.custom_endpoint_url.trim();
            if endpoint.is_empty() {
                return Err("Enter your Custom Demucs HTTP endpoint URL first.".into());
            }
            let blob = wav_blob(wav_bytes)?;
            let fd = FormData::new().map_err(|e| format!("FormData failed: {:?}", e))?;
            fd.append_with_blob_and_filename("file", &blob, "song.wav")
                .map_err(|e| format!("FormData append failed: {:?}", e))?;
            let _ = fd.append_with_str("model", "htdemucs_6s");
            let url = apply_proxy(shared_cors_proxy, endpoint);
            let (st, body) = fetch_text(FetchOpts {
                method: "POST",
                url: &url,
                api_key,
                content_type: None,
                prefer_wait: false,
                body_str: None,
                body_form: Some(&fd),
                proxy_hint: shared_cors_proxy,
            })
            .await?;
            if !(200..300).contains(&st) {
                return Err(format!(
                    "HTTP {} from Custom Demucs endpoint: {}",
                    st,
                    body.chars().take(240).collect::<String>()
                ));
            }
            let urls = parse_custom_demucs_response(&body)?;
            download_neural_stems(urls, shared_cors_proxy, "CUSTOM DEMUCS API").await
        }
    }
}
