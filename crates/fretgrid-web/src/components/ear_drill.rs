use fretgrid_core::EarDrillKind;
use leptos::prelude::*;

use crate::state::{AppState, RUNTIME};

#[component]
pub fn EarDrillPanel() -> impl IntoView {
    let state = expect_context::<AppState>();

    let next_q = move |_| {
        let s = state.settings.get_untracked();
        let tuning = s.tuning.tuning();
        let snap = RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            r.ear.next_question(&tuning);
            r.ear_snapshot(&s)
        });
        state.ear_snap.set(snap);
        state.play_ear_prompt();
    };

    let pick_option = move |opt: String| {
        let s = state.settings.get_untracked();
        let result = RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            let ok = r.ear.answer_option(&opt);
            let streak = r.ear.streak;
            let snap = r.ear_snapshot(&s);
            (ok, streak, snap)
        });
        state.ear_snap.set(result.2);
        state.update_progress(|p| {
            if result.0 {
                p.record_hit("ear", result.1);
            } else {
                p.record_miss("ear");
            }
        });
    };

    view! {
        <div class="grid-2">
            <div class="trainer-prompt">
                <div style="display:flex; align-items:center; justify-content:space-between; gap:8px; flex-wrap:wrap;">
                    <span class="tel-label">"EAR TRAINING & FRETBOARD DRILL"</span>
                    <span class="quad-badge demo"><span>"LIVE GUITAR OR CLICK"</span></span>
                </div>

                <div style="font-size:26px; font-weight:700; color:var(--accent-1); line-height:1.15;">
                    {move || state.ear_snap.get().prompt_text}
                </div>

                {move || match state.ear_snap.get().kind {
                    EarDrillKind::FindNoteOnString => view! {
                        <div class="muted-note">
                            "Click the matching fret directly on the 24-fret neck above OR play the note on your connected electric guitar."
                        </div>
                    }.into_any(),
                    EarDrillKind::IdentifyInterval => view! {
                        <div class="chip-row">
                            {state.ear_snap.get().options.into_iter().map(|opt| {
                                let opt_c = opt.clone();
                                view! {
                                    <button class="btn btn-sm" on:click=move |_| pick_option(opt_c.clone())>
                                        {opt}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any(),
                    EarDrillKind::IdentifyChordQuality => view! {
                        <div class="chip-row">
                            {state.ear_snap.get().options.into_iter().map(|opt| {
                                let opt_c = opt.clone();
                                view! {
                                    <button class="btn btn-sm" on:click=move |_| pick_option(opt_c.clone())>
                                        {opt}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any(),
                }}

                {move || {
                    let snap = state.ear_snap.get();
                    snap.answered.map(|ok| view! {
                        <div class=if ok { "alert-banner ok" } else { "alert-banner error" }>
                            {format!("{} — {}", if ok { "CORRECT" } else { "INCORRECT" }, snap.explanation)}
                        </div>
                    })
                }}

                <div style="display:flex; gap:8px; flex-wrap:wrap;">
                    <button class="btn btn-accent2" on:click=move |_| state.play_ear_prompt()>
                        "♪ PLAY AUDIO PROMPT"
                    </button>
                    <button id="btn-ear-next" class="btn btn-primary" on:click=next_q>
                        "NEXT QUESTION ▶"
                    </button>
                </div>
            </div>

            <div style="display:flex; flex-direction:column; gap:12px;">
                <div class="panel-box">
                    <div class="panel-box-title"><span>"DRILL MODE"</span></div>
                    <div class="chip-row">
                        {EarDrillKind::ALL.into_iter().map(|k| view! {
                            <button
                                id=format!("ear-mode-{:?}", k).to_lowercase()
                                class=move || if state.ear_snap.get().kind == k { "btn btn-sm active" } else { "btn btn-sm" }
                                on:click=move |_| {
                                    let s = state.settings.get_untracked();
                                    let tuning = s.tuning.tuning();
                                    let snap = RUNTIME.with(|rt| {
                                        let mut r = rt.borrow_mut();
                                        r.ear.set_kind(k, &tuning);
                                        r.ear_snapshot(&s)
                                    });
                                    state.ear_snap.set(snap);
                                }
                            >
                                {k.label()}
                            </button>
                        }).collect_view()}
                    </div>
                </div>

                <div class="grid-3">
                    <div class="stat-card">
                        <span class="tel-label">"SCORE"</span>
                        <span class="tel-value accent1">
                            {move || {
                                let e = state.ear_snap.get();
                                format!("{}/{}", e.hits, e.attempts)
                            }}
                        </span>
                    </div>
                    <div class="stat-card">
                        <span class="tel-label">"STREAK"</span>
                        <span class="tel-value accent2">{move || state.ear_snap.get().streak.to_string()}</span>
                    </div>
                    <div class="stat-card">
                        <span class="tel-label">"ACCURACY"</span>
                        <span class="tel-value">
                            {move || {
                                let e = state.ear_snap.get();
                                if e.attempts == 0 { "0%".into() } else { format!("{:.0}%", (e.hits as f32 / e.attempts as f32) * 100.0) }
                            }}
                        </span>
                    </div>
                </div>
            </div>
        </div>
    }
}
