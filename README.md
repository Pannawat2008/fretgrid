# FRETGRID

High-contrast **Day / Night**, zero-fillet **Quadrilateral** electric guitar learning studio and real-time audio visualizer built 100% in **Rust (Leptos 0.8 CSR → WebAssembly)**.

Live app: **https://pannawat2008.github.io/fretgrid/**

## Features

- **Hero Unified Stage (60 FPS HiDPI Canvas2D)**
  - Architectural 24-fret guitar neck visualizer with tapered quadrilateral geometry, logarithmic fret spacing, rhombus inlays, and real-time standing-wave vibrating strings.
  - Supports **5 Tunings** (`Standard E`, `Drop D`, `Eb Half-Step`, `Open G`, `DADGAD`), Left-Handed flip, TAB vs. Player-POV orientation, 12/24-fret zoom, and click-to-pluck Karplus-Strong synthesis.
  - Switchable 4-mode geometric audio telemetry deck:
    - `01 SCOPE`: Trigger-locked oscilloscope waveform, noise-gate rails, and rolling pitch-cent ribbon.
    - `02 SPECTRUM`: 48 sharp quadrilateral logarithmic frequency bars (60 Hz–5 kHz) with falling peak caps.
    - `03 CHROMA`: 12-axis geometric pitch-class radar illuminating live chord polygons.
    - `04 TUNER`: Architectural linear cent gauge and animated parallelogram strobe blocks locking solid within ±3¢.
- **Pure-Rust Real-Time DSP Engine (`fretgrid-core`)**
  - Direct electric guitar capture (`echoCancellation`, `noiseSuppression`, and `autoGainControl` explicitly disabled) with `ChannelSplitterNode` mono selection (`Ch 1 Left`, `Ch 2 Right`, `Mono Mix`).
  - Input gain, DC removal, hysteresis noise gate, **YIN pitch detection + parabolic interpolation** (sub-cent accuracy), and **4096-pt Radix-2 FFT HPCP chord recognition** across 120 chord templates.
  - **Built-in Virtual Guitar Demo Mode** powered by fractional-delay Karplus-Strong synthesis so you can test every visualizer and trainer without plugging in hardware.
- **Six Integrated Learning Workspaces**
  - `01 EXPLORER`: 14 scales & modes, dynamic CAGED 5-position overlays, triad inversions, and 36+ authentic open/barre chord voicings with strum/scale playback.
  - `02 TRAINER`: Guided *Chord Fluency*, *Scale Runner*, *Note Blitz*, and *CAGED Navigator* with Easy / Normal / Pro tolerance hold-lock grading.
  - `03 TAB PLAYER`: 14 progressive riffs & exercises with `Wait-for-Note` and `Tempo Sync` modes, A-B loop, 50%–125% speed, metronome, plus a **Custom ASCII Tab & Chord Progression Builder** saved to `localStorage`.
  - `04 EAR DRILLS`: *Find Note on String*, *Identify Interval*, and *Identify Chord Quality* accepting either live guitar input or direct click answers.
  - `05 SETTINGS`: USB interface/mic calibration, mono channel routing, gain & noise gate, `A4` reference (430–450 Hz), optional DI Clean Monitor (off by default), Demo patterns, Day/Night + 3 accent presets (`Industrial Instrument`, `Oscilloscope Amp-Rack`, `Laser Crimson`), and progress stats.
  - `06 SONG AI`: Hybrid full-mix song chord analyzer combining instant client-side **HPSS-lite drum suppression + Viterbi HMM chord decoding** (file upload MP3/WAV/OGG/FLAC, live Browser Tab Audio capture for YouTube/Spotify, room mic, or built-in stereo drums+bass+guitar demo backing track) with a toggleable **Guitar Stem Separator Rack**, isolated chord playback & loop, and **BYOK AI Refinement** (`CheaperInference`, `OpenRouter`, `Google Gemini Direct`, `OpenAI`, or custom OpenAI-compatible endpoints). Features voice-led guitar voicings, automatic Key/BPM/Capo finder, pitch-preserving 50%–125% speed, A-B looping, live play-along guitar matching, and 1-click **Send to 03 TAB PLAYER**.

## `06 SONG AI`, Guitar Stem Separator & CheaperInference Setup

