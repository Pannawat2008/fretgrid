use fretgrid_core::{AccentPreset, AppSettings, ThemeMode, UserProgress};
use web_sys::window;

const SETTINGS_KEY: &str = "fretgrid_settings_v1";
const PROGRESS_KEY: &str = "fretgrid_progress_v1";
const API_KEY_STORAGE: &str = "fretgrid_ai_api_key_v1";

fn local_storage() -> Option<web_sys::Storage> {
    window()?.local_storage().ok()?
}

fn session_storage() -> Option<web_sys::Storage> {
    window()?.session_storage().ok()?
}

pub fn load_settings() -> AppSettings {
    let Some(storage) = local_storage() else {
        return AppSettings::default();
    };
    let Ok(Some(raw)) = storage.get_item(SETTINGS_KEY) else {
        return AppSettings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_settings(settings: &AppSettings) {
    if let (Some(storage), Ok(json)) = (local_storage(), serde_json::to_string(settings)) {
        let _ = storage.set_item(SETTINGS_KEY, &json);
    }
    apply_theme(settings.theme, settings.accent);
}

pub fn apply_theme(theme: ThemeMode, accent: AccentPreset) {
    if let Some(doc) = window().and_then(|w| w.document()) {
        if let Some(root) = doc.document_element() {
            let _ = root.set_attribute("data-theme", theme.as_attr());
            let _ = root.set_attribute("data-accent", accent.as_attr());
        }
    }
}

pub fn load_progress() -> UserProgress {
    let Some(storage) = local_storage() else {
        return UserProgress::default();
    };
    let Ok(Some(raw)) = storage.get_item(PROGRESS_KEY) else {
        return UserProgress::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_progress(progress: &UserProgress) {
    if let (Some(storage), Ok(json)) = (local_storage(), serde_json::to_string(progress)) {
        let _ = storage.set_item(PROGRESS_KEY, &json);
    }
}

/// Loads API key from sessionStorage first, then localStorage if `persist_local` is true.
pub fn load_api_key(persist_local: bool) -> String {
    if let Some(ss) = session_storage() {
        if let Ok(Some(v)) = ss.get_item(API_KEY_STORAGE) {
            if !v.is_empty() {
                return v;
            }
        }
    }
    if persist_local {
        if let Some(ls) = local_storage() {
            if let Ok(Some(v)) = ls.get_item(API_KEY_STORAGE) {
                return v;
            }
        }
    }
    String::new()
}

/// Saves API key to sessionStorage (default) or localStorage (opt-in), clearing the other.
pub fn save_api_key(key: &str, persist_local: bool) {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        if let Some(ss) = session_storage() {
            let _ = ss.remove_item(API_KEY_STORAGE);
        }
        if let Some(ls) = local_storage() {
            let _ = ls.remove_item(API_KEY_STORAGE);
        }
        return;
    }
    if persist_local {
        if let Some(ls) = local_storage() {
            let _ = ls.set_item(API_KEY_STORAGE, trimmed);
        }
        if let Some(ss) = session_storage() {
            let _ = ss.remove_item(API_KEY_STORAGE);
        }
    } else {
        if let Some(ss) = session_storage() {
            let _ = ss.set_item(API_KEY_STORAGE, trimmed);
        }
        if let Some(ls) = local_storage() {
            let _ = ls.remove_item(API_KEY_STORAGE);
        }
    }
}
