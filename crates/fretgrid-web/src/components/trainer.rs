use fretgrid_core::chords::chord_voicings;
use fretgrid_core::{
    FeedbackKind, PracticeDrillKind, PracticeTarget, TolerancePreset,
};
use leptos::prelude::*;

use crate::state::{AppState, RUNTIME};

#[component]
pub fn TrainerPanel() -> impl IntoView {
    let state = expect_context::<AppState>();

    let play_reference = move |_| {
        let s = state.settings.get_untracked();
        let tuning = s.tuning.tuning();
        RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            let sr = r.audio.current_sample_rate();
            match r.trainer.target.clone() {
                PracticeTarget::Chord { root, quality, .. } => {
                    if let Some(v) = chord_voicings(root, quality, s.tuning).first() {
                        let pcm = fretgrid_core::Synth::strum_chord(
                            v.frets, &tuning, s.a4_hz, 1.5, sr, 20.0,
                        );
                        r.audio.play_pcm(&pcm, sr);
                        for (st, fret) in v.frets.iter().enumerate() {
                            if let Some(f) = fret {
                                r.dsp.excite_string(st, *f, &tuning, 0.85);
                            }
                        }
                    }
                }
                PracticeTarget::Note { midi, string_hint, fret_hint, .. } => {
                    let hz = fretgrid_core::theory::midi_to_freq(midi as f32, s.a4_hz);
                    let pcm = fretgrid_core::Synth::pluck_note(hz, 1.3, sr, 0.85, 0.65);
                    r.audio.play_pcm(&pcm, sr);
                    r.dsp.excite_string(string_hint, fret_hint, &tuning, 0.9);
                }
            }
        });
    };

    let skip_target = move |_| {
        let s = state.settings.get_untracked();
        let tuning = s.tuning.tuning();
        let snap = RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            r.trainer.skip(&tuning);
            r.trainer_snapshot()
        });
        state.trainer_snap.set(snap);
        state.update_progress(|p| p.record_miss("trainer"));
    };

    view! {
        <div class="grid-2">
            <div class="trainer-prompt">
                <div style="display:flex; align-items:center; justify-content:space-between; gap:8px; flex-wrap:wrap;">
                    <span class="tel-label">"GUIDED PRACTICE PROMPT"</span>
                    {move || {
                        let fb = state.trainer_snap.get().feedback;
                        let cls = match fb {
                            FeedbackKind::Locked | FeedbackKind::Perfect => "quad-badge locked",
                            FeedbackKind::Sharp | FeedbackKind::Flat => "quad-badge warn",
                            FeedbackKind::Skipped | FeedbackKind::Miss => "quad-badge danger",
                            _ => "quad-badge",
                        };
                        view! { <span class=cls><span>{fb.label()}</span></span> }
                    }}
                </div>

                <div class="trainer-target-big">{move || state.trainer_snap.get().target_label}</div>
                <div class="tel-sub">{move || state.trainer_snap.get().target_sub}</div>

                <div>
                    <div style="display:flex; justify-content:space-between; margin-bottom:4px;">
                        <span class="tel-label">"HOLD-LOCK PROGRESS"</span>
                        <span class="tel-sub">{move || format!("{:.0}%", state.trainer_snap.get().hold_progress * 100.0)}</span>
                    </div>
                    <div class="hold-bar-track">
                        <div class="hold-bar-fill" style:width=move || format!("{:.1}%", state.trainer_snap.get().hold_progress * 100.0)></div>
                    </div>
                </div>

                <div style="display:flex; gap:8px; flex-wrap:wrap;">
                    <button class="btn btn-primary" on:click=play_reference>"▸ PLAY REFERENCE"</button>
                    <button class="btn" on:click=skip_target>"SKIP ▶"</button>
                    <button
                        class=move || if state.demo_active.get() { "btn btn-secondary active" } else { "btn" }
                        on:click=move |_| state.toggle_demo()
                    >
                        {move || if state.demo_active.get() { "■ STOP DEMO" } else { "▸ TEST WITH DEMO" }}
                    </button>
                </div>
            </div>

            <div style="display:flex; flex-direction:column; gap:12px;">
                <div class="panel-box">
                    <div class="panel-box-title"><span>"DRILL TYPE & TOLERANCE PRESET"</span></div>
                    <div>
                        <span class="field-label">"Select Practice Drill"</span>
                        <div class="chip-row">
                            {PracticeDrillKind::ALL.into_iter().map(|d| view! {
                                <button
                                    id=format!("drill-{:?}", d).to_lowercase()
                                    class=move || if state.trainer_snap.get().drill == d { "btn btn-sm active" } else { "btn btn-sm" }
                                    on:click=move |_| {
                                        let tuning = state.settings.get_untracked().tuning.tuning();
                                        let snap = RUNTIME.with(|rt| {
                                            let mut r = rt.borrow_mut();
                                            r.trainer.set_drill(d, &tuning);
                                            r.trainer_snapshot()
                                        });
                                        state.trainer_snap.set(snap);
                                    }
                                >
                                    {d.label()}
                                </button>
                            }).collect_view()}
                        </div>
                    </div>

                    <div>
                        <span class="field-label">"Smart Adaptive Tolerance"</span>
                        <div class="chip-row">
                            {TolerancePreset::ALL.into_iter().map(|preset| view! {
                                <button
                                    class=move || if state.settings.get().tolerance == preset { "btn btn-sm btn-secondary active" } else { "btn btn-sm" }
                                    on:click=move |_| state.update_settings(|s| s.tolerance = preset)
                                >
                                    {format!("{} ({})", preset.label(), preset.desc())}
                                </button>
                            }).collect_view()}
                        </div>
                    </div>
                </div>

                <div class="grid-4">
                    <div class="stat-card">
                        <span class="tel-label">"STREAK"</span>
                        <span class="tel-value accent1">{move || state.trainer_snap.get().streak.to_string()}</span>
                    </div>
                    <div class="stat-card">
                        <span class="tel-label">"BEST"</span>
                        <span class="tel-value">{move || state.trainer_snap.get().best_streak.to_string()}</span>
                    </div>
                    <div class="stat-card">
                        <span class="tel-label">"ACCURACY"</span>
                        <span class="tel-value accent2">{move || format!("{:.0}%", state.trainer_snap.get().accuracy_pct)}</span>
                    </div>
                    <div class="stat-card">
                        <span class="tel-label">"AVG LOCK"</span>
                        <span class="tel-value">{move || format!("{:.1}s", state.trainer_snap.get().avg_latency_ms / 1000.0)}</span>
                    </div>
                </div>
            </div>
        </div>
    }
}
