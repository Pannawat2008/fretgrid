use fretgrid_core::{EarDrillKind, FretRange, FretboardOrientation, VisualizerDeckMode};
use leptos::html::Canvas;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::canvas::fretboard::{hit_test_fretboard, FretboardConfig};
use crate::state::{AppState, WorkspaceTab, RUNTIME};

#[component]
pub fn HeroStage(
    fretboard_ref: NodeRef<Canvas>,
    telemetry_ref: NodeRef<Canvas>,
) -> impl IntoView {
    let state = expect_context::<AppState>();

    let current_cfg = move || {
        let s = state.settings.get_untracked();
        FretboardConfig {
            max_fret: s.fret_range.max_fret(),
            left_handed: s.left_handed,
            orientation: s.orientation,
            show_intervals: s.show_intervals,
            root_pc: state.root_pc.get_untracked(),
            time_sec: 0.0,
        }
    };

    let on_pointer_move = move |ev: web_sys::MouseEvent| {
        let Some(canvas) = fretboard_ref.get_untracked() else {
            return;
        };
        let el: &web_sys::HtmlCanvasElement = canvas.unchecked_ref();
        let hit = hit_test_fretboard(el, ev.client_x() as f64, ev.client_y() as f64, current_cfg());
        RUNTIME.with(|rt| rt.borrow_mut().hover_pos = hit);
    };

    let on_pointer_leave = move |_| {
        RUNTIME.with(|rt| rt.borrow_mut().hover_pos = None);
    };

    let on_canvas_click = move |ev: web_sys::MouseEvent| {
        let Some(canvas) = fretboard_ref.get_untracked() else {
            return;
        };
        let el: &web_sys::HtmlCanvasElement = canvas.unchecked_ref();
        let Some((s_idx, fret)) =
            hit_test_fretboard(el, ev.client_x() as f64, ev.client_y() as f64, current_cfg())
        else {
            return;
        };

        state.pluck_fret(s_idx, fret);

        // In Ear Drill "Find Note on String" mode, clicking a fret answers the question!
        if state.active_tab.get_untracked() == WorkspaceTab::EarDrills {
            let settings = state.settings.get_untracked();
            let tuning = settings.tuning.tuning();
            let answered = RUNTIME.with(|rt| {
                let mut r = rt.borrow_mut();
                if r.ear.kind == EarDrillKind::FindNoteOnString && r.ear.answered.is_none() {
                    let ok = r.ear.answer_fret(s_idx, fret, &tuning);
                    let streak = r.ear.streak;
                    let snap = r.ear_snapshot(&settings);
                    Some((ok, streak, snap))
                } else {
                    None
                }
            });
            if let Some((ok, streak, snap)) = answered {
                state.ear_snap.set(snap);
                state.update_progress(|p| {
                    if ok {
                        p.record_hit("ear", streak);
                    } else {
                        p.record_miss("ear");
                    }
                });
            }
        }
    };

    view! {
        <section class="hero-stage" aria-label="Interactive Guitar Visualizer Stage">
            // Top Stage Toolbar
            <div class="stage-toolbar">
                <div class="stage-toolbar-group">
                    <span class="tel-label">"FRETBOARD"</span>
                    <button
                        id="btn-frets-12"
                        class=move || if state.settings.get().fret_range == FretRange::Frets12 { "btn btn-sm active" } else { "btn btn-sm" }
                        on:click=move |_| state.update_settings(|s| s.fret_range = FretRange::Frets12)
                    >"12 FR"</button>
                    <button
                        id="btn-frets-24"
                        class=move || if state.settings.get().fret_range == FretRange::Frets24 { "btn btn-sm active" } else { "btn btn-sm" }
                        on:click=move |_| state.update_settings(|s| s.fret_range = FretRange::Frets24)
                    >"24 FR"</button>

                    <button
                        id="btn-lefthanded"
                        class=move || if state.settings.get().left_handed { "btn btn-sm active" } else { "btn btn-sm" }
                        on:click=move |_| state.update_settings(|s| s.left_handed = !s.left_handed)
                    >{move || if state.settings.get().left_handed { "LEFTY: ON" } else { "LEFTY: OFF" }}</button>

                    <button
                        id="btn-orientation"
                        class="btn btn-sm"
                        on:click=move |_| state.update_settings(|s| {
                            s.orientation = match s.orientation {
                                FretboardOrientation::TabHighTop => FretboardOrientation::PovLowTop,
                                FretboardOrientation::PovLowTop => FretboardOrientation::TabHighTop,
                            };
                        })
                    >
                        {move || match state.settings.get().orientation {
                            FretboardOrientation::TabHighTop => "VIEW: TAB (e TOP)",
                            FretboardOrientation::PovLowTop => "VIEW: POV (E TOP)",
                        }}
                    </button>

                    <button
                        id="btn-labels"
                        class=move || if state.settings.get().show_intervals { "btn btn-sm btn-secondary active" } else { "btn btn-sm" }
                        on:click=move |_| state.update_settings(|s| s.show_intervals = !s.show_intervals)
                    >
                        {move || if state.settings.get().show_intervals { "LABELS: INTERVALS" } else { "LABELS: NOTES" }}
                    </button>
                </div>

                <div class="stage-toolbar-group">
                    <span class="muted-note">
                        {move || {
                            let s = state.settings.get();
                            format!(
                                "{} · A4={:.0}Hz · CLICK ANY FRET TO PLUCK",
                                s.tuning.tuning().name,
                                s.a4_hz
                            )
                        }}
                    </span>
                </div>
            </div>

            // Error notice if audio permissions fail
            {move || state.audio_error.get().map(|err| view! {
                <div class="alert-banner error" role="alert">
                    {format!("AUDIO ERROR: {} — TIP: Try ▸ DEMO mode or verify browser microphone permission.", err)}
                </div>
            })}

            // 24-Fret Interactive Canvas2D
            <div class="fretboard-wrap">
                <canvas
                    id="fretboard-canvas"
                    class="fretboard-canvas"
                    node_ref=fretboard_ref
                    on:mousemove=on_pointer_move
                    on:mouseleave=on_pointer_leave
                    on:click=on_canvas_click
                ></canvas>
            </div>

            // Persistent Live Telemetry HUD Strip
            <div class="telemetry-strip">
                <div class="telemetry-cell">
                    <span class="tel-label">"DETECTED NOTE"</span>
                    <span class=move || if state.hud.get().has_pitch { "tel-value accent1" } else { "tel-value" }>
                        {move || state.hud.get().note_label}
                    </span>
                    <span class="tel-sub">
                        {move || {
                            let h = state.hud.get();
                            if h.has_pitch { format!("{:.2} Hz", h.freq_hz) } else { "WAITING SIGNAL".into() }
                        }}
                    </span>
                </div>

                <div class="telemetry-cell">
                    <span class="tel-label">"PITCH OFFSET"</span>
                    <span class=move || {
                        let h = state.hud.get();
                        if h.has_pitch && h.cents.abs() <= 4.0 { "tel-value accent1" } else { "tel-value" }
                    }>
                        {move || {
                            let h = state.hud.get();
                            if h.has_pitch { format!("{:+.1} ¢", h.cents) } else { "--".into() }
                        }}
                    </span>
                    <span class="tel-sub">
                        {move || {
                            let h = state.hud.get();
                            if !h.has_pitch {
                                "±3¢ LOCK"
                            } else if h.cents.abs() <= 3.0 {
                                "IN TUNE"
                            } else if h.cents > 0.0 {
                                "SHARP (TUNE DOWN)"
                            } else {
                                "FLAT (TUNE UP)"
                            }
                        }}
                    </span>
                </div>

                <div class="telemetry-cell">
                    <span class="tel-label">"CHORD DETECT"</span>
                    <span class=move || if state.hud.get().has_chord { "tel-value accent2" } else { "tel-value" }>
                        {move || state.hud.get().chord_label}
                    </span>
                    <span class="tel-sub">
                        {move || {
                            let h = state.hud.get();
                            if h.has_chord { format!("CONF {:.0}%", h.chord_conf) } else { "120 TEMPLATES".into() }
                        }}
                    </span>
                </div>

                <div class="telemetry-cell">
                    <span class="tel-label">"ACTIVE STRING"</span>
                    <span class="tel-value">
                        {move || state.hud.get().nearest_string_label}
                    </span>
                    <span class="tel-sub">
                        {move || state.settings.get().channel_mode.label()}
                    </span>
                </div>

                <div class="telemetry-cell">
                    <span class="tel-label">"INPUT RMS"</span>
                    <span class="tel-value">
                        {move || {
                            let h = state.hud.get();
                            if h.rms_db <= -85.0 { "-∞ dB".into() } else { format!("{:.1} dB", h.rms_db) }
                        }}
                    </span>
                    <span class="tel-sub">
                        {move || {
                            let h = state.hud.get();
                            let gate = state.settings.get().noise_gate_db;
                            format!("GATE {:.0} · {}", gate, if h.gate_open { "OPEN" } else { "CLOSED" })
                        }}
                    </span>
                </div>

                <div class="telemetry-cell">
                    <span class="tel-label">"TOLERANCE / MODE"</span>
                    <span class="tel-value">
                        {move || state.settings.get().tolerance.label()}
                    </span>
                    <span class="tel-sub">
                        {move || state.settings.get().tolerance.desc()}
                    </span>
                </div>
            </div>

            // Switchable 4-Mode Geometric Audio Visualizer Deck
            <div class="audio-deck">
                <div class="deck-header">
                    <div class="deck-tabs" role="tablist" aria-label="Audio Visualizer Modes">
                        {VisualizerDeckMode::ALL.into_iter().map(|mode| {
                            view! {
                                <button
                                    id=format!("deck-tab-{:?}", mode).to_lowercase()
                                    role="tab"
                                    class=move || {
                                        if state.settings.get().deck_mode == mode {
                                            "trap-tab deck-tab active"
                                        } else {
                                            "trap-tab deck-tab"
                                        }
                                    }
                                    on:click=move |_| state.update_settings(|s| s.deck_mode = mode)
                                >
                                    {mode.code()}
                                </button>
                            }
                        }).collect_view()}
                    </div>
                    <div class="stage-toolbar-group">
                        <span class="muted-note">"60 FPS · YIN + 4096-FFT HPCP"</span>
                    </div>
                </div>
                <div class="deck-canvas-wrap">
                    <canvas
                        id="telemetry-canvas"
                        class="deck-canvas"
                        node_ref=telemetry_ref
                    ></canvas>
                </div>
            </div>
        </section>
    }
}
