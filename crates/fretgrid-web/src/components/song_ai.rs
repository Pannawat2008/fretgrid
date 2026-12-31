use fretgrid_core::{
    AiAnalysisMode, AiProviderPreset, ChordAuditionMode, StemBackendPreset, StemMixState,
    StemPreset,
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{File, HtmlInputElement};

use crate::state::{AppState, SongSourceMode, RUNTIME};

fn fmt_time(sec: f32) -> String {
    let s = sec.max(0.0).floor() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[component]
pub fn SongAiPanel() -> impl IntoView {
    let state = expect_context::<AppState>();
    let show_proxy_guide = RwSignal::new(false);
    let show_mixer_drawer = RwSignal::new(false);
    let show_neural_drawer = RwSignal::new(false);

    let handle_file = move |file: File| {
        state.load_uploaded_song_file(file);
    };

    let on_file_change = move |ev: web_sys::Event| {
        let Some(target) = ev.target() else {
            return;
        };
        let Ok(input) = target.dyn_into::<HtmlInputElement>() else {
            return;
        };
        let Some(files) = input.files() else {
            return;
        };
        if let Some(file) = files.get(0) {
            handle_file(file);
        }
    };

    let on_drop = move |ev: web_sys::DragEvent| {
        ev.prevent_default();
        if let Some(dt) = ev.data_transfer() {
            if let Some(files) = dt.files() {
                if let Some(file) = files.get(0) {
                    handle_file(file);
                }
            }
        }
    };

    let toggle_play = move |_| {
        let snap = RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            match r.song_source_mode {
                SongSourceMode::File => {
                    if r.audio.song_is_playing() {
                        r.audio.pause_song_file();
                    } else {
                        r.audio.stop_chord_audition();
                        let _ = r.audio.play_song_file();
                    }
                }
                SongSourceMode::TabAudio => {
                    r.audio.stop_song_tab_capture();
                    r.song_source_mode = SongSourceMode::None;
                }
                SongSourceMode::RoomMic => {
                    r.song_source_mode = SongSourceMode::None;
                }
                SongSourceMode::None => {}
            }
            r.song_snapshot()
        });
        state.song_snap.set(snap);
    };

    view! {
        <div class="song-grid">
            // Left Column: Source, Transport, Toggleable Guitar Stem Rack, Now/Next, Timeline
            <div style="display:flex; flex-direction:column; gap:12px; min-width:0;">
                // Source Picker & Drop Zone
                <div class="panel-box">
                    <div class="panel-box-title">
                        <span>"06 SONG AI — GUITAR CHORD ANALYZER"</span>
                        {move || {
                            let snap = state.song_snap.get();
                            let src = snap
                                .analysis
                                .as_ref()
                                .map(|a| a.source_tag.as_str())
                                .unwrap_or("HPSS + VITERBI");
                            let cls = if src.contains("AI") || src.contains("STEM") {
                                "quad-badge live"
                            } else if snap.playing {
                                "quad-badge demo"
                            } else {
                                "quad-badge"
                            };
                            view! { <span class=cls><span>{src.to_string()}</span></span> }
                        }}
                    </div>

                    <div class="drop-zone"
                        on:dragover=move |ev: web_sys::DragEvent| ev.prevent_default()
                        on:drop=on_drop
                    >
                        <div style="display:flex; align-items:center; gap:8px; flex-wrap:wrap;">
                            <label class="btn btn-sm" for="song-file-input" style="cursor:pointer;">
                                "↑ UPLOAD MP3 / WAV / OGG"
                            </label>
                            <input
                                id="song-file-input"
                                type="file"
                                accept="audio/*"
                                style="display:none;"
                                on:change=on_file_change
                            />
                            <button
                                id="btn-song-tab-capture"
                                class=move || if state.song_snap.get().source_mode == SongSourceMode::TabAudio { "btn btn-sm btn-secondary active" } else { "btn btn-sm" }
                                title="Capture live audio from a YouTube/Spotify tab (Chrome/Edge)"
                                on:click=move |_| state.start_tab_audio_capture()
                            >
                                "⊞ CAPTURE TAB AUDIO"
                            </button>
                            <button
                                id="btn-song-mic"
                                class=move || if state.song_snap.get().source_mode == SongSourceMode::RoomMic { "btn btn-sm active" } else { "btn btn-sm" }
                                title="Analyze music playing over room speakers via microphone"
                                on:click=move |_| {
                                    if !state.listening.get_untracked() {
                                        state.toggle_listen();
                                    }
                                    let snap = RUNTIME.with(|rt| {
                                        let mut r = rt.borrow_mut();
                                        r.audio.stop_song_tab_capture();
                                        r.audio.pause_song_file();
                                        r.live_song.reset();
                                        r.song_analysis = None;
                                        r.song_source_mode = SongSourceMode::RoomMic;
                                        r.loop_chord_on = false;
                                        r.looped_seg_idx = None;
                                        r.live_ai_timer = 0.0;
                                        r.song_snapshot()
                                    });
                                    state.song_snap.set(snap);
                                }
                            >
                                "● ROOM MIC"
                            </button>
                        </div>

                        <button
                            id="btn-song-demo"
                            class="btn btn-sm btn-primary"
                            title="Generate and analyze a 12.8s stereo drums+bass+guitar backing track (Em-G-D-C)"
                            on:click=move |_| state.load_demo_song()
                        >
                            "▸ DEMO BACKING TRACK"
                        </button>
                    </div>

                    // Transport Controls
                    <div style="display:flex; align-items:center; gap:8px; flex-wrap:wrap;">
                        <button id="btn-song-play" class="btn btn-sm btn-primary" on:click=toggle_play>
                            {move || if state.song_snap.get().playing { "❚❚ PAUSE / STOP" } else { "▸ PLAY" }}
                        </button>
                        <span class="tel-sub" style="min-width:86px;">
                            {move || {
                                let sn = state.song_snap.get();
                                format!("{} / {}", fmt_time(sn.current_sec), fmt_time(sn.duration_sec))
                            }}
                        </span>
                        <input
                            type="range"
                            style="flex:1; min-width:120px;"
                            min="0"
                            max=move || format!("{:.1}", state.song_snap.get().duration_sec.max(1.0))
                            step="0.1"
                            prop:value=move || format!("{:.1}", state.song_snap.get().current_sec)
                            on:input=move |ev| {
                                if let Ok(t) = event_target_value(&ev).parse::<f32>() {
                                    let snap = RUNTIME.with(|rt| {
                                        let mut r = rt.borrow_mut();
                                        r.audio.seek_song(t);
                                        r.song_snapshot()
                                    });
                                    state.song_snap.set(snap);
                                }
                            }
                        />
                        <div class="stage-toolbar-group">
                            {[0.5_f32, 0.75, 1.0, 1.25].into_iter().map(|spd| view! {
                                <button
                                    id=format!("btn-song-spd-{}", (spd * 100.0) as u32)
                                    class=move || if (state.song_snap.get().speed - spd).abs() < 0.01 { "btn btn-sm active" } else { "btn btn-sm" }
                                    on:click=move |_| state.set_song_speed(spd)
                                >
                                    {format!("{:.0}%", spd * 100.0)}
                                </button>
                            }).collect_view()}
                        </div>
                    </div>

                    // A-B Loop, Capo, and Send to Tab Player
                    <div style="display:flex; align-items:center; justify-content:space-between; gap:8px; flex-wrap:wrap; border-top:1px solid var(--border-subtle); padding-top:8px;">
                        <div class="stage-toolbar-group">
                            <button class="btn btn-sm" on:click=move |_| {
                                let snap = RUNTIME.with(|rt| {
                                    let mut r = rt.borrow_mut();
                                    r.loop_chord_on = false;
                                    r.looped_seg_idx = None;
                                    r.song_loop_a = Some(r.audio.song_current_time());
                                    r.song_snapshot()
                                });
                                state.song_snap.set(snap);
                            }>
                                {move || state.song_snap.get().loop_a.map(|a| format!("A: {}", fmt_time(a))).unwrap_or_else(|| "SET A".into())}
                            </button>
                            <button class="btn btn-sm" on:click=move |_| {
                                let snap = RUNTIME.with(|rt| {
                                    let mut r = rt.borrow_mut();
                                    r.loop_chord_on = false;
                                    r.looped_seg_idx = None;
                                    r.song_loop_b = Some(r.audio.song_current_time());
                                    r.song_snapshot()
                                });
                                state.song_snap.set(snap);
                            }>
                                {move || state.song_snap.get().loop_b.map(|b| format!("B: {}", fmt_time(b))).unwrap_or_else(|| "SET B".into())}
                            </button>
                            <button class="btn btn-sm" on:click=move |_| {
                                let snap = RUNTIME.with(|rt| {
                                    let mut r = rt.borrow_mut();
                                    r.song_loop_a = None;
                                    r.song_loop_b = None;
                                    r.loop_chord_on = false;
                                    r.looped_seg_idx = None;
                                    r.song_snapshot()
                                });
                                state.song_snap.set(snap);
                            }>"CLEAR A-B"</button>

                            <select
                                id="select-song-capo"
                                class="select select-compact"
                                prop:value=move || state.song_snap.get().capo.to_string()
                                on:change=move |ev| {
                                    if let Ok(c) = event_target_value(&ev).parse::<u8>() {
                                        state.set_song_capo(c);
                                    }
                                }
                            >
                                {(0u8..=7u8).map(|c| view! {
                                    <option value=c.to_string()>{if c == 0 { "CAPO: NONE".into() } else { format!("CAPO {}", c) }}</option>
                                }).collect_view()}
                            </select>

                            {move || state.song_snap.get().analysis.map(|a| {
                                let rec = a.suggested_capo.capo_fret;
                                view! {
                                    <button class="btn btn-sm btn-accent2" on:click=move |_| state.set_song_capo(rec)>
                                        {format!("AUTO CAPO ({})", rec)}
                                    </button>
                                }
                            })}
                        </div>

                        <button
                            id="btn-song-to-tab"
                            class="btn btn-sm"
                            on:click=move |_| state.send_song_to_tab_player()
                        >
                            "→ SEND TO 03 TAB PLAYER"
                        </button>
                    </div>
                </div>

                // Toggleable Guitar Stem Separator Rack (Quick Rack + Collapsible 4-Stem Mixer + Cloud Neural 6-Stem)
                <div class="panel-box stem-rack">
                    <div class="panel-box-title">
                        <span>"GUITAR STEM SEPARATOR"</span>
                        <div style="display:flex; align-items:center; gap:8px;">
                            {move || {
                                let enabled = state.settings.get().stems.enabled;
                                let sn = state.song_snap.get();
                                let tag = if !enabled {
                                    "BYPASSED".to_string()
                                } else {
                                    sn.stems_source_tag
                                };
                                let cls = if !enabled {
                                    "quad-badge"
                                } else if tag.contains("NEURAL") || tag.contains("CUSTOM") || tag.contains("LIVE") {
                                    "quad-badge live"
                                } else if sn.stems_ready {
                                    "quad-badge locked"
                                } else {
                                    "quad-badge demo"
                                };
                                view! { <span id="stem-engine-badge" class=cls><span>{tag}</span></span> }
                            }}
                            <button
                                id="btn-stem-master-toggle"
                                class=move || if state.settings.get().stems.enabled { "btn btn-sm active" } else { "btn btn-sm" }
                                on:click=move |_| state.toggle_stems_enabled()
                            >
                                {move || if state.settings.get().stems.enabled { "STEMS: ON" } else { "STEMS: OFF" }}
                            </button>
                        </div>
                    </div>

                    {move || if state.settings.get().stems.enabled {
                        view! {
                            <div style="display:flex; flex-direction:column; gap:10px;">
                                // Quick Presets & Guitar/Backing Balance
                                <div class="stem-preset-row">
                                    <div class="stage-toolbar-group">
                                        <button
                                            id="btn-stem-preset-full"
                                            class=move || if state.song_snap.get().stem_mix.preset == StemPreset::FullMix { "btn btn-sm active" } else { "btn btn-sm" }
                                            on:click=move |_| state.set_stem_preset(StemPreset::FullMix)
                                        >"FULL MIX"</button>
                                        <button
                                            id="btn-stem-preset-guitar"
                                            class=move || if state.song_snap.get().stem_mix.preset == StemPreset::GuitarSolo { "btn btn-sm active" } else { "btn btn-sm" }
                                            on:click=move |_| state.set_stem_preset(StemPreset::GuitarSolo)
                                        >"GUITAR SOLO"</button>
                                        <button
                                            id="btn-stem-preset-minus"
                                            class=move || if state.song_snap.get().stem_mix.preset == StemPreset::MinusGuitar { "btn btn-sm btn-secondary active" } else { "btn btn-sm" }
                                            on:click=move |_| state.set_stem_preset(StemPreset::MinusGuitar)
                                        >"MINUS GUITAR"</button>
                                    </div>

                                    <div class="stem-quick-sliders">
                                        <label class="stem-inline-slider">
                                            <span class="tel-label">"GUITAR"</span>
                                            <input
                                                id="slider-stem-guitar"
                                                type="range" min="0" max="1.5" step="0.05"
                                                prop:value=move || {
                                                    let m = state.song_snap.get().stem_mix;
                                                    format!("{:.2}", if m.muted[0] { 0.0 } else { m.gains[0] })
                                                }
                                                on:input=move |ev| {
                                                    if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                                        state.set_stem_guitar_level(v);
                                                    }
                                                }
                                            />
                                        </label>
                                        <label class="stem-inline-slider">
                                            <span class="tel-label">"BACKING"</span>
                                            <input
                                                id="slider-stem-backing"
                                                type="range" min="0" max="1.5" step="0.05"
                                                prop:value=move || format!("{:.2}", state.song_snap.get().stem_mix.backing_level())
                                                on:input=move |ev| {
                                                    if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                                        state.set_stem_backing_level(v);
                                                    }
                                                }
                                            />
                                        </label>
                                    </div>
                                </div>

                                // Action Strip
                                <div style="display:flex; align-items:center; justify-content:space-between; gap:8px; flex-wrap:wrap; border-top:1px solid var(--border-subtle); padding-top:8px;">
                                    <div class="stage-toolbar-group">
                                        <button
                                            id="btn-analyze-source-toggle"
                                            class=move || if state.settings.get().stems.analyze_from_guitar_stem { "btn btn-sm active" } else { "btn btn-sm" }
                                            on:click=move |_| state.toggle_analyze_from_guitar_stem()
                                        >
                                            {move || if state.settings.get().stems.analyze_from_guitar_stem {
                                                "ANALYZE: GUITAR STEM"
                                            } else {
                                                "ANALYZE: FULL MIX"
                                            }}
                                        </button>
                                        <button
                                            id="btn-reanalyze-guitar-stem"
                                            class="btn btn-sm btn-accent2"
                                            disabled=move || !state.song_snap.get().stems_ready
                                            on:click=move |_| state.reanalyze_chords_from_guitar_stem()
                                        >
                                            "↻ RE-ANALYZE GUITAR"
                                        </button>
                                        <button
                                            id="btn-toggle-4stem-mixer"
                                            class=move || if show_mixer_drawer.get() { "btn btn-sm active" } else { "btn btn-sm" }
                                            on:click=move |_| show_mixer_drawer.update(|o| *o = !*o)
                                        >
                                            "⊞ 4-STEM MIXER"
                                        </button>
                                        <button
                                            id="btn-toggle-neural-api"
                                            class=move || if show_neural_drawer.get() { "btn btn-sm btn-secondary active" } else { "btn btn-sm" }
                                            on:click=move |_| show_neural_drawer.update(|o| *o = !*o)
                                        >
                                            "✦ CLOUD NEURAL 6-STEM"
                                        </button>
                                    </div>

                                    {move || if state.song_snap.get().source_mode == SongSourceMode::TabAudio {
                                        view! {
                                            <button
                                                id="btn-tab-monitor"
                                                class=move || if state.song_snap.get().tab_monitor_filtered { "btn btn-sm btn-danger" } else { "btn btn-sm" }
                                                on:click=move |_| state.toggle_tab_monitor()
                                            >
                                                {move || if state.song_snap.get().tab_monitor_filtered {
                                                    "MONITOR FILTERED TAB: ON"
                                                } else {
                                                    "MONITOR FILTERED TAB: OFF"
                                                }}
                                            </button>
                                        }.into_any()
                                    } else {
                                        view! { <span></span> }.into_any()
                                    }}
                                </div>

                                // Collapsible 4-Stem Mixer Drawer + WAV Exports
                                {move || if show_mixer_drawer.get() {
                                    view! {
                                        <div class="stem-drawer" id="drawer-4stem-mixer">
                                            <div class="stem-mixer-grid">
                                                {(0usize..4usize).map(|ch| {
                                                    let label = StemMixState::CHANNEL_LABELS[ch];
                                                    view! {
                                                        <div class="stem-channel-row">
                                                            <span class="stem-ch-name">{label}</span>
                                                            <button
                                                                id=format!("btn-stem-mute-{}", ch)
                                                                class=move || if state.song_snap.get().stem_mix.muted[ch] { "btn btn-sm btn-danger" } else { "btn btn-sm" }
                                                                on:click=move |_| state.toggle_stem_mute(ch)
                                                            >"M"</button>
                                                            <button
                                                                id=format!("btn-stem-solo-{}", ch)
                                                                class=move || if state.song_snap.get().stem_mix.solo[ch] { "btn btn-sm active" } else { "btn btn-sm" }
                                                                on:click=move |_| state.toggle_stem_solo(ch)
                                                            >"S"</button>
                                                            <input
                                                                id=format!("slider-stem-ch-{}", ch)
                                                                type="range" min="0" max="1.5" step="0.05"
                                                                style="flex:1; min-width:90px;"
                                                                prop:value=move || format!("{:.2}", state.song_snap.get().stem_mix.gains[ch])
                                                                on:input=move |ev| {
                                                                    if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                                                        state.set_stem_channel_gain(ch, v);
                                                                    }
                                                                }
                                                            />
                                                            <span class="tel-sub" style="min-width:42px; text-align:right;">
                                                                {move || {
                                                                    let g = state.song_snap.get().stem_mix.effective_gains()[ch];
                                                                    format!("{:.0}%", g * 100.0)
                                                                }}
                                                            </span>
                                                        </div>
                                                    }
                                                }).collect_view()}
                                            </div>
                                            <div style="display:flex; gap:8px; flex-wrap:wrap; border-top:1px solid var(--border-subtle); padding-top:8px;">
                                                <button
                                                    id="btn-export-guitar-wav"
                                                    class="btn btn-sm"
                                                    disabled=move || !state.song_snap.get().stems_ready
                                                    on:click=move |_| state.export_stem_wav(true)
                                                >"↓ EXPORT GUITAR.WAV"</button>
                                                <button
                                                    id="btn-export-backing-wav"
                                                    class="btn btn-sm"
                                                    disabled=move || !state.song_snap.get().stems_ready
                                                    on:click=move |_| state.export_stem_wav(false)
                                                >"↓ EXPORT BACKING.WAV"</button>
                                            </div>
                                        </div>
                                    }.into_any()
                                } else {
                                    view! { <span></span> }.into_any()
                                }}

                                // Collapsible Cloud Neural 6-Stem Drawer (Replicate htdemucs_6s + Custom HTTP)
                                {move || if show_neural_drawer.get() {
                                    view! {
                                        <div class="stem-drawer" id="drawer-cloud-neural">
                                            <div class="grid-2" style="gap:8px;">
                                                <div>
                                                    <label class="field-label" for="stem-backend-select">"Cloud Neural Backend"</label>
                                                    <select
                                                        id="stem-backend-select"
                                                        class="select"
                                                        prop:value=move || format!("{:?}", state.settings.get().stems.backend)
                                                        on:change=move |ev| {
                                                            let val = event_target_value(&ev);
                                                            if let Some(b) = StemBackendPreset::CLOUD_ALL
                                                                .into_iter()
                                                                .find(|p| format!("{:?}", p) == val)
                                                            {
                                                                state.update_stem_config(|c| c.backend = b);
                                                            }
                                                        }
                                                    >
                                                        {StemBackendPreset::CLOUD_ALL.into_iter().map(|b| view! {
                                                            <option value=format!("{:?}", b)>{b.label()}</option>
                                                        }).collect_view()}
                                                    </select>
                                                </div>
                                                <div>
                                                    <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:4px;">
                                                        <label class="field-label" for="stem-api-key" style="margin:0;">"Stem API Key (Session-Only)"</label>
                                                        <button class="btn btn-sm" on:click=move |_| state.set_stem_api_key(String::new())>"CLEAR"</button>
                                                    </div>
                                                    <input
                                                        id="stem-api-key"
                                                        class="input"
                                                        type="password"
                                                        autocomplete="off"
                                                        placeholder="r8_... (Replicate) or bearer token"
                                                        prop:value=move || state.stem_api_key.get()
                                                        on:input=move |ev| state.set_stem_api_key(event_target_value(&ev))
                                                    />
                                                </div>
                                            </div>

                                            {move || match state.settings.get().stems.backend {
                                                StemBackendPreset::ReplicateHtdemucs6s => view! {
                                                    <div>
                                                        <label class="field-label" for="stem-replicate-ver">"Replicate Model Version (cjwbw/demucs · htdemucs_6s)"</label>
                                                        <input
                                                            id="stem-replicate-ver"
                                                            class="input"
                                                            type="text"
                                                            prop:value=move || state.settings.get().stems.replicate_version
                                                            on:input=move |ev| {
                                                                let v = event_target_value(&ev);
                                                                state.update_stem_config(|c| c.replicate_version = v);
                                                            }
                                                        />
                                                    </div>
                                                }.into_any(),
                                                _ => view! {
                                                    <div>
                                                        <label class="field-label" for="stem-custom-url">"Custom Demucs HTTP Endpoint (POST multipart file)"</label>
                                                        <input
                                                            id="stem-custom-url"
                                                            class="input"
                                                            type="text"
                                                            prop:value=move || state.settings.get().stems.custom_endpoint_url
                                                            on:input=move |ev| {
                                                                let v = event_target_value(&ev);
                                                                state.update_stem_config(|c| c.custom_endpoint_url = v);
                                                            }
                                                        />
                                                    </div>
                                                }.into_any(),
                                            }}

                                            <div style="display:flex; justify-content:space-between; align-items:center; gap:8px; flex-wrap:wrap;">
                                                <button
                                                    class=move || if state.settings.get().stems.persist_key_local { "btn btn-sm active" } else { "btn btn-sm" }
                                                    on:click=move |_| state.update_stem_config(|c| c.persist_key_local = !c.persist_key_local)
                                                >
                                                    {move || if state.settings.get().stems.persist_key_local { "KEY: LOCAL" } else { "KEY: SESSION ONLY" }}
                                                </button>
                                                <span class="muted-note">"Uses CORS Proxy URL from the BYOK AI panel on the right."</span>
                                                <button
                                                    id="btn-run-neural-stems"
                                                    class="btn btn-sm btn-primary"
                                                    disabled=move || state.stem_busy.get()
                                                    on:click=move |_| state.run_cloud_neural_stems()
                                                >
                                                    {move || if state.stem_busy.get() { "SEPARATING..." } else { "✦ SEPARATE VIA NEURAL API" }}
                                                </button>
                                            </div>
                                        </div>
                                    }.into_any()
                                } else {
                                    view! { <span></span> }.into_any()
                                }}

                                {move || state.stem_status.get().map(|(ok, msg)| view! {
                                    <div id="stem-status-banner" class=if ok { "alert-banner ok" } else { "alert-banner error" } role="alert">
                                        {msg}
                                    </div>
                                })}
                            </div>
                        }.into_any()
                    } else {
                        view! {
                            <div class="muted-note">
                                "Stem separator bypassed at 0 ms DSP cost. Toggle STEMS: ON to auto-separate Guitar / Bass / Drums / Vocal stems."
                            </div>
                        }.into_any()
                    }}
                </div>

                // Now / Next Chord Display + Key / BPM / Play-Along Match
                <div class="song-now-next">
                    <div class="chord-hero-card">
                        <div style="display:flex; justify-content:space-between; align-items:center; gap:8px;">
                            <span class="tel-label">"CURRENT CHORD"</span>
                            {move || {
                                let sn = state.song_snap.get();
                                if sn.guitar_matches_chord {
                                    view! { <span class="quad-badge locked"><span>"GUITAR MATCH!"</span></span> }.into_any()
                                } else {
                                    let label = sn.analysis.as_ref()
                                        .and_then(|a| sn.active_seg_idx.and_then(|i| a.segments.get(i)))
                                        .and_then(|s| s.capo_shape_label.clone())
                                        .unwrap_or_else(|| "READY".into());
                                    view! { <span class="quad-badge"><span>{label}</span></span> }.into_any()
                                }
                            }}
                        </div>
                        <div class="chord-hero-symbol">
                            {move || {
                                let sn = state.song_snap.get();
                                sn.analysis.as_ref()
                                    .and_then(|a| sn.active_seg_idx.and_then(|i| a.segments.get(i)))
                                    .map(|s| s.label.clone())
                                    .unwrap_or_else(|| "--".into())
                            }}
                        </div>
                        <div class="tel-sub">
                            {move || {
                                let sn = state.song_snap.get();
                                if let Some(ref a) = sn.analysis {
                                    format!("KEY: {} · {} BPM · {} CHORDS", a.key_label, a.bpm, a.segments.len())
                                } else {
                                    "Load a song, capture tab audio, or click ▸ DEMO BACKING TRACK".into()
                                }
                            }}
                        </div>
                    </div>

                    <div class="chord-hero-card">
                        <span class="tel-label">"UPCOMING CHORD"</span>
                        <div class="chord-next-symbol">
                            {move || {
                                let sn = state.song_snap.get();
                                sn.analysis.as_ref()
                                    .and_then(|a| sn.active_seg_idx.and_then(|i| a.segments.get(i + 1)))
                                    .map(|s| s.label.clone())
                                    .unwrap_or_else(|| "--".into())
                            }}
                        </div>
                        <div class="tel-sub">
                            {move || {
                                let sn = state.song_snap.get();
                                sn.analysis.as_ref()
                                    .and_then(|a| a.strumming_pattern.clone())
                                    .map(|p| format!("STRUM: {}", p))
                                    .unwrap_or_else(|| "Voice-led on fretboard above".into())
                            }}
                        </div>
                    </div>
                </div>

                // Optional AI Guitar Tips Banner
                {move || state.song_snap.get().analysis.and_then(|a| a.guitar_tips).map(|tips| view! {
                    <div class="alert-banner info">{format!("AI GUITAR TIPS: {}", tips)}</div>
                })}

                // Chord Click Audition & Loop Toolbar
                <div class="stem-audition-bar">
                    <div class="stage-toolbar-group">
                        <span class="tel-label" style="margin-right:4px;">"CHORD CLICK:"</span>
                        {ChordAuditionMode::ALL.into_iter().map(|mode| {
                            let id = match mode {
                                ChordAuditionMode::IsolatedGuitar => "btn-audition-guitar",
                                ChordAuditionMode::SynthChord => "btn-audition-synth",
                                ChordAuditionMode::Both => "btn-audition-both",
                            };
                            view! {
                                <button
                                    id=id
                                    class=move || if state.settings.get().stems.audition_mode == mode { "btn btn-sm active" } else { "btn btn-sm" }
                                    on:click=move |_| state.update_stem_config(|c| c.audition_mode = mode)
                                >
                                    {mode.label()}
                                </button>
                            }
                        }).collect_view()}
                        <button
                            id="btn-loop-chord"
                            class=move || if state.song_snap.get().loop_chord_on { "btn btn-sm btn-secondary active" } else { "btn btn-sm" }
                            on:click=move |_| state.toggle_loop_chord()
                        >
                            {move || {
                                let sn = state.song_snap.get();
                                if sn.loop_chord_on {
                                    let ch = sn.looped_seg_idx
                                        .and_then(|i| sn.analysis.as_ref().and_then(|a| a.segments.get(i)))
                                        .map(|s| s.label.as_str())
                                        .unwrap_or("?");
                                    format!("⟳ LOOP CHORD: ON [{}]", ch)
                                } else {
                                    "⟳ LOOP CHORD: OFF".into()
                                }
                            }}
                        </button>
                    </div>
                    <div style="display:flex; gap:8px; align-items:center;">
                        <span class="muted-note"><span class="kbd">"G"</span>" Stem Mode"</span>
                        <span class="muted-note"><span class="kbd">"R"</span>" Loop Chord"</span>
                    </div>
                </div>

                // Interactive Horizontal Quadrilateral Chord Timeline
                <div class="chord-timeline" role="region" aria-label="Detected Song Chord Timeline">
                    {move || {
                        let sn = state.song_snap.get();
                        match sn.analysis {
                            Some(a) if !a.segments.is_empty() => {
                                a.segments.into_iter().enumerate().map(|(idx, seg)| {
                                    let is_active = sn.active_seg_idx == Some(idx);
                                    let is_looped = sn.loop_chord_on && sn.looped_seg_idx == Some(idx);
                                    let dur = (seg.end_sec - seg.start_sec).max(0.5);
                                    let w_px = (dur * 48.0).clamp(80.0, 220.0);
                                    let meta = format!(
                                        "{}–{} · {}",
                                        fmt_time(seg.start_sec),
                                        fmt_time(seg.end_sec),
                                        seg.section.unwrap_or_else(|| format!("{:.0}%", seg.confidence * 100.0))
                                    );
                                    let shape = seg.capo_shape_label.unwrap_or_default();
                                    let cls = match (is_active, is_looped) {
                                        (true, true) => "chord-block active looped",
                                        (true, false) => "chord-block active",
                                        (false, true) => "chord-block looped",
                                        (false, false) => "chord-block",
                                    };
                                    view! {
                                        <button
                                            id=format!("chord-block-{}", idx)
                                            class=cls
                                            style:width=format!("{:.0}px", w_px)
                                            on:click=move |_| state.audition_or_loop_chord(idx)
                                        >
                                            <span class="chord-block-symbol">{seg.label}</span>
                                            <span class="chord-block-meta">{shape}</span>
                                            <span class="chord-block-meta">{meta}</span>
                                        </button>
                                    }
                                }).collect_view().into_any()
                            }
                            _ => view! {
                                <div class="muted-note" style="padding:12px;">
                                    "No chords analyzed yet. Click ▸ DEMO BACKING TRACK, upload an MP3/WAV/OGG/FLAC, or capture a live YouTube/Spotify tab."
                                </div>
                            }.into_any(),
                        }
                    }}
                </div>
            </div>

            // Right Column: BYOK AI Provider Panel (CheaperInference, OpenRouter, Gemini, OpenAI, Custom)
            <div class="panel-box">
                <div class="panel-box-title">
                    <span>"BYOK AI PROVIDER"</span>
                    <span class="muted-note">{move || format!("REQS: {}", state.ai_requests_count.get())}</span>
                </div>

                <div>
                    <label class="field-label" for="ai-provider-select">"Provider Preset"</label>
                    <select
                        id="ai-provider-select"
                        class="select"
                        prop:value=move || format!("{:?}", state.settings.get().ai.provider)
                        on:change=move |ev| {
                            let val = event_target_value(&ev);
                            if let Some(preset) = AiProviderPreset::ALL.into_iter().find(|p| format!("{:?}", p) == val) {
                                state.update_ai_config(|ai| {
                                    ai.provider = preset;
                                    ai.model = preset.default_model().into();
                                    ai.base_url_override.clear();
                                });
                                state.ai_models.set(Vec::new());
                            }
                        }
                    >
                        {AiProviderPreset::ALL.into_iter().map(|p| view! {
                            <option value=format!("{:?}", p)>{p.label()}</option>
                        }).collect_view()}
                    </select>
                </div>

                <div>
                    <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:4px;">
                        <label class="field-label" for="ai-api-key" style="margin:0;">"API Key (Never committed or shared)"</label>
                        <button
                            class="btn btn-sm"
                            on:click=move |_| state.set_api_key(String::new())
                        >"CLEAR"</button>
                    </div>
                    <input
                        id="ai-api-key"
                        class="input"
                        type="password"
                        autocomplete="off"
                        placeholder="ci_live_... / sk-or-... / AIza..."
                        prop:value=move || state.api_key.get()
                        on:input=move |ev| state.set_api_key(event_target_value(&ev))
                    />
                    <div style="display:flex; justify-content:space-between; align-items:center; margin-top:6px;">
                        <span class="muted-note">
                            {move || if state.settings.get().ai.persist_key_local {
                                "Stored in localStorage (this browser)"
                            } else {
                                "Stored in sessionStorage (clears on tab close)"
                            }}
                        </span>
                        <button
                            class=move || if state.settings.get().ai.persist_key_local { "btn btn-sm active" } else { "btn btn-sm" }
                            on:click=move |_| state.update_ai_config(|ai| ai.persist_key_local = !ai.persist_key_local)
                        >
                            {move || if state.settings.get().ai.persist_key_local { "LOCAL: ON" } else { "SESSION ONLY" }}
                        </button>
                    </div>
                </div>

                <div>
                    <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:4px;">
                        <label class="field-label" for="ai-model-input" style="margin:0;">"Model ID"</label>
                        <button
                            id="btn-ai-fetch-models"
                            class="btn btn-sm"
                            disabled=move || state.ai_busy.get()
                            on:click=move |_| state.fetch_ai_models()
                        >"↻ FETCH MODELS"</button>
                    </div>
                    <input
                        id="ai-model-input"
                        class="input"
                        type="text"
                        list="ai-models-datalist"
                        prop:value=move || state.settings.get().ai.model
                        on:input=move |ev| {
                            let v = event_target_value(&ev);
                            state.update_ai_config(|ai| ai.model = v);
                        }
                    />
                    <datalist id="ai-models-datalist">
                        {move || state.ai_models.get().into_iter().map(|m| view! {
                            <option value=m></option>
                        }).collect_view()}
                    </datalist>
                </div>

                <div>
                    <span class="field-label">"AI Analysis Mode"</span>
                    <div class="chip-row">
                        {[AiAnalysisMode::ChromaTextRefine, AiAnalysisMode::AudioPlusChroma].into_iter().map(|mode| view! {
                            <button
                                class=move || if state.settings.get().ai.analysis_mode == mode { "btn btn-sm btn-secondary active" } else { "btn btn-sm" }
                                on:click=move |_| state.update_ai_config(|ai| ai.analysis_mode = mode)
                            >
                                {mode.label()}
                            </button>
                        }).collect_view()}
                    </div>
                    <div class="muted-note" style="margin-top:4px;">
                        {move || {
                            let st = state.settings.get().stems;
                            if st.enabled && st.analyze_from_guitar_stem {
                                "CHROMA → TEXT AI works with any LLM; AUDIO + CHROMA sends a 16kHz isolated guitar-stem WAV clip (vocals/bass/drums separated) to audio-capable models."
                            } else {
                                "CHROMA → TEXT AI works with any LLM; AUDIO + CHROMA sends a 16kHz full-mix WAV clip to audio-capable models (e.g. gemini-2.5-flash)."
                            }
                        }}
                    </div>
                </div>

                <div>
                    <label class="field-label" for="ai-base-url">"Base URL Override (optional)"</label>
                    <input
                        id="ai-base-url"
                        class="input"
                        type="text"
                        placeholder=move || state.settings.get().ai.provider.default_base_url()
                        prop:value=move || state.settings.get().ai.base_url_override
                        on:input=move |ev| {
                            let v = event_target_value(&ev);
                            state.update_ai_config(|ai| ai.base_url_override = v);
                        }
                    />
                </div>

                <div>
                    <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:4px;">
                        <label class="field-label" for="ai-cors-proxy" style="margin:0;">"CORS Proxy URL (optional)"</label>
                        <button
                            id="btn-toggle-proxy-guide"
                            class="btn btn-sm"
                            on:click=move |_| show_proxy_guide.update(|o| *o = !*o)
                        >
                            {move || if show_proxy_guide.get() { "HIDE GUIDE" } else { "PROXY GUIDE" }}
                        </button>
                    </div>
                    <input
                        id="ai-cors-proxy"
                        class="input"
                        type="text"
                        placeholder="https://fretgrid-cors-proxy.<you>.workers.dev/?url="
                        prop:value=move || state.settings.get().ai.cors_proxy_url
                        on:input=move |ev| {
                            let v = event_target_value(&ev);
                            state.update_ai_config(|ai| ai.cors_proxy_url = v);
                        }
                    />
                    {move || if state.settings.get().ai.provider.needs_cors_proxy_hint() && state.settings.get().ai.cors_proxy_url.trim().is_empty() {
                        view! {
                            <div class="muted-note" style="margin-top:4px; color:var(--warn);">
                                "Note: CheaperInference POST endpoints omit browser CORS headers. Use workers/cors-proxy.js or switch to OpenRouter / Gemini Direct."
                            </div>
                        }.into_any()
                    } else {
                        view! { <div></div> }.into_any()
                    }}
                </div>

                {move || if show_proxy_guide.get() {
                    view! {
                        <pre class="proxy-code">{"# 1-minute free Cloudflare Worker (workers/cors-proxy.js)\nnpm i -g wrangler\nwrangler deploy workers/cors-proxy.js \\\n  --name fretgrid-cors-proxy \\\n  --compatibility-date 2025-01-01\n# Allowlists CheaperInference, OpenAI, OpenRouter, Gemini, Anthropic & Replicate\n# Paste into CORS Proxy URL:\nhttps://fretgrid-cors-proxy.<sub >.workers.dev/?url="}</pre>
                    }.into_any()
                } else {
                    view! { <div></div> }.into_any()
                }}

                <div style="display:flex; gap:8px; flex-wrap:wrap;">
                    <button
                        id="btn-ai-refine"
                        class="btn btn-primary"
                        disabled=move || state.ai_busy.get()
                        on:click=move |_| state.refine_song_ai()
                    >
                        {move || if state.ai_busy.get() { "ANALYZING..." } else { "✦ REFINE WITH AI" }}
                    </button>
                    <button
                        id="btn-ai-live-assist"
                        class=move || if state.settings.get().ai.live_assist_enabled { "btn btn-secondary active" } else { "btn" }
                        on:click=move |_| state.update_ai_config(|ai| ai.live_assist_enabled = !ai.live_assist_enabled)
                    >
                        {move || if state.settings.get().ai.live_assist_enabled { "LIVE AI: ON (12s)" } else { "LIVE AI: OFF" }}
                    </button>
                </div>

                {move || state.ai_status.get().map(|(ok, msg)| view! {
                    <div class=if ok { "alert-banner ok" } else { "alert-banner error" } role="alert">
                        {msg}
                    </div>
                })}
            </div>
        </div>
    }
}
