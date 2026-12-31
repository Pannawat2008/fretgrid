use fretgrid_core::{ThemeMode, TuningId};
use leptos::prelude::*;

use crate::state::{AppState, WorkspaceTab};

#[component]
pub fn Header() -> impl IntoView {
    let state = expect_context::<AppState>();

    view! {
        <header class="top-bar">
            <div class="brand-group">
                <div class="brand-mark">
                    <span class="brand-diamond" aria-hidden="true"></span>
                    <h1 class="brand-title">"FRETGRID"</h1>
                </div>
                <span class="brand-sub">"RUST/WASM GUITAR STUDIO"</span>
                {move || {
                    let listening = state.listening.get();
                    let demo = state.demo_active.get();
                    let (cls, txt) = if listening {
                        ("quad-badge live", "LIVE INPUT")
                    } else if demo {
                        ("quad-badge demo", "DEMO SIGNAL")
                    } else {
                        ("quad-badge", "STANDBY")
                    };
                    view! {
                        <span class=cls><span>{txt}</span></span>
                    }
                }}
                // 8-segment quadrilateral RMS level meter
                <div class="meter-bars" title="Input RMS level">
                    {(0..8).map(|i| {
                        let threshold = -54.0 + (i as f32) * 7.0;
                        view! {
                            <span class=move || {
                                let db = state.hud.get().rms_db;
                                if db >= threshold {
                                    if i >= 7 { "meter-seg hot" } else { "meter-seg on" }
                                } else {
                                    "meter-seg"
                                }
                            }></span>
                        }
                    }).collect_view()}
                </div>
            </div>

            <div class="header-controls">
                <button
                    id="btn-listen"
                    class=move || if state.listening.get() { "btn active" } else { "btn" }
                    title="Connect electric guitar USB interface or microphone (Shortcut: L)"
                    on:click=move |_| state.toggle_listen()
                >
                    {move || if state.listening.get() { "■ STOP [L]" } else { "● LISTEN [L]" }}
                </button>

                <button
                    id="btn-demo"
                    class=move || if state.demo_active.get() { "btn btn-secondary active" } else { "btn" }
                    title="Stream built-in Karplus-Strong virtual guitar signal"
                    on:click=move |_| state.toggle_demo()
                >
                    {move || if state.demo_active.get() { "■ DEMO ON" } else { "▸ DEMO" }}
                </button>

                <select
                    id="select-tuning"
                    class="select select-compact"
                    title="Guitar tuning"
                    prop:value=move || format!("{:?}", state.settings.get().tuning)
                    on:change=move |ev| {
                        let val = event_target_value(&ev);
                        let id = TuningId::ALL
                            .into_iter()
                            .find(|t| format!("{:?}", t) == val)
                            .unwrap_or(TuningId::StandardE);
                        state.update_settings(|s| s.tuning = id);
                    }
                >
                    {TuningId::ALL.into_iter().map(|t| {
                        let info = t.tuning();
                        view! {
                            <option value=format!("{:?}", t)>{info.short_name}</option>
                        }
                    }).collect_view()}
                </select>

                <button
                    id="btn-theme"
                    class="btn"
                    title="Toggle Day / Night theme (Shortcut: T)"
                    on:click=move |_| state.toggle_theme()
                >
                    {move || match state.settings.get().theme {
                        ThemeMode::Night => "DAY [T]",
                        ThemeMode::Day => "NIGHT [T]",
                    }}
                </button>

                <button
                    id="btn-fullscreen"
                    class=move || if state.stage_fullscreen.get() { "btn active" } else { "btn" }
                    title="Toggle Stage Fullscreen (Shortcut: F)"
                    on:click=move |_| state.stage_fullscreen.update(|f| *f = !*f)
                >
                    {move || if state.stage_fullscreen.get() { "⤢ EXIT [F]" } else { "⤢ STAGE [F]" }}
                </button>

                <button
                    id="btn-settings"
                    class=move || if state.active_tab.get() == WorkspaceTab::Settings { "btn active" } else { "btn" }
                    title="Open Audio Calibration & Settings"
                    on:click=move |_| {
                        state.stage_fullscreen.set(false);
                        state.active_tab.set(WorkspaceTab::Settings);
                    }
                >
                    "⚙ CFG"
                </button>
            </div>
        </header>
    }
}
