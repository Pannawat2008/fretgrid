use std::cell::RefCell;
use std::rc::Rc;

use fretgrid_core::chords::chord_voicings;
use fretgrid_core::scales::triad_positions;
use fretgrid_core::{Interval, PracticeTarget, Tuning, NUM_STRINGS};
use leptos::html::Canvas;
use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{window, CanvasRenderingContext2d, KeyboardEvent};

use crate::canvas::fretboard::{render_fretboard, FretMarker, FretboardConfig, FretboardOverlay};
use crate::canvas::telemetry::{render_telemetry_deck, DeckRenderParams};
use crate::canvas::ThemeColors;
use crate::components::ear_drill::EarDrillPanel;
use crate::components::explorer::ExplorerPanel;
use crate::components::header::Header;
use crate::components::settings::SettingsPanel;
use crate::components::song_ai::SongAiPanel;
use crate::components::stage::HeroStage;
use crate::components::tab_player::TabPlayerPanel;
use crate::components::trainer::TrainerPanel;
use crate::state::{AppState, ExplorerMode, RuntimeEngine, SongSourceMode, WorkspaceTab, RUNTIME};

fn build_overlay(
    state: AppState,
    runtime: &RuntimeEngine,
    tuning: &Tuning,
    max_fret: u8,
) -> FretboardOverlay {
    let mut ov = FretboardOverlay::default();
    let s = state.settings.get_untracked();
    let tab = state.active_tab.get_untracked();
    let root_pc = state.root_pc.get_untracked();

    match tab {
        WorkspaceTab::Explorer | WorkspaceTab::Settings => {
            match state.explorer_mode.get_untracked() {
                ExplorerMode::Scales => {
                    let scale = state.scale_kind.get_untracked();
                    let caged = state.caged_shape.get_untracked();
                    let windows = caged.fret_windows(root_pc);
                    if !windows.is_empty() {
                        ov.caged_label = Some(format!("{}-SHAPE", caged.label()));
                        ov.caged_windows = windows.clone();
                    }
                    for st in 0..NUM_STRINGS {
                        for f in 0..=max_fret {
                            let pc = tuning.pitch_class_at(st, f);
                            let semi = root_pc.interval_to(pc);
                            if scale.contains_interval(semi) {
                                // If CAGED shape is active, dim outside or filter strictly inside window
                                if !ov.caged_windows.is_empty()
                                    && !ov.caged_windows.iter().any(|&(lo, hi)| f >= lo && f <= hi)
                                {
                                    continue;
                                }
                                let label = if s.show_intervals {
                                    Interval::from_semitones(semi).short.to_string()
                                } else {
                                    pc.name_sharp().to_string()
                                };
                                ov.markers.push(FretMarker {
                                    string_idx: st,
                                    fret: f,
                                    is_root: semi == 0,
                                    label,
                                    is_target: false,
                                    is_chord_tone: false,
                                });
                            }
                        }
                    }
                }
                ExplorerMode::Chords => {
                    let quality = state.chord_quality.get_untracked();
                    let vs = chord_voicings(root_pc, quality, s.tuning);
                    if !vs.is_empty() {
                        let v = &vs[state.chord_voicing_idx.get_untracked() % vs.len()];
                        ov.barre = v.barre.clone();
                        for (st, fret_opt) in v.frets.iter().enumerate() {
                            match fret_opt {
                                None => ov.muted_strings[st] = true,
                                Some(0) => {
                                    ov.open_strings[st] = true;
                                    let pc = tuning.pitch_class_at(st, 0);
                                    let semi = root_pc.interval_to(pc);
                                    ov.markers.push(FretMarker {
                                        string_idx: st,
                                        fret: 0,
                                        is_root: semi == 0,
                                        label: if s.show_intervals {
                                            Interval::from_semitones(semi).short.to_string()
                                        } else {
                                            pc.name_sharp().to_string()
                                        },
                                        is_target: false,
                                        is_chord_tone: true,
                                    });
                                }
                                Some(f) => {
                                    let pc = tuning.pitch_class_at(st, *f);
                                    let semi = root_pc.interval_to(pc);
                                    let label = if s.show_intervals {
                                        Interval::from_semitones(semi).short.to_string()
                                    } else {
                                        v.fingers[st]
                                            .map(|n| n.to_string())
                                            .unwrap_or_else(|| pc.name_sharp().to_string())
                                    };
                                    ov.markers.push(FretMarker {
                                        string_idx: st,
                                        fret: *f,
                                        is_root: semi == 0,
                                        label,
                                        is_target: false,
                                        is_chord_tone: true,
                                    });
                                }
                            }
                        }
                    }
                }
                ExplorerMode::Triads => {
                    let positions = triad_positions(
                        root_pc,
                        state.triad_quality.get_untracked(),
                        state.triad_set.get_untracked(),
                        tuning,
                        max_fret,
                    );
                    for p in positions {
                        let pc = tuning.pitch_class_at(p.string_idx, p.fret);
                        ov.markers.push(FretMarker {
                            string_idx: p.string_idx,
                            fret: p.fret,
                            is_root: p.interval == 0,
                            label: if s.show_intervals {
                                Interval::from_semitones(p.interval).short.to_string()
                            } else {
                                pc.name_sharp().to_string()
                            },
                            is_target: false,
                            is_chord_tone: true,
                        });
                    }
                }
                ExplorerMode::FreePlay => {}
            }
        }
        WorkspaceTab::Trainer => match &runtime.trainer.target {
            PracticeTarget::Chord { root, quality, .. } => {
                let vs = chord_voicings(*root, *quality, s.tuning);
                if let Some(v) = vs.first() {
                    ov.barre = v.barre.clone();
                    for (st, fret_opt) in v.frets.iter().enumerate() {
                        match fret_opt {
                            None => ov.muted_strings[st] = true,
                            Some(f) => {
                                if *f == 0 {
                                    ov.open_strings[st] = true;
                                }
                                let pc = tuning.pitch_class_at(st, *f);
                                let semi = root.interval_to(pc);
                                ov.target_frets.push((st, *f));
                                ov.markers.push(FretMarker {
                                    string_idx: st,
                                    fret: *f,
                                    is_root: semi == 0,
                                    label: pc.name_sharp().to_string(),
                                    is_target: true,
                                    is_chord_tone: true,
                                });
                            }
                        }
                    }
                }
            }
            PracticeTarget::Note {
                pitch_class,
                string_hint,
                fret_hint,
                ..
            } => {
                ov.target_frets.push((*string_hint, *fret_hint));
                ov.markers.push(FretMarker {
                    string_idx: *string_hint,
                    fret: *fret_hint,
                    is_root: true,
                    label: pitch_class.name_sharp().to_string(),
                    is_target: true,
                    is_chord_tone: true,
                });
            }
        },
        WorkspaceTab::TabPlayer => {
            if let Some(step) = runtime.tab_player.current_step() {
                for (st, fret_opt) in step.notes.iter().enumerate() {
                    match fret_opt {
                        None => ov.muted_strings[st] = true,
                        Some(f) => {
                            if *f == 0 {
                                ov.open_strings[st] = true;
                            }
                            let pc = tuning.pitch_class_at(st, *f);
                            ov.target_frets.push((st, *f));
                            ov.markers.push(FretMarker {
                                string_idx: st,
                                fret: *f,
                                is_root: false,
                                label: pc.name_sharp().to_string(),
                                is_target: true,
                                is_chord_tone: true,
                            });
                        }
                    }
                }
            }
        }
        WorkspaceTab::EarDrills => {
            if runtime.ear.answered.is_some()
                && runtime.ear.kind == fretgrid_core::EarDrillKind::FindNoteOnString
            {
                let pc = tuning.pitch_class_at(runtime.ear.target_string, runtime.ear.target_fret);
                ov.target_frets
                    .push((runtime.ear.target_string, runtime.ear.target_fret));
                ov.markers.push(FretMarker {
                    string_idx: runtime.ear.target_string,
                    fret: runtime.ear.target_fret,
                    is_root: true,
                    label: pc.name_sharp().to_string(),
                    is_target: true,
                    is_chord_tone: true,
                });
            }
        }
        WorkspaceTab::SongAi => {
            let active_seg = match runtime.song_source_mode {
                SongSourceMode::File => {
                    let t = runtime.audio.song_current_time();
                    runtime
                        .song_analysis
                        .as_ref()
                        .and_then(|a| a.segment_index_at(t).and_then(|i| a.segments.get(i)))
                }
                SongSourceMode::TabAudio | SongSourceMode::RoomMic => runtime
                    .song_analysis
                    .as_ref()
                    .and_then(|a| a.segments.last()),
                SongSourceMode::None => None,
            };
            if let Some(seg) = active_seg {
                for (st, fret_opt) in seg.voicing_frets.iter().enumerate() {
                    match fret_opt {
                        None => ov.muted_strings[st] = true,
                        Some(f) => {
                            if *f == 0 {
                                ov.open_strings[st] = true;
                            }
                            let pc = tuning.pitch_class_at(st, *f);
                            let semi = seg.root.interval_to(pc);
                            ov.target_frets.push((st, *f));
                            ov.markers.push(FretMarker {
                                string_idx: st,
                                fret: *f,
                                is_root: semi == 0,
                                label: if s.show_intervals {
                                    Interval::from_semitones(semi).short.to_string()
                                } else {
                                    pc.name_sharp().to_string()
                                },
                                is_target: true,
                                is_chord_tone: true,
                            });
                        }
                    }
                }
            }
        }
    }

    ov
}

