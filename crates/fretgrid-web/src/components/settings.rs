use fretgrid_core::{
    AccentPreset, AudioChannelMode, DemoPattern, ThemeMode, TuningId, UserProgress,
};
use leptos::prelude::*;

use crate::state::AppState;

#[component]
pub fn SettingsPanel() -> impl IntoView {
    let state = expect_context::<AppState>();

    view! {
        <div class="settings-grid">
            // Column 1: Electric Guitar Audio Input & Calibration
            <div class="panel-box">
                <div class="panel-box-title">
                    <span>"AUDIO INPUT & CALIBRATION"</span>
                    <button class="btn btn-sm" on:click=move |_| state.refresh_devices()>"↻ REFRESH"</button>
                </div>

                <div>
                    <label class="field-label" for="cfg-device">"USB Audio Interface / Microphone"</label>
                    <select
                        id="cfg-device"
                        class="select"
                        prop:value=move || state.settings.get().device_id.unwrap_or_default()
                        on:change=move |ev| {
                            let v = event_target_value(&ev);
                            state.update_settings(|s| s.device_id = if v.is_empty() { None } else { Some(v) });
                        }
                    >
                        <option value="">"System Default Input"</option>
                        {move || state.devices.get().into_iter().map(|d| view! {
                            <option value=d.device_id>{d.label}</option>
                        }).collect_view()}
                    </select>
                </div>

                <div>
                    <span class="field-label">"USB Mono Channel Routing (echo/noise/AGC OFF)"</span>
                    <div class="chip-row">
                        {AudioChannelMode::ALL.into_iter().map(|ch| view! {
                            <button
                                class=move || if state.settings.get().channel_mode == ch { "btn btn-sm active" } else { "btn btn-sm" }
                                on:click=move |_| state.update_settings(|s| s.channel_mode = ch)
                            >
                                {ch.label()}
                            </button>
                        }).collect_view()}
                    </div>
                </div>

                <div>
                    <label class="field-label" for="cfg-gain">
                        {move || format!("Input Gain: {:+.1} dB", state.settings.get().input_gain_db)}
                    </label>
                    <input id="cfg-gain" type="range" min="-12" max="24" step="0.5"
                        prop:value=move || format!("{}", state.settings.get().input_gain_db)
                        on:input=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                state.update_settings(|s| s.input_gain_db = v);
                            }
                        }
                    />
                </div>

                <div>
                    <label class="field-label" for="cfg-gate">
                        {move || format!("Noise Gate Threshold: {:.0} dBFS", state.settings.get().noise_gate_db)}
                    </label>
                    <input id="cfg-gate" type="range" min="-70" max="-20" step="1"
                        prop:value=move || format!("{}", state.settings.get().noise_gate_db)
                        on:input=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                state.update_settings(|s| s.noise_gate_db = v);
                            }
                        }
                    />
                </div>

                <div>
                    <label class="field-label" for="cfg-a4">
                        {move || format!("Reference Pitch A4: {:.1} Hz", state.settings.get().a4_hz)}
                    </label>
                    <input id="cfg-a4" type="range" min="430" max="450" step="0.5"
                        prop:value=move || format!("{}", state.settings.get().a4_hz)
                        on:input=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                state.update_settings(|s| s.a4_hz = v);
                            }
                        }
                    />
                </div>

                <div style="display:flex; align-items:center; justify-content:space-between; gap:8px; padding-top:4px; border-top:1px solid var(--border-subtle);">
                    <div>
                        <div style="font-size:11px; font-weight:700;">"DI Clean Monitor (OFF Default)"</div>
                        <div class="muted-note">"Use headphones only — mic speakers will feed back."</div>
                    </div>
                    <button
                        class=move || if state.settings.get().di_monitor { "btn btn-sm btn-danger" } else { "btn btn-sm" }
                        on:click=move |_| state.update_settings(|s| s.di_monitor = !s.di_monitor)
                    >
                        {move || if state.settings.get().di_monitor { "MON: ON" } else { "MON: OFF" }}
                    </button>
                </div>
            </div>

            // Column 2: Visual Theme, Accent Presets & Demo Pattern
            <div class="panel-box">
                <div class="panel-box-title"><span>"VISUAL THEME & DEMO SIGNAL"</span></div>

                <div>
                    <span class="field-label">"Day / Night Mode (Shortcut: T)"</span>
                    <div class="chip-row">
                        <button
                            class=move || if state.settings.get().theme == ThemeMode::Night { "btn btn-sm active" } else { "btn btn-sm" }
                            on:click=move |_| state.update_settings(|s| s.theme = ThemeMode::Night)
                        >"NIGHT (OBSIDIAN)"</button>
                        <button
                            class=move || if state.settings.get().theme == ThemeMode::Day { "btn btn-sm active" } else { "btn btn-sm" }
                            on:click=move |_| state.update_settings(|s| s.theme = ThemeMode::Day)
                        >"DAY (HIGH-VIS WHITE)"</button>
                    </div>
                </div>

                <div style="display:flex; flex-direction:column; gap:6px;">
                    <span class="field-label">"Quadrilateral Accent Preset"</span>
                    {AccentPreset::ALL.into_iter().map(|preset| view! {
                        <button
                            id=format!("accent-{:?}", preset).to_lowercase()
                            class=move || if state.settings.get().accent == preset { "exercise-item active" } else { "exercise-item" }
                            on:click=move |_| state.update_settings(|s| s.accent = preset)
                        >
                            <span style="font-size:12px; font-weight:700;">{preset.label()}</span>
                            <span class="muted-note">{preset.desc()}</span>
                        </button>
                    }).collect_view()}
                </div>

                <div>
                    <span class="field-label">"Virtual Guitar Demo Pattern"</span>
                    <div class="chip-row">
                        {DemoPattern::ALL.into_iter().map(|pat| view! {
                            <button
                                class=move || if state.settings.get().demo_pattern == pat { "btn btn-sm btn-secondary active" } else { "btn btn-sm" }
                                on:click=move |_| state.update_settings(|s| s.demo_pattern = pat)
                            >
                                {pat.label()}
                            </button>
                        }).collect_view()}
                    </div>
                </div>

                <div>
                    <span class="field-label">"Default Tuning"</span>
                    <div class="chip-row">
                        {TuningId::ALL.into_iter().map(|t| view! {
                            <button
                                class=move || if state.settings.get().tuning == t { "btn btn-sm active" } else { "btn btn-sm" }
                                on:click=move |_| state.update_settings(|s| s.tuning = t)
                            >
                                {t.tuning().short_name}
                            </button>
                        }).collect_view()}
                    </div>
                </div>
            </div>

            // Column 3: Progress Stats & Keyboard Shortcuts
            <div class="panel-box">
                <div class="panel-box-title">
                    <span>"SAVED PROGRESS & SHORTCUTS"</span>
                    <button class="btn btn-sm btn-danger" on:click=move |_| {
                        state.update_progress(|p| {
                            let saved_custom = p.custom_exercises.clone();
                            *p = UserProgress::default();
                            p.custom_exercises = saved_custom;
                        });
                    }>"RESET STATS"</button>
                </div>

                <div class="grid-2">
                    <div class="stat-card">
                        <span class="tel-label">"TOTAL HITS"</span>
                        <span class="tel-value accent1">{move || state.progress.get().total_hits.to_string()}</span>
                    </div>
                    <div class="stat-card">
                        <span class="tel-label">"BEST STREAK"</span>
                        <span class="tel-value accent2">{move || state.progress.get().best_streak.to_string()}</span>
                    </div>
                    <div class="stat-card">
                        <span class="tel-label">"OVERALL ACC"</span>
                        <span class="tel-value">{move || format!("{:.0}%", state.progress.get().overall_accuracy_pct())}</span>
                    </div>
                    <div class="stat-card">
                        <span class="tel-label">"COMPLETED TABS"</span>
                        <span class="tel-value">{move || state.progress.get().completed_exercises.len().to_string()}</span>
                    </div>
                </div>

                <div style="border-top:1px solid var(--border-subtle); padding-top:8px;">
                    <span class="field-label">"Keyboard Shortcuts"</span>
                    <div class="shortcut-grid">
                        <span class="muted-note"><span class="kbd">"SPACE"</span>" Play/Pause Tab"</span>
                        <span class="muted-note"><span class="kbd">"M"</span>" Metronome"</span>
                        <span class="muted-note"><span class="kbd">"L"</span>" Listen Toggle"</span>
                        <span class="muted-note"><span class="kbd">"T"</span>" Day/Night"</span>
                        <span class="muted-note"><span class="kbd">"F"</span>" Stage Fullscreen"</span>
                        <span class="muted-note"><span class="kbd">"ESC"</span>" Exit Fullscreen"</span>
                        <span class="muted-note"><span class="kbd">"G"</span>" Cycle Guitar Stem Mode (Song AI)"</span>
                        <span class="muted-note"><span class="kbd">"R"</span>" Toggle Chord Loop (Song AI)"</span>
                    </div>
                </div>

                <div class="muted-note" style="border-top:1px solid var(--border-subtle); padding-top:8px;">
                    "100% client-side Rust/WASM · Zero backend · All settings, stats, and custom tabs are stored privately in your browser localStorage."
                </div>
            </div>
        </div>
    }
}