1. Open **06 SONG AI** and load any song (drop an MP3/WAV/OGG/FLAC, click **CAPTURE TAB AUDIO** for YouTube/Spotify in Chrome/Edge, select **ROOM MIC**, or click **▸ DEMO BACKING TRACK**).
2. Local Rust/WASM HPSS + Viterbi decoding and the **Guitar Stem Separator** (`Mid/Side` + 9-frame STFT HPSS + band masking with exact partition-of-unity reconstruction) work **100% free & offline** with zero API keys.
   - Toggle **STEMS: ON / OFF** to bypass at 0 ms DSP cost when not needed.
   - Switch presets instantly (`FULL MIX`, `GUITAR SOLO`, `MINUS GUITAR`, or press **`G`**), fine-tune **GUITAR / BACKING** levels, or expand **⊞ 4-STEM MIXER** for per-stem Mute/Solo/Volume and 1-click **`↓ EXPORT GUITAR.WAV` / `↓ EXPORT BACKING.WAV`** downloads.
   - Toggle **ANALYZE: GUITAR STEM / FULL MIX** (defaults to **GUITAR STEM** whenever stems are ON) so uploaded songs, the demo track, and Cloud Neural `htdemucs_6s` outputs automatically analyze chords strictly from the isolated guitar stem — or click **↻ RE-ANALYZE GUITAR** anytime to re-run detection from the active guitar stem.
   - Set **CHORD CLICK** to **ISOLATED GUITAR**, **SYNTH CHORD**, or **BOTH**, and toggle **⟳ LOOP CHORD** (**`R`**) to repeat any detected chord slice at 50%–125% pitch-preserved speed.
   - On live **CAPTURE TAB AUDIO** streams, a low-latency Web Audio `Mid/Side` + Biquad filter switches live between full mix, guitar focus, and vocal/guitar cut (enable **MONITOR FILTERED TAB** with headphones to hear the filtered stream).
3. Optional **Cloud Neural 6-Stem Separation** (`✦ CLOUD NEURAL 6-STEM` drawer):
   - Supports **Replicate `htdemucs_6s`** (true 6-stem guitar/bass/drums/vocals/piano/other separation) or a **Custom Demucs HTTP Endpoint** (self-hosted/local/Colab). When **ANALYZE: GUITAR STEM** is active, chords auto-reanalyze immediately from the returned neural guitar stem.
   - API keys are kept separate from settings in `sessionStorage` by default (opt-in `localStorage`).
4. To refine chords, extensions (`7`, `maj7`, `m7`, `sus4`), sections, and strumming tips using **Bring-Your-Own-Key (BYOK)** AI:
   - In **AUDIO + CHROMA** mode, when stems and guitar-stem analysis are active (or refining a guitar-stem draft), FRETGRID sends a 16 kHz WAV clip of the **isolated guitar stem** rather than the full mix.
   - Your API key is stored in `sessionStorage` by default (cleared when you close the tab) unless you opt into **LOCAL: ON**.
   - **OpenRouter** (`https://openrouter.ai/api/v1`) and **Google Gemini Direct** (`https://generativelanguage.googleapis.com/v1beta`) allow direct browser calls from GitHub Pages.
   - **CheaperInference** (`https://api.cheaperinference.com/v1` or `/gemini/v1beta`) and **Replicate** (`https://api.replicate.com/v1`): deploy the included allowlisted Cloudflare Worker ([workers/cors-proxy.js](workers/cors-proxy.js)) in ~1 minute (allowlists CheaperInference, OpenAI, OpenRouter, Gemini, Anthropic, and Replicate):
     ```bash
     npm i -g wrangler
     wrangler deploy workers/cors-proxy.js --name fretgrid-cors-proxy --compatibility-date 2025-01-01
     ```
     Then paste `https://fretgrid-cors-proxy.<your-subdomain>.workers.dev/?url=` into **CORS Proxy URL** in `06 SONG AI` (shared by both AI refinement and Cloud Neural 6-Stem separation).

## Electric Guitar USB Interface Setup

1. Connect your electric guitar to your USB audio interface (e.g., Focusrite Scarlett Solo/2i2, Steinberg UR22, Audient iD4) with Instrument/Hi-Z mode enabled.
2. Click **LISTEN (`L`)** in the top bar and grant browser microphone/audio input permission.
3. Open **05 SETTINGS**, select your USB interface, and choose the right input channel:
   - Most 2-channel interfaces place Input 1 on **Ch 1 (Left)** and Input 2 (often the Hi-Z guitar input on Scarlett Solo) on **Ch 2 (Right)**.
4. Set the **Noise Gate** just above your guitar's idle hum floor on the Scope rails.
5. Leave **DI Monitor** OFF if you are monitoring through your interface's direct monitor or a microphone to prevent feedback.

## Keyboard Shortcuts

| Key | Action |
| :--- | :--- |
| `Space` | Play / Pause Tab Player |
| `M` | Toggle Metronome |
| `L` | Toggle Live Guitar Listen |
| `T` | Toggle Day / Night Theme |
| `F` | Toggle Stage Fullscreen |
| `Esc` | Exit Stage Fullscreen |
| `G` | Cycle Guitar Stem Mode (`06 SONG AI`) |
| `R` | Toggle Chord Loop (`06 SONG AI`) |

## Local Development

```bash
# Install WASM target and Trunk
rustup target add wasm32-unknown-unknown
cargo install trunk --locked

# Run pure-Rust unit tests (theory, DSP pitch/chord accuracy, tab parser, trainer)
cargo test --workspace

# Run clippy checks
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p fretgrid-web --target wasm32-unknown-unknown -- -D warnings

# Build and serve locally
trunk serve
# or build static GitHub Pages output to dist/
trunk build --release --public-url "./"
```

## License

MIT
