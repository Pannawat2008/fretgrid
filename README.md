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
- **Five Integrated Learning Workspaces**
  - `01 EXPLORER`: 14 scales & modes, dynamic CAGED 5-position overlays, triad inversions, and 36+ authentic open/barre chord voicings with strum/scale playback.
  - `02 TRAINER`: Guided *Chord Fluency*, *Scale Runner*, *Note Blitz*, and *CAGED Navigator* with Easy / Normal / Pro tolerance hold-lock grading.
  - `03 TAB PLAYER`: 14 progressive riffs & exercises with `Wait-for-Note` and `Tempo Sync` modes, A-B loop, 50%–125% speed, metronome, plus a **Custom ASCII Tab & Chord Progression Builder** saved to `localStorage`.
  - `04 EAR DRILLS`: *Find Note on String*, *Identify Interval*, and *Identify Chord Quality* accepting either live guitar input or direct click answers.
  - `05 SETTINGS`: USB interface/mic calibration, mono channel routing, gain & noise gate, `A4` reference (430–450 Hz), optional DI Clean Monitor (off by default), Demo patterns, Day/Night + 3 accent presets (`Industrial Instrument`, `Oscilloscope Amp-Rack`, `Laser Crimson`), and progress stats.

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
