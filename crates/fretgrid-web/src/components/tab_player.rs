use fretgrid_core::tabs::{builtin_exercises, parse_ascii_tab, parse_chord_progression};
use fretgrid_core::{TabExercise, TabPlaybackMode, NUM_STRINGS};
use leptos::prelude::*;

use crate::state::{AppState, RUNTIME};

#[component]
pub fn TabPlayerPanel() -> impl IntoView {
    let state = expect_context::<AppState>();
    let builtins = builtin_exercises();

    let builder_open = RwSignal::new(false);
    let builder_mode = RwSignal::new("prog"); // "prog" or "tab"
    let builder_title = RwSignal::new(String::from("My Custom Jam"));
    let builder_bpm = RwSignal::new(String::from("96"));
    let builder_input = RwSignal::new(String::from("Am | F | C | G"));
    let builder_msg = RwSignal::new(Option::<(bool, String)>::None);

    let load_ex = move |ex: TabExercise| {
        let s = state.settings.get_untracked();
        let snap = RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            r.tab_player.load_exercise(ex);
            r.tab_snapshot(&s)
        });
        state.tab_snap.set(snap);
    };

    let toggle_play = move |_| {
        let s = state.settings.get_untracked();
        let snap = RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            if r.tab_player.completed {
                r.tab_player.restart();
            }
            r.tab_player.playing = !r.tab_player.playing;
            let _ = r.audio.ensure_context();
            r.tab_snapshot(&s)
        });
        state.tab_snap.set(snap);
    };

    let save_custom = move |_| {
        let title = builder_title.get_untracked();
        let bpm = builder_bpm.get_untracked().parse::<u16>().unwrap_or(96);
        let raw = builder_input.get_untracked();
        let tuning = state.settings.get_untracked().tuning;
        let parsed = if builder_mode.get_untracked() == "tab" {
            parse_ascii_tab(&title, bpm, &raw)
        } else {
            parse_chord_progression(&title, bpm, tuning, &raw)
        };
        match parsed {
            Ok(ex) => {
                let ex_id = ex.id.clone();
                let ex_name = ex.title.clone();
                state.update_progress(|p| {
                    p.custom_exercises.retain(|c| c.id != ex_id);
                    p.custom_exercises.push(ex.clone());
                });
                load_ex(ex);
                builder_msg.set(Some((true, format!("Saved '{}' to localStorage & loaded.", ex_name))));
            }
            Err(err) => {
                builder_msg.set(Some((false, err)));
            }
        }
    };

    view! {
        <div class="tab-layout">
            // Left Sidebar: 14 Built-in + Custom Exercises
            <div class="panel-box">
                <div class="panel-box-title">
                    <span>"RIFF & EXERCISE LIBRARY"</span>
                    <button
                        id="btn-toggle-builder"
                        class=move || if builder_open.get() { "btn btn-sm active" } else { "btn btn-sm btn-accent2" }
                        on:click=move |_| builder_open.update(|o| *o = !*o)
                    >
                        {move || if builder_open.get() { "✕ CLOSE" } else { "+ CUSTOM" }}
                    </button>
                </div>

                <div class="exercise-list">
                    {builtins.into_iter().map(|ex| {
                        let ex_id = ex.id.clone();
                        let ex_clone = ex.clone();
                        view! {
                            <button
                                class=move || if state.tab_snap.get().exercise.id == ex_id { "exercise-item active" } else { "exercise-item" }
                                on:click=move |_| load_ex(ex_clone.clone())
                            >
                                <span style="font-size:12px; font-weight:700;">{ex.title.clone()}</span>
                                <span class="muted-note">
                                    {format!("{} · {} · {} BPM", ex.category, ex.difficulty.label(), ex.bpm)}
                                </span>
                            </button>
                        }
                    }).collect_view()}

                    {move || state.progress.get().custom_exercises.into_iter().map(|ex| {
                        let ex_id = ex.id.clone();
                        let del_id = ex.id.clone();
                        let ex_clone = ex.clone();
                        view! {
                            <div class=move || if state.tab_snap.get().exercise.id == ex_id { "exercise-item active" } else { "exercise-item" }
                                 style="flex-direction:row; justify-content:space-between; align-items:center;"
                            >
                                <button style="background:none; border:none; text-align:left; cursor:pointer; flex:1; padding:0;"
                                        on:click=move |_| load_ex(ex_clone.clone())>
                                    <div style="font-size:12px; font-weight:700; color:var(--accent-2);">{ex.title.clone()}</div>
                                    <div class="muted-note">{format!("CUSTOM · {} STEPS · {} BPM", ex.steps.len(), ex.bpm)}</div>
                                </button>
                                <button class="btn btn-sm btn-danger" title="Delete custom exercise"
                                        on:click=move |_| state.update_progress(|p| p.custom_exercises.retain(|c| c.id != del_id))>
                                    "✕"
                                </button>
                            </div>
                        }
                    }).collect_view()}
                </div>
            </div>

            // Right Main Panel: Transport + Quadrilateral TAB Rail + Builder
            <div style="display:flex; flex-direction:column; gap:12px; min-width:0;">
                // Transport Bar
                <div class="panel-box">
                    <div style="display:flex; align-items:center; justify-content:space-between; gap:10px; flex-wrap:wrap;">
                        <div>
                            <div style="font-size:18px; font-weight:700;">{move || state.tab_snap.get().exercise.title}</div>
                            <div class="muted-note">
                                {move || {
                                    let t = state.tab_snap.get();
                                    format!(
                                        "STEP {}/{} · HITS {} · MISS {} · {}",
                                        (t.step_idx + 1).min(t.exercise.steps.len()),
                                        t.exercise.steps.len(),
                                        t.hits,
                                        t.misses,
                                        t.last_grade.label()
                                    )
                                }}
                            </div>
                        </div>

                        <div class="stage-toolbar-group">
                            <button id="btn-tab-play" class="btn btn-primary" on:click=toggle_play>
                                {move || if state.tab_snap.get().playing { "❚❚ PAUSE [SPACE]" } else { "▸ PLAY [SPACE]" }}
                            </button>
                            <button class="btn" on:click=move |_| {
                                let s = state.settings.get_untracked();
                                let snap = RUNTIME.with(|rt| {
                                    let mut r = rt.borrow_mut();
                                    r.tab_player.restart();
                                    r.tab_snapshot(&s)
                                });
                                state.tab_snap.set(snap);
                            }>"↺ RESTART"</button>
                            <button class="btn" on:click=move |_| {
                                let step_opt = RUNTIME.with(|rt| rt.borrow().tab_player.current_step().cloned());
                                if let Some(step) = step_opt {
                                    state.play_tab_step(&step);
                                }
                            }>"♪ HEAR STEP"</button>
                        </div>
                    </div>

                    // Playback Mode, BPM, Speed, Metronome, A-B Loop
                    <div class="grid-4">
                        <div>
                            <span class="field-label">"Mode"</span>
                            <div class="stage-toolbar-group">
                                <button
                                    class=move || if state.tab_snap.get().mode == TabPlaybackMode::WaitForNote { "btn btn-sm active" } else { "btn btn-sm" }
                                    on:click=move |_| {
                                        let s = state.settings.get_untracked();
                                        let snap = RUNTIME.with(|rt| {
                                            let mut r = rt.borrow_mut();
                                            r.tab_player.mode = TabPlaybackMode::WaitForNote;
                                            r.tab_snapshot(&s)
                                        });
                                        state.tab_snap.set(snap);
                                    }
                                >"WAIT"</button>
                                <button
                                    class=move || if state.tab_snap.get().mode == TabPlaybackMode::TempoSync { "btn btn-sm active" } else { "btn btn-sm" }
                                    on:click=move |_| {
                                        let s = state.settings.get_untracked();
                                        let snap = RUNTIME.with(|rt| {
                                            let mut r = rt.borrow_mut();
                                            r.tab_player.mode = TabPlaybackMode::TempoSync;
                                            r.tab_snapshot(&s)
                                        });
                                        state.tab_snap.set(snap);
                                    }
                                >"TEMPO"</button>
                            </div>
                        </div>

                        <div>
                            <span class="field-label">{move || format!("BPM: {}", state.tab_snap.get().bpm)}</span>
                            <input type="range" min="40" max="220"
                                prop:value=move || state.tab_snap.get().bpm.to_string()
                                on:input=move |ev| {
                                    let v = event_target_value(&ev).parse::<u16>().unwrap_or(96);
                                    let s = state.settings.get_untracked();
                                    let snap = RUNTIME.with(|rt| {
                                        let mut r = rt.borrow_mut();
                                        r.tab_player.bpm = v;
                                        r.tab_snapshot(&s)
                                    });
                                    state.tab_snap.set(snap);
                                }
                            />
                        </div>

                        <div>
                            <span class="field-label">{move || format!("SPEED: {:.0}%", state.tab_snap.get().speed_mult * 100.0)}</span>
                            <div class="chip-row">
                                {[0.5_f32, 0.75, 1.0, 1.25].into_iter().map(|mult| view! {
                                    <button
                                        class=move || if (state.tab_snap.get().speed_mult - mult).abs() < 0.01 { "btn btn-sm active" } else { "btn btn-sm" }
                                        on:click=move |_| {
                                            let s = state.settings.get_untracked();
                                            let snap = RUNTIME.with(|rt| {
                                                let mut r = rt.borrow_mut();
                                                r.tab_player.speed_mult = mult;
                                                r.tab_snapshot(&s)
                                            });
                                            state.tab_snap.set(snap);
                                        }
                                    >{format!("{:.0}%", mult * 100.0)}</button>
                                }).collect_view()}
                            </div>
                        </div>

                        <div>
                            <span class="field-label">"Metronome & Loop"</span>
                            <div class="stage-toolbar-group">
                                <button
                                    class=move || if state.tab_snap.get().metronome_on { "btn btn-sm btn-secondary active" } else { "btn btn-sm" }
                                    on:click=move |_| {
                                        let s = state.settings.get_untracked();
                                        let snap = RUNTIME.with(|rt| {
                                            let mut r = rt.borrow_mut();
                                            r.tab_player.metronome_on = !r.tab_player.metronome_on;
                                            r.tab_snapshot(&s)
                                        });
                                        state.tab_snap.set(snap);
                                    }
                                >
                                    {move || if state.tab_snap.get().metronome_on { "METRO: ON [M]" } else { "METRO: OFF [M]" }}
                                </button>
                                <button
                                    class=move || if state.tab_snap.get().loop_range.is_some() { "btn btn-sm active" } else { "btn btn-sm" }
                                    on:click=move |_| {
                                        let s = state.settings.get_untracked();
                                        let snap = RUNTIME.with(|rt| {
                                            let mut r = rt.borrow_mut();
                                            if r.tab_player.loop_range.is_some() {
                                                r.tab_player.loop_range = None;
                                            } else {
                                                let end = r.tab_player.exercise.steps.len().saturating_sub(1);
                                                r.tab_player.loop_range = Some((0, end));
                                            }
                                            r.tab_snapshot(&s)
                                        });
                                        state.tab_snap.set(snap);
                                    }
                                >
                                    {move || if state.tab_snap.get().loop_range.is_some() { "LOOP: ON" } else { "LOOP: OFF" }}
                                </button>
                            </div>
                        </div>
                    </div>
                </div>

                // Quadrilateral 6-String Scrolling TAB Rail
                <div class="tab-rail" role="region" aria-label="Interactive Guitar Tablature">
                    <div class="tab-labels-col">
                        <div class="tab-label-row" style="height:20px; font-size:9px; color:var(--accent-2);">"CH"</div>
                        {(0..NUM_STRINGS).rev().map(|s_idx| {
                            view! {
                                <div class="tab-label-row">
                                    {move || state.settings.get().tuning.tuning().string_label(s_idx)}
                                </div>
                            }
                        }).collect_view()}
                    </div>

                    {move || {
                        let snap = state.tab_snap.get();
                        snap.exercise.steps.into_iter().enumerate().map(|(i, step)| {
                            let is_active = i == snap.step_idx;
                            let in_loop = snap.loop_range.is_some_and(|(a, b)| i >= a && i <= b);
                            let cls = format!(
                                "tab-step-col{}{}",
                                if is_active { " active" } else { "" },
                                if in_loop { " in-loop" } else { "" }
                            );
                            let head = step.chord_label.clone().or(step.annotation.clone()).unwrap_or_default();
                            let step_click = step.clone();
                            view! {
                                <div class=cls on:click=move |_| {
                                    let s = state.settings.get_untracked();
                                    let new_snap = RUNTIME.with(|rt| {
                                        let mut r = rt.borrow_mut();
                                        r.tab_player.step_idx = i;
                                        r.tab_player.beat_accum = 0.0;
                                        r.tab_player.hold_ms = 0.0;
                                        r.tab_snapshot(&s)
                                    });
                                    state.tab_snap.set(new_snap);
                                    state.play_tab_step(&step_click);
                                }>
                                    <div class="tab-step-head">{head}</div>
                                    {(0..NUM_STRINGS).rev().map(|s_idx| {
                                        match step.notes[s_idx] {
                                            Some(f) => view! {
                                                <div class="tab-cell"><span class="tab-cell-fret">{f.to_string()}</span></div>
                                            }.into_any(),
                                            None => view! { <div class="tab-cell"></div> }.into_any(),
                                        }
                                    }).collect_view()}
                                </div>
                            }
                        }).collect_view()
                    }}
                </div>

                // Custom ASCII Tab / Chord Progression Builder
                {move || if builder_open.get() {
                    view! {
                        <div class="panel-box">
                            <div class="panel-box-title">
                                <span>"CUSTOM TAB & PROGRESSION BUILDER"</span>
                                <div class="stage-toolbar-group">
                                    <button
                                        class=move || if builder_mode.get() == "prog" { "btn btn-sm active" } else { "btn btn-sm" }
                                        on:click=move |_| {
                                            builder_mode.set("prog");
                                            builder_input.set("Am | F | C | G".into());
                                        }
                                    >"CHORD PROGRESSION"</button>
                                    <button
                                        class=move || if builder_mode.get() == "tab" { "btn btn-sm active" } else { "btn btn-sm" }
                                        on:click=move |_| {
                                            builder_mode.set("tab");
                                            builder_input.set("e|--0--3--5--|\nB|--1--3--5--|\nG|--0--0--5--|\nD|--2--0--7--|\nA|--3--2--7--|\nE|-----3--5--|".into());
                                        }
                                    >"6-LINE ASCII TAB"</button>
                                </div>
                            </div>

                            <div class="grid-2">
                                <div>
                                    <label class="field-label" for="custom-title">"Exercise Title"</label>
                                    <input id="custom-title" class="input" type="text"
                                        prop:value=move || builder_title.get()
                                        on:input=move |ev| builder_title.set(event_target_value(&ev))
                                    />
                                </div>
                                <div>
                                    <label class="field-label" for="custom-bpm">"Default BPM"</label>
                                    <input id="custom-bpm" class="input" type="number" min="40" max="220"
                                        prop:value=move || builder_bpm.get()
                                        on:input=move |ev| builder_bpm.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>

                            <div>
                                <label class="field-label" for="custom-raw">
                                    {move || if builder_mode.get() == "tab" {
                                        "Paste 6 lines (high e down to low E)"
                                    } else {
                                        "Enter bar-separated chord symbols (e.g. Am | F | C | G)"
                                    }}
                                </label>
                                <textarea id="custom-raw" class="textarea"
                                    prop:value=move || builder_input.get()
                                    on:input=move |ev| builder_input.set(event_target_value(&ev))
                                ></textarea>
                            </div>

                            {move || builder_msg.get().map(|(ok, msg)| view! {
                                <div class=if ok { "alert-banner ok" } else { "alert-banner error" }>{msg}</div>
                            })}

                            <div style="display:flex; gap:8px;">
                                <button id="btn-save-custom" class="btn btn-primary" on:click=save_custom>
                                    "SAVE & LOAD EXERCISE"
                                </button>
                            </div>
                        </div>
                    }.into_any()
                } else {
                    view! { <div></div> }.into_any()
                }}
            </div>
        </div>
    }
}
