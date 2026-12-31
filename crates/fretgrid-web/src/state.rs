use std::cell::RefCell;

use fretgrid_core::chords::chord_voicings;
use fretgrid_core::song_ai::encode_wav_16k_bytes;
use fretgrid_core::tabs::builtin_exercises;
use fretgrid_core::{
    analyze_song_pcm, encode_wav_16k_base64, generate_demo_song_pcm, AiConfig, AppSettings,
    AudioTelemetry, CagedShape, ChordQuality, DemoStreamer, DspConfig, DspEngine, EarDrillKind,
    EarDrillState, FeedbackKind, LiveSongAnalyzer, PitchClass, PracticeDrillKind, PracticeTarget,
    PracticeTrainer, ScaleKind, SongAnalysis, TabExercise, TabPlaybackMode, TabPlayerState,
    TriadQuality, TriadSet, UserProgress,
};
use leptos::prelude::*;

use crate::audio::{AudioInputDevice, AudioManager};
use crate::storage::{
    load_api_key, load_progress, load_settings, save_api_key, save_progress, save_settings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WorkspaceTab {
    #[default]
    Explorer,
    Trainer,
    TabPlayer,
    EarDrills,
    Settings,
    SongAi,
}

impl WorkspaceTab {
    pub const ALL: [(WorkspaceTab, &'static str); 6] = [
        (WorkspaceTab::Explorer, "01 EXPLORER"),
        (WorkspaceTab::Trainer, "02 TRAINER"),
        (WorkspaceTab::TabPlayer, "03 TAB PLAYER"),
        (WorkspaceTab::EarDrills, "04 EAR DRILLS"),
        (WorkspaceTab::Settings, "05 SETTINGS"),
        (WorkspaceTab::SongAi, "06 SONG AI"),
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SongSourceMode {
    #[default]
    None,
    File,
    TabAudio,
    RoomMic,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SongSnapshot {
    pub source_mode: SongSourceMode,
    pub analysis: Option<SongAnalysis>,
    pub current_sec: f32,
    pub duration_sec: f32,
    pub playing: bool,
    pub speed: f32,
    pub capo: u8,
    pub loop_a: Option<f32>,
    pub loop_b: Option<f32>,
    pub active_seg_idx: Option<usize>,
    pub guitar_matches_chord: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExplorerMode {
    #[default]
    Scales,
    Chords,
    Triads,
    FreePlay,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct HudSnapshot {
    pub rms_db: f32,
    pub gate_open: bool,
    pub note_label: String,
    pub freq_hz: f32,
    pub cents: f32,
    pub has_pitch: bool,
    pub nearest_string_label: String,
    pub chord_label: String,
    pub chord_conf: f32,
    pub has_chord: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrainerSnapshot {
    pub drill: PracticeDrillKind,
    pub active: bool,
    pub target_label: String,
    pub target_sub: String,
    pub hold_progress: f32,
    pub streak: u32,
    pub best_streak: u32,
    pub hits: u32,
    pub attempts: u32,
    pub accuracy_pct: f32,
    pub avg_latency_ms: f32,
    pub feedback: FeedbackKind,
}

impl Default for TrainerSnapshot {
    fn default() -> Self {
        Self {
            drill: PracticeDrillKind::ChordFluency,
            active: true,
            target_label: "Em".into(),
            target_sub: "Strum the target chord cleanly".into(),
            hold_progress: 0.0,
            streak: 0,
            best_streak: 0,
            hits: 0,
            attempts: 0,
            accuracy_pct: 0.0,
            avg_latency_ms: 0.0,
            feedback: FeedbackKind::Idle,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TabSnapshot {
    pub exercise: TabExercise,
    pub mode: TabPlaybackMode,
    pub playing: bool,
    pub step_idx: usize,
    pub bpm: u16,
    pub speed_mult: f32,
    pub metronome_on: bool,
    pub loop_range: Option<(usize, usize)>,
    pub hold_progress: f32,
    pub last_grade: FeedbackKind,
    pub hits: u32,
    pub misses: u32,
    pub completed: bool,
}

impl Default for TabSnapshot {
    fn default() -> Self {
        let ex = builtin_exercises().into_iter().next().unwrap();
        let bpm = ex.bpm;
        Self {
            exercise: ex,
            mode: TabPlaybackMode::WaitForNote,
            playing: false,
            step_idx: 0,
            bpm,
            speed_mult: 1.0,
            metronome_on: true,
            loop_range: None,
            hold_progress: 0.0,
            last_grade: FeedbackKind::Idle,
            hits: 0,
            misses: 0,
            completed: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarSnapshot {
    pub kind: EarDrillKind,
    pub prompt_text: String,
    pub options: Vec<String>,
    pub answered: Option<bool>,
    pub explanation: String,
    pub hits: u32,
    pub attempts: u32,
    pub streak: u32,
    pub hold_progress: f32,
    pub target_string: usize,
    pub target_fret: u8,
}

impl Default for EarSnapshot {
    fn default() -> Self {
        Self {
            kind: EarDrillKind::FindNoteOnString,
            prompt_text: String::new(),
            options: Vec::new(),
            answered: None,
            explanation: String::new(),
            hits: 0,
            attempts: 0,
            streak: 0,
            hold_progress: 0.0,
            target_string: 0,
            target_fret: 0,
        }
    }
}

/// `!Send` audio/DSP/trainer runtime kept strictly on the WASM main thread via `thread_local!`.
pub struct RuntimeEngine {
    pub audio: AudioManager,
    pub dsp: DspEngine,
    pub demo: DemoStreamer,
    pub telemetry: AudioTelemetry,
    pub trainer: PracticeTrainer,
    pub tab_player: TabPlayerState,
    pub ear: EarDrillState,
    pub hover_pos: Option<(usize, u8)>,
    pub last_ts_ms: f64,
    pub frame_count: u64,

    // Song AI state
    pub live_song: LiveSongAnalyzer,
    pub song_analysis: Option<SongAnalysis>,
    pub song_pcm_mono: Vec<f32>,
    pub song_pcm_sr: f32,
    pub song_source_mode: SongSourceMode,
    pub song_capo: u8,
    pub song_speed: f32,
    pub song_loop_a: Option<f32>,
    pub song_loop_b: Option<f32>,
    pub live_ai_timer: f32,
}

impl RuntimeEngine {
    pub fn new(settings: &AppSettings) -> Self {
        let first_ex = builtin_exercises().into_iter().next().unwrap();
        let dsp = DspEngine::new(DspConfig {
            sample_rate: 48_000.0,
            input_gain_db: settings.input_gain_db,
            noise_gate_db: settings.noise_gate_db,
            a4_hz: settings.a4_hz,
        });
        let demo = DemoStreamer::new(settings.demo_pattern, 48_000.0, settings.a4_hz);
        let mut trainer = PracticeTrainer::new(0x1337_BEEF);
        trainer.tolerance = settings.tolerance;
        let ear = EarDrillState::new(0xABCD_1234);
        Self {
            audio: AudioManager::new(),
            dsp,
            demo,
            telemetry: AudioTelemetry::default(),
            trainer,
            tab_player: TabPlayerState::new(first_ex),
            ear,
            hover_pos: None,
            last_ts_ms: 0.0,
            frame_count: 0,
            live_song: LiveSongAnalyzer::new(),
            song_analysis: None,
            song_pcm_mono: Vec::new(),
            song_pcm_sr: 48_000.0,
            song_source_mode: SongSourceMode::None,
            song_capo: 0,
            song_speed: 1.0,
            song_loop_a: None,
            song_loop_b: None,
            live_ai_timer: 0.0,
        }
    }

    pub fn song_snapshot(&self) -> SongSnapshot {
        let (current_sec, duration_sec, playing) = match self.song_source_mode {
            SongSourceMode::File => {
                let dur = self
                    .audio
                    .song_duration()
                    .max(self.song_analysis.as_ref().map(|a| a.duration_sec).unwrap_or(0.0));
                (
                    self.audio.song_current_time(),
                    dur,
                    self.audio.song_is_playing(),
                )
            }
            SongSourceMode::TabAudio | SongSourceMode::RoomMic => (
                self.live_song.elapsed_sec,
                self.live_song.elapsed_sec.max(1.0),
                true,
            ),
            SongSourceMode::None => (0.0, 0.0, false),
        };
        let active_seg_idx = match self.song_source_mode {
            SongSourceMode::File => self
                .song_analysis
                .as_ref()
                .and_then(|a| a.segment_index_at(current_sec)),
            SongSourceMode::TabAudio | SongSourceMode::RoomMic => self
                .song_analysis
                .as_ref()
                .and_then(|a| a.segments.len().checked_sub(1)),
            SongSourceMode::None => None,
        };
        let guitar_matches_chord = match (
            self.song_analysis
                .as_ref()
                .and_then(|a| active_seg_idx.and_then(|i| a.segments.get(i))),
            self.telemetry.chord.as_ref(),
        ) {
            (Some(seg), Some(ch)) => {
                ch.root == seg.root && ch.quality.core_intervals() == seg.quality.core_intervals()
            }
            _ => false,
        };
        SongSnapshot {
            source_mode: self.song_source_mode,
            analysis: self.song_analysis.clone(),
            current_sec,
            duration_sec,
            playing,
            speed: self.song_speed,
            capo: self.song_capo,
            loop_a: self.song_loop_a,
            loop_b: self.song_loop_b,
            active_seg_idx,
            guitar_matches_chord,
        }
    }

    pub fn trainer_snapshot(&self) -> TrainerSnapshot {
        let (target_label, target_sub) = match &self.trainer.target {
            PracticeTarget::Chord { root, quality, label } => {
                let tones = quality
                    .intervals()
                    .iter()
                    .map(|&iv| root.transpose(iv as i32).name_sharp())
                    .collect::<Vec<_>>()
                    .join("–");
                (label.clone(), format!("{} · Tones: {}", quality.display_name(), tones))
            }
            PracticeTarget::Note { label, string_hint, fret_hint, .. } => (
                label.clone(),
                format!(
                    "Target hint: String {} · Fret {}",
                    fretgrid_core::Tuning::string_number(*string_hint),
                    fret_hint
                ),
            ),
        };
        TrainerSnapshot {
            drill: self.trainer.drill,
            active: self.trainer.active,
            target_label,
            target_sub,
            hold_progress: self.trainer.hold_progress(),
            streak: self.trainer.streak,
            best_streak: self.trainer.best_streak,
            hits: self.trainer.hits,
            attempts: self.trainer.attempts,
            accuracy_pct: self.trainer.accuracy_pct(),
            avg_latency_ms: self.trainer.avg_latency_ms(),
            feedback: self.trainer.feedback,
        }
    }

    pub fn tab_snapshot(&self, settings: &AppSettings) -> TabSnapshot {
        TabSnapshot {
            exercise: self.tab_player.exercise.clone(),
            mode: self.tab_player.mode,
            playing: self.tab_player.playing,
            step_idx: self.tab_player.step_idx,
            bpm: self.tab_player.bpm,
            speed_mult: self.tab_player.speed_mult,
            metronome_on: self.tab_player.metronome_on,
            loop_range: self.tab_player.loop_range,
            hold_progress: (self.tab_player.hold_ms / settings.tolerance.hold_ms()).clamp(0.0, 1.0),
            last_grade: self.tab_player.last_grade,
            hits: self.tab_player.hits,
            misses: self.tab_player.misses,
            completed: self.tab_player.completed,
        }
    }

    pub fn ear_snapshot(&self, settings: &AppSettings) -> EarSnapshot {
        EarSnapshot {
            kind: self.ear.kind,
            prompt_text: self.ear.prompt_text.clone(),
            options: self.ear.options.clone(),
            answered: self.ear.answered,
            explanation: self.ear.explanation.clone(),
            hits: self.ear.hits,
            attempts: self.ear.attempts,
            streak: self.ear.streak,
            hold_progress: (self.ear.hold_ms / settings.tolerance.hold_ms()).clamp(0.0, 1.0),
            target_string: self.ear.target_string,
            target_fret: self.ear.target_fret,
        }
    }

    pub fn hud_snapshot(&self, settings: &AppSettings) -> HudSnapshot {
        let tuning = settings.tuning.tuning();
        let (has_pitch, note_label, freq_hz, cents, nearest_string_label) =
            if let Some(ref p) = self.telemetry.pitch {
                (
                    true,
                    p.note_label.clone(),
                    p.freq_hz,
                    p.cents,
                    format!(
                        "S{} {}",
                        fretgrid_core::Tuning::string_number(p.nearest_string),
                        tuning.string_label(p.nearest_string)
                    ),
                )
            } else {
                (false, "--".into(), 0.0, 0.0, "--".into())
            };
        let (has_chord, chord_label, chord_conf) = if let Some(ref c) = self.telemetry.chord {
            (true, c.label.clone(), c.confidence * 100.0)
        } else {
            (false, "--".into(), 0.0)
        };
        HudSnapshot {
            rms_db: self.telemetry.rms_db,
            gate_open: self.telemetry.gate_open,
            note_label,
            freq_hz,
            cents,
            has_pitch,
            nearest_string_label,
            chord_label,
            chord_conf,
            has_chord,
        }
    }
}

thread_local! {
    pub static RUNTIME: RefCell<RuntimeEngine> = RefCell::new(RuntimeEngine::new(&load_settings()));
}

#[derive(Clone, Copy)]
pub struct AppState {
    pub settings: RwSignal<AppSettings>,
    pub progress: RwSignal<UserProgress>,
    pub active_tab: RwSignal<WorkspaceTab>,
    pub stage_fullscreen: RwSignal<bool>,
    pub listening: RwSignal<bool>,
    pub demo_active: RwSignal<bool>,
    pub audio_error: RwSignal<Option<String>>,
    pub devices: RwSignal<Vec<AudioInputDevice>>,

    // Explorer controls
    pub explorer_mode: RwSignal<ExplorerMode>,
    pub root_pc: RwSignal<PitchClass>,
    pub scale_kind: RwSignal<ScaleKind>,
    pub caged_shape: RwSignal<CagedShape>,
    pub chord_quality: RwSignal<ChordQuality>,
    pub chord_voicing_idx: RwSignal<usize>,
    pub triad_set: RwSignal<TriadSet>,
    pub triad_quality: RwSignal<TriadQuality>,

    // Live UI telemetry snapshots (~15Hz)
    pub hud: RwSignal<HudSnapshot>,
    pub trainer_snap: RwSignal<TrainerSnapshot>,
    pub tab_snap: RwSignal<TabSnapshot>,
    pub ear_snap: RwSignal<EarSnapshot>,
    pub song_snap: RwSignal<SongSnapshot>,

    // BYOK AI Provider state (API key kept separate from AppSettings)
    pub api_key: RwSignal<String>,
    pub ai_models: RwSignal<Vec<String>>,
    pub ai_busy: RwSignal<bool>,
    pub ai_status: RwSignal<Option<(bool, String)>>,
    pub ai_requests_count: RwSignal<u32>,
}

impl AppState {
    pub fn init() -> Self {
        let loaded_settings = load_settings();
        crate::storage::apply_theme(loaded_settings.theme, loaded_settings.accent);
        let loaded_progress = load_progress();
        let loaded_key = load_api_key(loaded_settings.ai.persist_key_local);

        let state = Self {
            settings: RwSignal::new(loaded_settings.clone()),
            progress: RwSignal::new(loaded_progress),
            active_tab: RwSignal::new(WorkspaceTab::Explorer),
            stage_fullscreen: RwSignal::new(false),
            listening: RwSignal::new(false),
            demo_active: RwSignal::new(false),
            audio_error: RwSignal::new(None),
            devices: RwSignal::new(Vec::new()),
            explorer_mode: RwSignal::new(ExplorerMode::Scales),
            root_pc: RwSignal::new(PitchClass::A),
            scale_kind: RwSignal::new(ScaleKind::MinorPentatonic),
            caged_shape: RwSignal::new(CagedShape::All),
            chord_quality: RwSignal::new(ChordQuality::Minor),
            chord_voicing_idx: RwSignal::new(0),
            triad_set: RwSignal::new(TriadSet::Strings321),
            triad_quality: RwSignal::new(TriadQuality::Major),
            hud: RwSignal::new(HudSnapshot::default()),
            trainer_snap: RwSignal::new(TrainerSnapshot::default()),
            tab_snap: RwSignal::new(TabSnapshot::default()),
            ear_snap: RwSignal::new(EarSnapshot::default()),
            song_snap: RwSignal::new(SongSnapshot::default()),
            api_key: RwSignal::new(loaded_key),
            ai_models: RwSignal::new(Vec::new()),
            ai_busy: RwSignal::new(false),
            ai_status: RwSignal::new(None),
            ai_requests_count: RwSignal::new(0),
        };

        RUNTIME.with(|rt| {
            let r = rt.borrow();
            state.trainer_snap.set(r.trainer_snapshot());
            state.tab_snap.set(r.tab_snapshot(&loaded_settings));
            state.ear_snap.set(r.ear_snapshot(&loaded_settings));
        });
        state
    }

    pub fn update_settings(&self, f: impl FnOnce(&mut AppSettings)) {
        self.settings.update(|s| {
            f(s);
            save_settings(s);
            RUNTIME.with(|rt| {
                let mut r = rt.borrow_mut();
                r.dsp.config.input_gain_db = s.input_gain_db;
                r.dsp.config.noise_gate_db = s.noise_gate_db;
                r.dsp.config.a4_hz = s.a4_hz;
                r.demo.set_pattern(s.demo_pattern);
                r.demo.set_a4(s.a4_hz);
                r.trainer.tolerance = s.tolerance;
                r.audio
                    .apply_routing(s.channel_mode, s.input_gain_db, s.di_monitor);
            });
        });
    }

    pub fn update_progress(&self, f: impl FnOnce(&mut UserProgress)) {
        self.progress.update(|p| {
            f(p);
            save_progress(p);
        });
    }

    pub fn toggle_theme(&self) {
        self.update_settings(|s| {
            s.theme = s.theme.toggle();
        });
    }

    pub fn toggle_demo(&self) {
        let next = !self.demo_active.get_untracked();
        if next && self.listening.get_untracked() {
            RUNTIME.with(|rt| rt.borrow_mut().audio.stop_input());
            self.listening.set(false);
        }
        self.demo_active.set(next);
        self.audio_error.set(None);
        RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            r.dsp.reset_smoothing();
            let s = self.settings.get_untracked();
            r.demo.set_pattern(s.demo_pattern);
        });
    }

    pub fn toggle_listen(&self) {
        if self.listening.get_untracked() {
            RUNTIME.with(|rt| rt.borrow_mut().audio.stop_input());
            self.listening.set(false);
            return;
        }
        let state = *self;
        let settings = self.settings.get_untracked();
        wasm_bindgen_futures::spawn_local(async move {
            match crate::audio::request_guitar_stream(settings.device_id.as_deref()).await {
                Ok(stream) => {
                    let attach_res = RUNTIME.with(|rt| {
                        let mut r = rt.borrow_mut();
                        let res = r.audio.attach_stream(
                            stream,
                            settings.channel_mode,
                            settings.input_gain_db,
                            settings.di_monitor,
                        );
                        if let Ok(sr) = res {
                            r.dsp.config.sample_rate = sr;
                            r.dsp.reset_smoothing();
                        }
                        res
                    });
                    match attach_res {
                        Ok(_) => {
                            state.demo_active.set(false);
                            state.listening.set(true);
                            state.audio_error.set(None);
                            let list = crate::audio::list_audio_inputs().await;
                            state.devices.set(list);
                        }
                        Err(err) => state.audio_error.set(Some(err)),
                    }
                }
                Err(err) => state.audio_error.set(Some(err)),
            }
        });
    }

    pub fn refresh_devices(&self) {
        let state = *self;
        wasm_bindgen_futures::spawn_local(async move {
            let list = crate::audio::list_audio_inputs().await;
            state.devices.set(list);
        });
    }

    pub fn pluck_fret(&self, string_idx: usize, fret: u8) {
        let s = self.settings.get_untracked();
        let tuning = s.tuning.tuning();
        let midi = tuning.midi_at(string_idx, fret);
        let hz = fretgrid_core::theory::midi_to_freq(midi as f32, s.a4_hz);
        RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            let sr = r.audio.current_sample_rate();
            let pcm = fretgrid_core::Synth::pluck_note(hz, 1.35, sr, 0.85, 0.65);
            r.audio.play_pcm(&pcm, sr);
            r.dsp.excite_string(string_idx, fret, &tuning, 0.95);
        });
    }

    pub fn strum_current_chord(&self) {
        let s = self.settings.get_untracked();
        let tuning = s.tuning.tuning();
        let vs = chord_voicings(
            self.root_pc.get_untracked(),
            self.chord_quality.get_untracked(),
            s.tuning,
        );
        if vs.is_empty() {
            return;
        }
        let v = &vs[self.chord_voicing_idx.get_untracked() % vs.len()];
        RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            let sr = r.audio.current_sample_rate();
            let pcm = fretgrid_core::Synth::strum_chord(v.frets, &tuning, s.a4_hz, 1.8, sr, 22.0);
            r.audio.play_pcm(&pcm, sr);
            for (st, fret) in v.frets.iter().enumerate() {
                if let Some(f) = fret {
                    r.dsp.excite_string(st, *f, &tuning, 0.85);
                }
            }
        });
    }

    pub fn play_current_scale(&self) {
        let s = self.settings.get_untracked();
        let root = self.root_pc.get_untracked();
        let scale = self.scale_kind.get_untracked();
        let base_midi = 48 + root.index() as u8;
        let mut freqs: Vec<f32> = scale
            .intervals()
            .iter()
            .map(|&iv| fretgrid_core::theory::midi_to_freq((base_midi + iv) as f32, s.a4_hz))
            .collect();
        freqs.push(fretgrid_core::theory::midi_to_freq((base_midi + 12) as f32, s.a4_hz));
        RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            let sr = r.audio.current_sample_rate();
            let pcm = fretgrid_core::Synth::play_sequence(&freqs, 0.24, 0.55, sr);
            r.audio.play_pcm(&pcm, sr);
        });
    }

    pub fn play_tab_step(&self, step: &fretgrid_core::TabStep) {
        let s = self.settings.get_untracked();
        let tuning = s.tuning.tuning();
        RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            let sr = r.audio.current_sample_rate();
            let pcm = fretgrid_core::Synth::strum_chord(step.notes, &tuning, s.a4_hz, 0.9, sr, 16.0);
            r.audio.play_pcm(&pcm, sr);
            for (st, fret) in step.notes.iter().enumerate() {
                if let Some(f) = fret {
                    r.dsp.excite_string(st, *f, &tuning, 0.85);
                }
            }
        });
    }

    pub fn play_ear_prompt(&self) {
        let s = self.settings.get_untracked();
        let tuning = s.tuning.tuning();
        RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            let sr = r.audio.current_sample_rate();
            let freqs = r.ear.prompt_audio_freqs(&tuning, s.a4_hz);
            let pcm = match r.ear.kind {
                EarDrillKind::FindNoteOnString => {
                    if let Some(&hz) = freqs.first() {
                        fretgrid_core::Synth::pluck_note(hz, 1.3, sr, 0.85, 0.65)
                    } else {
                        Vec::new()
                    }
                }
                EarDrillKind::IdentifyInterval => {
                    fretgrid_core::Synth::play_sequence(&freqs, 0.45, 0.9, sr)
                }
                EarDrillKind::IdentifyChordQuality => {
                    fretgrid_core::Synth::play_sequence(&freqs, 0.025, 1.6, sr)
                }
            };
            r.audio.play_pcm(&pcm, sr);
        });
    }

    pub fn set_api_key(&self, key: String) {
        let persist = self.settings.get_untracked().ai.persist_key_local;
        save_api_key(&key, persist);
        self.api_key.set(key);
    }

    pub fn update_ai_config(&self, f: impl FnOnce(&mut AiConfig)) {
        let mut persist_flag = false;
        self.update_settings(|s| {
            f(&mut s.ai);
            persist_flag = s.ai.persist_key_local;
        });
        let cur_key = self.api_key.get_untracked();
        save_api_key(&cur_key, persist_flag);
    }

    pub fn load_demo_song(&self) {
        let s = self.settings.get_untracked();
        let tuning = s.tuning.tuning();
        let sr = 48_000.0;
        let pcm = generate_demo_song_pcm(sr, s.a4_hz);
        let analysis = analyze_song_pcm(
            "Demo Backing Track (Em–G–D–C)",
            &pcm,
            sr,
            s.a4_hz,
            &tuning,
            0,
        );
        let wav_bytes = encode_wav_16k_bytes(&pcm, sr, 20.0);
        let (snap, err_opt) = RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            r.song_pcm_mono = pcm;
            r.song_pcm_sr = sr;
            r.song_analysis = Some(analysis);
            r.song_source_mode = SongSourceMode::File;
            r.song_capo = 0;
            r.song_loop_a = None;
            r.song_loop_b = None;
            let load_err = r.audio.load_song_wav_bytes(&wav_bytes).err();
            if load_err.is_none() {
                r.audio.set_song_speed(r.song_speed);
                let _ = r.audio.play_song_file();
            }
            (r.song_snapshot(), load_err)
        });
        self.song_snap.set(snap);
        if let Some(err) = err_opt {
            self.ai_status
                .set(Some((false, format!("Demo track analysed locally (audio playback note: {})", err))));
        } else {
            self.ai_status.set(Some((
                true,
                "Loaded & analyzed built-in drums+bass+guitar backing track via local HPSS + Viterbi.".into(),
            )));
        }
    }

    pub fn start_tab_audio_capture(&self) {
        let state = *self;
        wasm_bindgen_futures::spawn_local(async move {
            match crate::audio::request_tab_audio_stream().await {
                Ok(stream) => {
                    let res = RUNTIME.with(|rt| {
                        let mut r = rt.borrow_mut();
                        let ok = r.audio.attach_song_tab_stream(stream);
                        if ok.is_ok() {
                            r.live_song.reset();
                            r.song_analysis = None;
                            r.song_source_mode = SongSourceMode::TabAudio;
                            r.live_ai_timer = 0.0;
                        }
                        (ok, r.song_snapshot())
                    });
                    match res.0 {
                        Ok(_) => {
                            state.song_snap.set(res.1);
                            state.ai_status.set(Some((
                                true,
                                "Capturing live browser tab audio! Play any YouTube/Spotify track.".into(),
                            )));
                        }
                        Err(e) => state.ai_status.set(Some((false, e))),
                    }
                }
                Err(e) => state.ai_status.set(Some((false, e))),
            }
        });
    }

    pub fn set_song_capo(&self, capo: u8) {
        let s = self.settings.get_untracked();
        let tuning = s.tuning.tuning();
        let snap = RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            let c = capo.min(7);
            r.song_capo = c;
            if let Some(ref mut a) = r.song_analysis {
                a.reapply_capo(&tuning, c);
            }
            r.song_snapshot()
        });
        self.song_snap.set(snap);
    }

    pub fn send_song_to_tab_player(&self) {
        let s = self.settings.get_untracked();
        let tab_opt = RUNTIME.with(|rt| {
            let mut r = rt.borrow_mut();
            let ex = r.song_analysis.as_ref()?.to_tab_exercise(s.tuning);
            r.tab_player.load_exercise(ex.clone());
            Some((ex, r.tab_snapshot(&s)))
        });
        if let Some((ex, snap)) = tab_opt {
            self.tab_snap.set(snap);
            self.update_progress(|p| {
                p.custom_exercises.retain(|c| c.id != ex.id);
                p.custom_exercises.push(ex);
            });
            self.active_tab.set(WorkspaceTab::TabPlayer);
        }
    }

    pub fn fetch_ai_models(&self) {
        let state = *self;
        let cfg = self.settings.get_untracked().ai;
        let key = self.api_key.get_untracked();
        state.ai_busy.set(true);
        state.ai_status.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            let res = crate::ai_client::fetch_models(&cfg, &key).await;
            state.ai_busy.set(false);
            match res {
                Ok(models) => {
                    let count = models.len();
                    state.ai_models.set(models);
                    state
                        .ai_status
                        .set(Some((true, format!("Loaded {} models from {}.", count, cfg.provider.label()))));
                }
                Err(err) => state.ai_status.set(Some((false, err))),
            }
        });
    }

    pub fn refine_song_ai(&self) {
        let state = *self;
        let s = self.settings.get_untracked();
        let cfg = s.ai.clone();
        let key = self.api_key.get_untracked();
        let tuning = s.tuning.tuning();

        if key.trim().is_empty() {
            state.ai_status.set(Some((
                false,
                "Enter an API key first (e.g. CheaperInference ci_live_..., OpenRouter, or Gemini key).".into(),
            )));
            return;
        }

        let prep = RUNTIME.with(|rt| {
            let r = rt.borrow();
            let draft = match r.song_source_mode {
                SongSourceMode::TabAudio | SongSourceMode::RoomMic => {
                    let live = r.live_song.snapshot_analysis("Live Stream Capture");
                    if live.segments.is_empty() {
                        None
                    } else {
                        Some(live)
                    }
                }
                _ => r.song_analysis.clone(),
            }?;
            let wav_b64 = if cfg.analysis_mode == fretgrid_core::AiAnalysisMode::AudioPlusChroma {
                match r.song_source_mode {
                    SongSourceMode::TabAudio | SongSourceMode::RoomMic => {
                        let buf = r.live_song.recent_pcm_16k();
                        if buf.len() > 4000 {
                            Some(encode_wav_16k_base64(&buf, 16_000.0, 12.0))
                        } else {
                            None
                        }
                    }
                    _ if !r.song_pcm_mono.is_empty() => Some(encode_wav_16k_base64(
                        &r.song_pcm_mono,
                        r.song_pcm_sr,
                        16.0,
                    )),
                    _ => None,
                }
            } else {
                None
            };
            Some((draft, wav_b64, r.song_capo))
        });

        let Some((draft, wav_b64, capo)) = prep else {
            state.ai_status.set(Some((
                false,
                "Load a song, start Tab Audio/Mic, or click ▸ DEMO BACKING TRACK first.".into(),
            )));
            return;
        };

        state.ai_busy.set(true);
        state.ai_status.set(Some((true, format!("Sending chord analysis to {} ({})...", cfg.provider.label(), cfg.effective_model()))));
        state.ai_requests_count.update(|c| *c += 1);

        wasm_bindgen_futures::spawn_local(async move {
            let res = crate::ai_client::refine_song_with_ai(
                &cfg,
                &key,
                &draft,
                wav_b64.as_deref(),
                &tuning,
                capo,
            )
            .await;
            state.ai_busy.set(false);
            match res {
                Ok(refined) => {
                    let count = refined.segments.len();
                    let snap = RUNTIME.with(|rt| {
                        let mut r = rt.borrow_mut();
                        r.song_analysis = Some(refined);
                        r.song_snapshot()
                    });
                    state.song_snap.set(snap);
                    state.ai_status.set(Some((
                        true,
                        format!(
                            "AI refined {} chord segments via {} ({}).",
                            count,
                            cfg.provider.label(),
                            cfg.effective_model()
                        ),
                    )));
                }
                Err(err) => state.ai_status.set(Some((false, err))),
            }
        });
    }
}
