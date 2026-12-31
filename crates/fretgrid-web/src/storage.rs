use fretgrid_core::{AccentPreset, AppSettings, ThemeMode, UserProgress};
use web_sys::window;

const SETTINGS_KEY: &str = "fretgrid_settings_v1";
const PROGRESS_KEY: &str = "fretgrid_progress_v1";

fn local_storage() -> Option<web_sys::Storage> {
    window()?.local_storage().ok()?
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
