use fretgrid_core::chords::{chord_voicings, ChordQuality, ChordVoicing};
use fretgrid_core::{CagedShape, PitchClass, ScaleKind, TriadQuality, TriadSet};
use leptos::prelude::*;

use crate::state::{AppState, ExplorerMode};

#[component]
pub fn ExplorerPanel() -> impl IntoView {
    let state = expect_context::<AppState>();

    let current_voicings = move || {
        let s = state.settings.get();
        chord_voicings(state.root_pc.get(), state.chord_quality.get(), s.tuning)
    };

    view! {
        <div class="explorer-grid">
            <div style="display:flex; flex-direction:column; gap:14px;">
                // Mode Switcher + Root Keys
                <div class="panel-box">
                    <div class="panel-box-title">
                        <span>"EXPLORER MODE & ROOT TONIC"</span>
                        <div class="stage-toolbar-group">
                            {[(ExplorerMode::Scales, "SCALES"), (ExplorerMode::Chords, "CHORDS"), (ExplorerMode::Triads, "TRIADS"), (ExplorerMode::FreePlay, "FREE PLAY")].into_iter().map(|(m, lbl)| {
                                view! {
                                    <button
                                        id=format!("exp-mode-{:?}", m).to_lowercase()
                                        class=move || if state.explorer_mode.get() == m { "btn btn-sm active" } else { "btn btn-sm" }
                                        on:click=move |_| state.explorer_mode.set(m)
                                    >
                                        {lbl}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    </div>

                    <div class="chip-row" aria-label="Root Note Selector">
                        {PitchClass::ALL.into_iter().map(|pc| {
                            view! {
                                <button
                                    class=move || if state.root_pc.get() == pc { "note-key active" } else { "note-key" }
                                    on:click=move |_| {
                                        state.root_pc.set(pc);
                                        state.chord_voicing_idx.set(0);
                                    }
                                >
                                    {pc.name_sharp()}
                                </button>
                            }
                        }).collect_view()}
                    </div>
                </div>

                // Dynamic Mode Options
                {move || match state.explorer_mode.get() {
                    ExplorerMode::Scales => view! {
                        <div class="panel-box">
                            <div class="panel-box-title">
                                <span>"SCALE & CAGED 5-POSITION OVERLAY"</span>
                                <button class="btn btn-sm btn-accent2" on:click=move |_| state.play_current_scale()>
                                    "▸ PLAY SCALE"
                                </button>
                            </div>
                            <div class="grid-2">
                                <div>
                                    <label class="field-label" for="select-scale">"Scale / Mode (14 Built-in)"</label>
                                    <select
                                        id="select-scale"
                                        class="select"
                                        prop:value=move || format!("{:?}", state.scale_kind.get())
                                        on:change=move |ev| {
                                            let val = event_target_value(&ev);
                                            if let Some(sk) = ScaleKind::ALL.into_iter().find(|k| format!("{:?}", k) == val) {
                                                state.scale_kind.set(sk);
                                            }
                                        }
                                    >
                                        {ScaleKind::ALL.into_iter().map(|sk| view! {
                                            <option value=format!("{:?}", sk)>{sk.name()}</option>
                                        }).collect_view()}
                                    </select>
                                </div>
                                <div>
                                    <span class="field-label">"CAGED Position Filter"</span>
                                    <div class="chip-row">
                                        {CagedShape::ALL.into_iter().map(|sh| view! {
                                            <button
                                                class=move || if state.caged_shape.get() == sh { "note-key active" } else { "note-key" }
                                                on:click=move |_| state.caged_shape.set(sh)
                                            >
                                                {sh.label()}
                                            </button>
                                        }).collect_view()}
                                    </div>
                                </div>
                            </div>
                            <div class="muted-note">
                                {move || {
                                    let r = state.root_pc.get();
                                    let sk = state.scale_kind.get();
                                    let notes = sk.pitch_classes(r).iter().map(|p| p.name_sharp()).collect::<Vec<_>>().join(" · ");
                                    format!("{} {}  —  FORMULA: {}  —  NOTES: {}", r.name_sharp(), sk.name(), sk.formula(), notes)
                                }}
                            </div>
                        </div>
                    }.into_any(),
                    ExplorerMode::Chords => view! {
                        <div class="panel-box">
                            <div class="panel-box-title">
                                <span>"CHORD LIBRARY & VOICINGS (38+ SHAPES)"</span>
                                <button class="btn btn-sm btn-primary" on:click=move |_| state.strum_current_chord()>
                                    "▸ STRUM CHORD"
                                </button>
                            </div>
                            <div class="chip-row">
                                {ChordQuality::ALL.into_iter().map(|q| view! {
                                    <button
                                        class=move || if state.chord_quality.get() == q { "btn btn-sm active" } else { "btn btn-sm" }
                                        on:click=move |_| {
                                            state.chord_quality.set(q);
                                            state.chord_voicing_idx.set(0);
                                        }
                                    >
                                        {q.display_name()}
                                    </button>
                                }).collect_view()}
                            </div>
                            <div style="display:flex; align-items:center; justify-content:space-between; gap:10px; flex-wrap:wrap;">
                                <span class="muted-note">
                                    {move || {
                                        let vs = current_voicings();
                                        let idx = state.chord_voicing_idx.get() % vs.len().max(1);
                                        vs.get(idx).map(|v| format!("VOICING {}/{}: {}", idx + 1, vs.len(), v.position_label)).unwrap_or_default()
                                    }}
                                </span>
                                <div class="stage-toolbar-group">
                                    <button class="btn btn-sm" on:click=move |_| {
                                        let len = current_voicings().len().max(1);
                                        state.chord_voicing_idx.update(|i| *i = (*i + len - 1) % len);
                                    }>"◀ PREV VOICING"</button>
                                    <button class="btn btn-sm" on:click=move |_| {
                                        let len = current_voicings().len().max(1);
                                        state.chord_voicing_idx.update(|i| *i = (*i + 1) % len);
                                    }>"NEXT VOICING ▶"</button>
                                </div>
                            </div>
                        </div>
                    }.into_any(),
                    ExplorerMode::Triads => view! {
                        <div class="panel-box">
                            <div class="panel-box-title">
                                <span>"TRIAD INVERSION EXPLORER"</span>
                            </div>
                            <div class="grid-2">
                                <div>
                                    <span class="field-label">"Quality"</span>
                                    <div class="chip-row">
                                        {TriadQuality::ALL.into_iter().map(|q| view! {
                                            <button
                                                class=move || if state.triad_quality.get() == q { "btn btn-sm active" } else { "btn btn-sm" }
                                                on:click=move |_| state.triad_quality.set(q)
                                            >
                                                {q.name()}
                                            </button>
                                        }).collect_view()}
                                    </div>
                                </div>
                                <div>
                                    <span class="field-label">"Adjacent String Set"</span>
                                    <div class="chip-row">
                                        {TriadSet::ALL.into_iter().map(|ts| view! {
                                            <button
                                                class=move || if state.triad_set.get() == ts { "btn btn-sm btn-secondary active" } else { "btn btn-sm" }
                                                on:click=move |_| state.triad_set.set(ts)
                                            >
                                                {ts.label()}
                                            </button>
                                        }).collect_view()}
                                    </div>
                                </div>
                            </div>
                            <p class="muted-note" style="margin:0;">
                                "Highlights close-voiced root, 1st, and 2nd inversion triads across your selected 3-string set."
                            </p>
                        </div>
                    }.into_any(),
                    ExplorerMode::FreePlay => view! {
                        <div class="panel-box">
                            <div class="panel-box-title"><span>"FREE PLAY VISUALIZER MODE"</span></div>
                            <p class="muted-note" style="margin:0;">
                                "No overlay clutter — only your live electric guitar strings, detected pitch beacon, and audio visualizer deck react in real time. Click any fret on the neck above to trigger the Karplus-Strong guitar synth."
                            </p>
                        </div>
                    }.into_any(),
                }}
            </div>

            // Right Column: Geometric Mini Chord Diagram Card
            <div class="chord-diagram-card">
                <span class="tel-label">"ACTIVE CHORD DIAGRAM"</span>
                {move || {
                    let vs = current_voicings();
                    let idx = state.chord_voicing_idx.get() % vs.len().max(1);
                    if let Some(v) = vs.get(idx).cloned() {
                        view! {
                            <div class="chord-diagram-title">{v.name.clone()}</div>
                            <span class="quad-badge"><span>{v.position_label.clone()}</span></span>
                            <MiniChordDiagram voicing=v />
                            <div style="display:flex; gap:8px; width:100%; justify-content:center;">
                                <button class="btn btn-primary" on:click=move |_| state.strum_current_chord()>
                                    "▸ STRUM"
                                </button>
                                <button class="btn" on:click=move |_| {
                                    state.explorer_mode.set(ExplorerMode::Chords);
                                }>
                                    "SHOW ON NECK"
                                </button>
                            </div>
                        }.into_any()
                    } else {
                        view! { <span class="muted-note">"No voicing"</span> }.into_any()
                    }
                }}
            </div>
        </div>
    }
}

#[component]
fn MiniChordDiagram(voicing: ChordVoicing) -> impl IntoView {
    let min_f = voicing.min_fretted();
    let max_f = voicing.max_fretted();
    let start_fret = if max_f <= 4 { 1 } else { min_f };
    let num_frets = 5;

    let x_for_s = |s: usize| 42.0 + (s as f64) * 23.0;
    let y_for_f = |row: usize| 34.0 + (row as f64) * 26.0;

    view! {
        <svg width="192" height="174" viewBox="0 0 192 174" aria-label=format!("{} chord box", voicing.name)>
            // Nut or starting fret marker
            {if start_fret == 1 {
                view! { <rect x="41" y="30" width="117" height="5" fill="var(--ink-primary)" /> }.into_any()
            } else {
                view! {
                    <text x="4" y="51" text-anchor="start" fill="var(--accent-1)" font-family="JetBrains Mono, monospace" font-size="11" font-weight="700">
                        {format!("{}fr", start_fret)}
                    </text>
                }.into_any()
            }}

            // Horizontal fret lines
            {(0..=num_frets).map(|r| {
                let y = y_for_f(r);
                view! { <line x1="42" y1=y x2="157" y2=y stroke="var(--border-strong)" stroke-width="1.5" /> }
            }).collect_view()}

            // Vertical string lines
            {(0..6).map(|s| {
                let x = x_for_s(s);
                let sw = 2.4 - (s as f64) * 0.25;
                view! { <line x1=x y1="34" x2=x y2=y_for_f(num_frets) stroke="var(--ink-secondary)" stroke-width=sw /> }
            }).collect_view()}

            // Open / Muted nut markers + Fretted squares
            {(0..6).map(|s| {
                let x = x_for_s(s);
                match voicing.frets[s] {
                    None => view! {
                        <text x=x y="20" text-anchor="middle" fill="var(--danger)" font-family="JetBrains Mono, monospace" font-size="12" font-weight="700">"X"</text>
                    }.into_any(),
                    Some(0) => view! {
                        <rect x=x-5.0 y="11" width="10" height="10" fill="none" stroke="var(--accent-1)" stroke-width="2" />
                    }.into_any(),
                    Some(f) => {
                        let rel = (f as i32 - start_fret as i32).max(0) as usize;
                        let cy = y_for_f(rel) + 13.0;
                        let finger = voicing.fingers[s].map(|n| n.to_string()).unwrap_or_default();
                        view! {
                            <g>
                                <rect x=x-9.0 y=cy-9.0 width="18" height="18" fill="var(--accent-1)" stroke="var(--ink-primary)" stroke-width="1.5" />
                                <text x=x y=cy+4.0 text-anchor="middle" fill="var(--accent-1-ink)" font-family="JetBrains Mono, monospace" font-size="11" font-weight="700">
                                    {finger}
                                </text>
                            </g>
                        }.into_any()
                    }
                }
            }).collect_view()}
        </svg>
    }
}