#[component]
pub fn App() -> impl IntoView {
    let state = AppState::init();
    provide_context(state);

    let fretboard_ref: NodeRef<Canvas> = NodeRef::new();
    let telemetry_ref: NodeRef<Canvas> = NodeRef::new();

    // Global keyboard shortcuts (ignore when typing in form controls)
    Effect::new(move |_| {
        let closure = Closure::<dyn FnMut(KeyboardEvent)>::new(move |ev: KeyboardEvent| {
            if let Some(target) = ev.target() {
                if let Ok(el) = target.dyn_into::<web_sys::Element>() {
                    let tag = el.tag_name().to_uppercase();
                    if tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT" {
                        return;
                    }
                }
            }
            match ev.key().as_str() {
                "t" | "T" => {
                    ev.prevent_default();
                    state.toggle_theme();
                }
                "l" | "L" => {
                    ev.prevent_default();
                    state.toggle_listen();
                }
                "f" | "F" => {
                    ev.prevent_default();
                    state.stage_fullscreen.update(|f| *f = !*f);
                }
                "Escape" => {
                    state.stage_fullscreen.set(false);
                }
                "m" | "M" => {
                    ev.prevent_default();
                    let s = state.settings.get_untracked();
                    let snap = RUNTIME.with(|rt| {
                        let mut r = rt.borrow_mut();
                        r.tab_player.metronome_on = !r.tab_player.metronome_on;
                        r.tab_snapshot(&s)
                    });
                    state.tab_snap.set(snap);
                }
                " " => {
                    ev.prevent_default();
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
                }
                "g" | "G" if state.active_tab.get_untracked() == WorkspaceTab::SongAi => {
                    ev.prevent_default();
                    state.cycle_stem_preset();
                }
                "r" | "R" if state.active_tab.get_untracked() == WorkspaceTab::SongAi => {
                    ev.prevent_default();
                    state.toggle_loop_chord();
                }
                _ => {}
            }
        });
        if let Some(win) = window() {
            let _ = win.add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref());
        }
        // Keep listener alive for app lifetime
        closure.forget();
    });

    // 60 FPS RequestAnimationFrame loop driving DSP, Trainers, and Canvas2D Visualizers
    Effect::new(move |_| {
        type RafSlot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;
        let raf_cb: RafSlot = Rc::new(RefCell::new(None));
        let raf_cb_clone = Rc::clone(&raf_cb);

        *raf_cb.borrow_mut() = Some(Closure::new(move |ts_ms: f64| {
            let settings = state.settings.get_untracked();
            let tuning = settings.tuning.tuning();
            let demo_on = state.demo_active.get_untracked();
            let tab_mode = state.active_tab.get_untracked();

            let mut discrete_trainer_hit = false;
            let mut discrete_tab_hit = false;
            let mut discrete_tab_miss = false;
            let mut discrete_tab_done: Option<String> = None;
            let mut discrete_ear_hit = false;
            let mut push_trainer = false;
            let mut push_tab = false;
            let mut push_ear = false;
            let mut push_song = false;
            let mut trigger_live_ai = false;
            let mut hud_snap = None;
            let mut trainer_snap = None;
            let mut tab_snap = None;
            let mut ear_snap = None;
            let mut song_snap = None;
            let mut trainer_streak = 0u32;
            let mut ear_streak = 0u32;

            RUNTIME.with(|rt| {
                let mut r = rt.borrow_mut();
                let dt_sec = if r.last_ts_ms <= 0.0 {
                    0.016
                } else {
                    ((ts_ms - r.last_ts_ms) / 1000.0).clamp(0.004, 0.05)
                } as f32;
                r.last_ts_ms = ts_ms;
                r.frame_count = r.frame_count.wrapping_add(1);

                // Pull PCM frame from live USB/mic OR built-in Karplus-Strong DemoStreamer
                let live_mic_frame = if r.audio.listening {
                    r.audio.read_time_domain().map(|s| s.to_vec())
                } else {
                    None
                };
                let tel = if let Some(ref frame) = live_mic_frame {
                    r.dsp.process_frame(frame, dt_sec, &tuning)
                } else if demo_on {
                    let frame = r.demo.step(dt_sec, &tuning);
                    r.dsp.process_frame(&frame, dt_sec, &tuning)
                } else {
                    r.dsp.process_frame(&[], dt_sec, &tuning)
                };
                r.telemetry = tel;

                // Dual-stream Song AI pipeline (simultaneous with electric guitar input!)
                match r.song_source_mode {
                    SongSourceMode::File => {
                        if let (Some(a), Some(b)) = (r.song_loop_a, r.song_loop_b) {
                            if b > a + 0.12
                                && r.audio.song_is_playing()
                                && r.audio.song_current_time() >= b
                            {
                                r.audio.seek_song(a);
                                if r.loop_chord_on
                                    && matches!(
                                        settings.stems.audition_mode,
                                        fretgrid_core::ChordAuditionMode::SynthChord
                                            | fretgrid_core::ChordAuditionMode::Both
                                    )
                                {
                                    if let Some(frets) = r
                                        .looped_seg_idx
                                        .and_then(|i| {
                                            r.song_analysis.as_ref().and_then(|an| an.segments.get(i))
                                        })
                                        .map(|seg| seg.voicing_frets)
                                    {
                                        let sr = r.audio.current_sample_rate();
                                        let gain = if settings.stems.audition_mode
                                            == fretgrid_core::ChordAuditionMode::Both
                                        {
                                            0.45
                                        } else {
                                            0.85
                                        };
                                        let mut pcm = fretgrid_core::Synth::strum_chord(
                                            frets,
                                            &tuning,
                                            settings.a4_hz,
                                            (b - a).clamp(0.4, 2.5),
                                            sr,
                                            18.0,
                                        );
                                        for v in &mut pcm {
                                            *v *= gain;
                                        }
                                        r.audio.play_pcm(&pcm, sr);
                                        for (st, f_opt) in frets.iter().enumerate() {
                                            if let Some(f) = f_opt {
                                                r.dsp.excite_string(st, *f, &tuning, 0.85);
                                            }
                                        }
                                    }
                                }
                            }
                        } else if r.audio.tick_stem_end() {
                            push_song = true;
                        }
                    }
                    SongSourceMode::TabAudio => {
                        let sr = r.audio.current_sample_rate();
                        if let Some(frame) = r.audio.read_song_time_domain().map(|s| s.to_vec()) {
                            let capo = r.song_capo;
                            if r.live_song.process_live(&frame, sr, dt_sec, settings.a4_hz, &tuning, capo) {
                                r.song_analysis = Some(r.live_song.snapshot_analysis("Live Tab Stream"));
                                push_song = true;
                            }
                        }
                        if settings.ai.live_assist_enabled && !r.live_song.recent_segments.is_empty() {
                            r.live_ai_timer += dt_sec;
                            if r.live_ai_timer >= settings.ai.live_interval_sec.max(6) as f32 {
                                r.live_ai_timer = 0.0;
                                trigger_live_ai = true;
                            }
                        }
                    }
                    SongSourceMode::RoomMic => {
                        let sr = r.audio.current_sample_rate();
                        if let Some(ref frame) = live_mic_frame {
                            let capo = r.song_capo;
                            if r.live_song.process_live(frame, sr, dt_sec, settings.a4_hz, &tuning, capo) {
                                r.song_analysis = Some(r.live_song.snapshot_analysis("Live Room Mic"));
                                push_song = true;
                            }
                        }
                        if settings.ai.live_assist_enabled && !r.live_song.recent_segments.is_empty() {
                            r.live_ai_timer += dt_sec;
                            if r.live_ai_timer >= settings.ai.live_interval_sec.max(6) as f32 {
                                r.live_ai_timer = 0.0;
                                trigger_live_ai = true;
                            }
                        }
                    }
                    SongSourceMode::None => {}
                }

                // Update active learning workspace state machine
                let tel_clone = r.telemetry.clone();
                if tab_mode == WorkspaceTab::Trainer
                    && r.trainer.update(&tel_clone, dt_sec, &tuning)
                {
                    discrete_trainer_hit = true;
                    trainer_streak = r.trainer.streak;
                    push_trainer = true;
                }
                if r.tab_player.playing {
                    let (metro, chg, done, hit, miss) =
                        r.tab_player
                            .update(&tel_clone, dt_sec, &tuning, settings.tolerance);
                    if let Some(accent) = metro {
                        r.audio.play_metronome(accent);
                    }
                    if chg || done || hit || miss {
                        push_tab = true;
                    }
                    if hit {
                        discrete_tab_hit = true;
                    }
                    if miss {
                        discrete_tab_miss = true;
                    }
                    if done {
                        discrete_tab_done = Some(r.tab_player.exercise.id.clone());
                    }
                }
                if tab_mode == WorkspaceTab::EarDrills
                    && r.ear
                        .check_live_audio(&tel_clone, dt_sec, settings.tolerance)
                        .is_some()
                {
                    discrete_ear_hit = true;
                    ear_streak = r.ear.streak;
                    push_ear = true;
                }

                // Render both HiDPI Canvas2D elements directly at 60 FPS
                let colors = ThemeColors::from_dom();
                let time_sec = ts_ms / 1000.0;

                if let Some(fb_el) = fretboard_ref.get_untracked() {
                    let canvas: &web_sys::HtmlCanvasElement = fb_el.unchecked_ref();
                    if let Ok(Some(ctx_val)) = canvas.get_context("2d") {
                        if let Ok(ctx) = ctx_val.dyn_into::<CanvasRenderingContext2d>() {
                            let cfg = FretboardConfig {
                                max_fret: settings.fret_range.max_fret(),
                                left_handed: settings.left_handed,
                                orientation: settings.orientation,
                                show_intervals: settings.show_intervals,
                                root_pc: state.root_pc.get_untracked(),
                                time_sec,
                            };
                            let mut ov = build_overlay(state, &r, &tuning, cfg.max_fret);
                            ov.hover_pos = r.hover_pos;
                            render_fretboard(
                                canvas,
                                &ctx,
                                &tuning,
                                &r.telemetry,
                                &ov,
                                cfg,
                                &colors,
                            );
                        }
                    }
                }

                if let Some(tl_el) = telemetry_ref.get_untracked() {
                    let canvas: &web_sys::HtmlCanvasElement = tl_el.unchecked_ref();
                    if let Ok(Some(ctx_val)) = canvas.get_context("2d") {
                        if let Ok(ctx) = ctx_val.dyn_into::<CanvasRenderingContext2d>() {
                            render_telemetry_deck(
                                canvas,
                                &ctx,
                                &r.telemetry,
                                &tuning,
                                DeckRenderParams {
                                    mode: settings.deck_mode,
                                    noise_gate_db: settings.noise_gate_db,
                                    time_sec,
                                },
                                &colors,
                            );
                        }
                    }
                }

                // Sync reactive HUD snapshots at ~15 Hz (every 4th frame) or discrete events
                if r.frame_count.is_multiple_of(4) {
                    hud_snap = Some(r.hud_snapshot(&settings));
                    if tab_mode == WorkspaceTab::Trainer {
                        push_trainer = true;
                    }
                    if r.tab_player.playing {
                        push_tab = true;
                    }
                    if tab_mode == WorkspaceTab::SongAi && r.song_source_mode != SongSourceMode::None {
                        push_song = true;
                    }
                }
                if push_trainer {
                    trainer_snap = Some(r.trainer_snapshot());
                }
                if push_tab {
                    tab_snap = Some(r.tab_snapshot(&settings));
                }
                if push_ear {
                    ear_snap = Some(r.ear_snapshot(&settings));
                }
                if push_song {
                    song_snap = Some(r.song_snapshot());
                }
            });

            if let Some(h) = hud_snap {
                state.hud.set(h);
            }
            if let Some(t) = trainer_snap {
                state.trainer_snap.set(t);
            }
            if let Some(tb) = tab_snap {
                state.tab_snap.set(tb);
            }
            if let Some(e) = ear_snap {
                state.ear_snap.set(e);
            }
            if let Some(sg) = song_snap {
                state.song_snap.set(sg);
            }
            if trigger_live_ai && !state.ai_busy.get_untracked() && !state.api_key.get_untracked().trim().is_empty() {
                state.refine_song_ai();
            }
            if discrete_trainer_hit {
                state.update_progress(|p| p.record_hit("trainer", trainer_streak));
            }
            if discrete_tab_hit {
                state.update_progress(|p| p.record_hit("tab", 1));
            }
            if discrete_tab_miss {
                state.update_progress(|p| p.record_miss("tab"));
            }
            if let Some(id) = discrete_tab_done {
                state.update_progress(|p| p.mark_exercise_complete(&id));
            }
            if discrete_ear_hit {
                state.update_progress(|p| p.record_hit("ear", ear_streak));
            }

            if let Some(win) = window() {
                if let Some(ref cb) = *raf_cb_clone.borrow() {
                    let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
                }
            }
        }));

        if let Some(win) = window() {
            if let Some(ref cb) = *raf_cb.borrow() {
                let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
            }
        }
        // Hold closure reference for app lifetime
        let _keep = raf_cb;
    });

    view! {
        <div class=move || if state.stage_fullscreen.get() { "app-shell stage-fullscreen" } else { "app-shell" }>
            <Header />

            <main class="main-content">
                <HeroStage fretboard_ref=fretboard_ref telemetry_ref=telemetry_ref />

                <section class="workspace-section" aria-label="Guitar Learning Workspaces">
                    <nav class="workspace-nav" role="tablist">
                        {WorkspaceTab::ALL.into_iter().map(|(tab, label)| view! {
                            <button
                                id=format!("ws-tab-{:?}", tab).to_lowercase()
                                role="tab"
                                class=move || if state.active_tab.get() == tab { "trap-tab active" } else { "trap-tab" }
                                on:click=move |_| state.active_tab.set(tab)
                            >
                                {label}
                            </button>
                        }).collect_view()}
                    </nav>

                    <div class="workspace-panel">
                        {move || match state.active_tab.get() {
                            WorkspaceTab::Explorer => view! { <ExplorerPanel /> }.into_any(),
                            WorkspaceTab::Trainer => view! { <TrainerPanel /> }.into_any(),
                            WorkspaceTab::TabPlayer => view! { <TabPlayerPanel /> }.into_any(),
                            WorkspaceTab::EarDrills => view! { <EarDrillPanel /> }.into_any(),
                            WorkspaceTab::Settings => view! { <SettingsPanel /> }.into_any(),
                            WorkspaceTab::SongAi => view! { <SongAiPanel /> }.into_any(),
                        }}
                    </div>
                </section>
            </main>
        </div>
    }
}
