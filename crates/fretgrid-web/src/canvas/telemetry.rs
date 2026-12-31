use std::f64::consts::PI;

use fretgrid_core::dsp::SPECTRUM_BINS;
use fretgrid_core::{AudioTelemetry, PitchClass, Tuning, VisualizerDeckMode, NUM_STRINGS};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use super::{sync_canvas_dpi, ThemeColors};

pub struct DeckRenderParams {
    pub mode: VisualizerDeckMode,
    pub noise_gate_db: f32,
    pub time_sec: f64,
}

pub fn render_telemetry_deck(
    canvas: &HtmlCanvasElement,
    ctx: &CanvasRenderingContext2d,
    telemetry: &AudioTelemetry,
    tuning: &Tuning,
    params: DeckRenderParams,
    colors: &ThemeColors,
) {
    let (w, h, dpr) = sync_canvas_dpi(canvas);
    ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0).ok();

    ctx.set_fill_style_str(&colors.bg_void);
    ctx.fill_rect(0.0, 0.0, w, h);

    match params.mode {
        VisualizerDeckMode::Scope => draw_scope(ctx, w, h, telemetry, params.noise_gate_db, colors),
        VisualizerDeckMode::Spectrum => draw_spectrum(ctx, w, h, telemetry, colors),
        VisualizerDeckMode::Chroma => draw_chroma(ctx, w, h, telemetry, colors),
        VisualizerDeckMode::Tuner => {
            draw_tuner(ctx, w, h, telemetry, tuning, colors, params.time_sec)
        }
    }
}

fn draw_scope(
    ctx: &CanvasRenderingContext2d,
    w: f64,
    h: f64,
    telemetry: &AudioTelemetry,
    noise_gate_db: f32,
    colors: &ThemeColors,
) {
    let ribbon_h = 34.0;
    let scope_h = (h - ribbon_h - 6.0).max(80.0);
    let mid_y = scope_h * 0.5;

    // Graticule grid
    ctx.set_stroke_style_str(&colors.grid_line);
    ctx.set_line_width(1.0);
    for i in 1..12 {
        let gx = w * (i as f64 / 12.0);
        ctx.begin_path();
        ctx.move_to(gx, 0.0);
        ctx.line_to(gx, scope_h);
        ctx.stroke();
    }
    for j in 1..4 {
        let gy = scope_h * (j as f64 / 4.0);
        ctx.begin_path();
        ctx.move_to(0.0, gy);
        ctx.line_to(w, gy);
        ctx.stroke();
    }

    // Center zero axis
    ctx.set_stroke_style_str(&colors.neck_edge);
    ctx.begin_path();
    ctx.move_to(0.0, mid_y);
    ctx.line_to(w, mid_y);
    ctx.stroke();

    // Noise gate rails
    let gate_lin = 10.0_f64.powf((noise_gate_db as f64) / 20.0).clamp(0.01, 0.5);
    let gate_px = (gate_lin * 2.2).min(0.45) * scope_h;
    ctx.set_stroke_style_str(&colors.warn);
    ctx.set_line_width(1.0);
    ctx.begin_path();
    ctx.move_to(0.0, mid_y - gate_px);
    ctx.line_to(w, mid_y - gate_px);
    ctx.move_to(0.0, mid_y + gate_px);
    ctx.line_to(w, mid_y + gate_px);
    ctx.stroke();

    // Trigger-stabilized waveform trace
    ctx.begin_path();
    let len = telemetry.waveform.len();
    for (i, &sample) in telemetry.waveform.iter().enumerate() {
        let x = (i as f64 / (len - 1) as f64) * w;
        let y = mid_y - (sample as f64) * (scope_h * 0.44);
        if i == 0 {
            ctx.move_to(x, y);
        } else {
            ctx.line_to(x, y);
        }
    }
    ctx.set_stroke_style_str(if telemetry.gate_open {
        &colors.accent_1
    } else {
        &colors.ink_muted
    });
    ctx.set_line_width(2.2);
    ctx.stroke();

    // Corner label
    ctx.set_fill_style_str(&colors.ink_muted);
    ctx.set_font("700 10px 'JetBrains Mono', monospace");
    ctx.set_text_align("left");
    ctx.set_text_baseline("top");
    let gate_txt = format!(
        "TRIGGER LOCK · GATE {:.0} dBFS ({})",
        noise_gate_db,
        if telemetry.gate_open { "OPEN" } else { "CLOSED" }
    );
    let _ = ctx.fill_text(&gate_txt, 10.0, 8.0);

    // Lower Rolling Pitch-Cent Stability Ribbon
    let ry = scope_h + 6.0;
    ctx.set_stroke_style_str(&colors.neck_edge);
    ctx.set_line_width(1.0);
    ctx.stroke_rect(0.0, ry, w, ribbon_h);
    let rmid = ry + ribbon_h * 0.5;
    ctx.set_stroke_style_str(&colors.grid_line);
    ctx.begin_path();
    ctx.move_to(0.0, rmid);
    ctx.line_to(w, rmid);
    ctx.stroke();

    if telemetry.pitch_history.len() > 1 {
        ctx.begin_path();
        let plen = telemetry.pitch_history.len();
        for (i, &c) in telemetry.pitch_history.iter().enumerate() {
            let x = (i as f64 / (plen - 1).max(1) as f64) * w;
            let y = rmid - ((c as f64).clamp(-50.0, 50.0) / 50.0) * (ribbon_h * 0.44);
            if i == 0 {
                ctx.move_to(x, y);
            } else {
                ctx.line_to(x, y);
            }
        }
        ctx.set_stroke_style_str(&colors.accent_2);
        ctx.set_line_width(2.0);
        ctx.stroke();
    }
    ctx.set_fill_style_str(&colors.ink_muted);
    ctx.set_font("600 9px 'JetBrains Mono', monospace");
    ctx.set_text_baseline("middle");
    let _ = ctx.fill_text("PITCH STABILITY RIBBON (±50¢)", 10.0, ry + 9.0);
}

fn draw_spectrum(
    ctx: &CanvasRenderingContext2d,
    w: f64,
    h: f64,
    telemetry: &AudioTelemetry,
    colors: &ThemeColors,
) {
    let pad_l = 16.0;
    let pad_r = 16.0;
    let pad_t = 24.0;
    let pad_b = 24.0;
    let plot_w = (w - pad_l - pad_r).max(100.0);
    let plot_h = (h - pad_t - pad_b).max(60.0);

    // Horizontal dB lines
    ctx.set_stroke_style_str(&colors.grid_line);
    ctx.set_line_width(1.0);
    for i in 0..=4 {
        let y = pad_t + plot_h * (i as f64 / 4.0);
        ctx.begin_path();
        ctx.move_to(pad_l, y);
        ctx.line_to(pad_l + plot_w, y);
        ctx.stroke();
    }

    // 48 sharp quadrilateral bars + peak-hold caps
    let slot = plot_w / SPECTRUM_BINS as f64;
    let gap = (slot * 0.18).max(1.5);
    let bar_w = (slot - gap).max(2.0);

    for i in 0..SPECTRUM_BINS {
        let val = telemetry.spectrum_bars[i].clamp(0.0, 1.0) as f64;
        let peak = telemetry.spectrum_peaks[i].clamp(0.0, 1.0) as f64;
        let bx = pad_l + i as f64 * slot + gap * 0.5;
        let bh = val * plot_h;
        let by = pad_t + plot_h - bh;

        if bh > 1.0 {
            ctx.set_fill_style_str(if i < 16 {
                &colors.accent_1
            } else if i < 34 {
                &colors.accent_2
            } else {
                &colors.ink_primary
            });
            ctx.fill_rect(bx, by, bar_w, bh);
        }
        // Peak hold cap
        let py = pad_t + plot_h - peak * plot_h;
        ctx.set_fill_style_str(&colors.ink_primary);
        ctx.fill_rect(bx, (py - 2.0).max(pad_t), bar_w, 2.0);
    }

    // Logarithmic frequency axis ticks
    let ticks: &[(f64, &str)] = &[
        (80.0, "80Hz"),
        (160.0, "160Hz"),
        (330.0, "330Hz"),
        (660.0, "660Hz"),
        (1300.0, "1.3k"),
        (2500.0, "2.5k"),
        (4800.0, "4.8k"),
    ];
    ctx.set_fill_style_str(&colors.ink_muted);
    ctx.set_font("600 10px 'JetBrains Mono', monospace");
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    for &(hz, label) in ticks {
        let norm = (hz / 60.0).ln() / (5000.0_f64 / 60.0).ln();
        let tx = pad_l + norm * plot_w;
        let _ = ctx.fill_text(label, tx, h - 11.0);
    }

    // Fundamental flag readout
    if let Some(ref p) = telemetry.pitch {
        let norm = ((p.freq_hz as f64) / 60.0).ln() / (5000.0_f64 / 60.0).ln();
        let fx = pad_l + norm.clamp(0.0, 1.0) * plot_w;
        ctx.set_stroke_style_str(&colors.accent_1);
        ctx.set_line_width(1.5);
        ctx.begin_path();
        ctx.move_to(fx, pad_t - 6.0);
        ctx.line_to(fx, pad_t + plot_h);
        ctx.stroke();

        ctx.set_fill_style_str(&colors.accent_1);
        ctx.set_text_align("left");
        let _ = ctx.fill_text(
            &format!("F0 {} · {:.1}Hz", p.note_label, p.freq_hz),
            (fx + 6.0).min(w - 140.0),
            12.0,
        );
    } else {
        ctx.set_fill_style_str(&colors.ink_muted);
        ctx.set_text_align("left");
        let _ = ctx.fill_text("LOG FFT 4096 · 60Hz–5kHz PEAK HOLD", pad_l, 12.0);
    }
}

fn draw_chroma(
    ctx: &CanvasRenderingContext2d,
    w: f64,
    h: f64,
    telemetry: &AudioTelemetry,
    colors: &ThemeColors,
) {
    // Split canvas: Left = 12-axis geometric chord radar, Right = 12-bar pitch-class readout
    let cx = w * 0.28;
    let cy = h * 0.5;
    let max_r = (h * 0.37).min(w * 0.20).max(46.0);

    // Concentric diamond / 12-gon rings
    ctx.set_stroke_style_str(&colors.grid_line);
    ctx.set_line_width(1.0);
    for ring in [0.33_f64, 0.66, 1.0] {
        ctx.begin_path();
        for i in 0..12 {
            let ang = -PI * 0.5 + (i as f64) * (2.0 * PI / 12.0);
            let rx = cx + ang.cos() * max_r * ring;
            let ry = cy + ang.sin() * max_r * ring;
            if i == 0 {
                ctx.move_to(rx, ry);
            } else {
                ctx.line_to(rx, ry);
            }
        }
        ctx.close_path();
        ctx.stroke();
    }

    // Radial spokes + note labels
    ctx.set_font("700 10px 'JetBrains Mono', monospace");
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    for (i, pc) in PitchClass::ALL.iter().enumerate() {
        let ang = -PI * 0.5 + (i as f64) * (2.0 * PI / 12.0);
        let ox = cx + ang.cos() * max_r;
        let oy = cy + ang.sin() * max_r;
        ctx.set_stroke_style_str(&colors.grid_line);
        ctx.begin_path();
        ctx.move_to(cx, cy);
        ctx.line_to(ox, oy);
        ctx.stroke();

        let lx = cx + ang.cos() * (max_r + 15.0);
        let ly = cy + ang.sin() * (max_r + 15.0);
        let in_chord = telemetry
            .chord
            .as_ref()
            .is_some_and(|ch| ch.pitch_classes.contains(pc));
        ctx.set_fill_style_str(if in_chord {
            &colors.accent_1
        } else {
            &colors.ink_muted
        });
        let _ = ctx.fill_text(pc.name_sharp(), lx, ly);
    }

    // Live chromagram polygon
    ctx.begin_path();
    for (i, &val) in telemetry.chromagram.iter().enumerate() {
        let ang = -PI * 0.5 + (i as f64) * (2.0 * PI / 12.0);
        let r = (val.clamp(0.0, 1.0) as f64) * max_r;
        let px = cx + ang.cos() * r;
        let py = cy + ang.sin() * r;
        if i == 0 {
            ctx.move_to(px, py);
        } else {
            ctx.line_to(px, py);
        }
    }
    ctx.close_path();
    ctx.set_fill_style_str(&colors.accent_2_dim);
    ctx.fill();
    ctx.set_stroke_style_str(&colors.accent_2);
    ctx.set_line_width(2.0);
    ctx.stroke();

    // Detected chord polygon overlay
    if let Some(ref ch) = telemetry.chord {
        ctx.begin_path();
        for (idx, pc) in ch.pitch_classes.iter().enumerate() {
            let ang = -PI * 0.5 + (pc.index() as f64) * (2.0 * PI / 12.0);
            let px = cx + ang.cos() * max_r * 0.88;
            let py = cy + ang.sin() * max_r * 0.88;
            if idx == 0 {
                ctx.move_to(px, py);
            } else {
                ctx.line_to(px, py);
            }
        }
        ctx.close_path();
        ctx.set_stroke_style_str(&colors.accent_1);
        ctx.set_line_width(2.4);
        ctx.stroke();
    }

    // Center chord symbol
    ctx.set_fill_style_str(&colors.accent_1);
    ctx.set_font("700 18px 'Space Grotesk', sans-serif");
    let center_txt = telemetry
        .chord
        .as_ref()
        .map(|c| c.label.as_str())
        .unwrap_or("--");
    let _ = ctx.fill_text(center_txt, cx, cy);

    // Right side: 12 sharp horizontal/vertical pitch-class energy bars
    let right_x = w * 0.52;
    let right_w = (w - right_x - 24.0).max(160.0);
    let slot = right_w / 12.0;
    let bar_w = (slot - 6.0).max(6.0);
    let bar_top = 34.0;
    let bar_h = (h - 62.0).max(50.0);

    ctx.set_fill_style_str(&colors.ink_muted);
    ctx.set_font("700 10px 'JetBrains Mono', monospace");
    ctx.set_text_align("left");
    let ch_info = match &telemetry.chord {
        Some(c) => format!(
            "CHORD: {}  ·  CONF {:.0}%  ·  TONES: {}",
            c.label,
            c.confidence * 100.0,
            c.pitch_classes
                .iter()
                .map(|p| p.name_sharp())
                .collect::<Vec<_>>()
                .join("–")
        ),
        None => "12-CLASS HARMONIC CHROMAGRAM (HPCP)".to_string(),
    };
    let _ = ctx.fill_text(&ch_info, right_x, 16.0);

    ctx.set_text_align("center");
    for (i, pc) in PitchClass::ALL.iter().enumerate() {
        let bx = right_x + i as f64 * slot + 3.0;
        let energy = telemetry.chromagram[i].clamp(0.0, 1.0) as f64;
        let fill_h = energy * bar_h;
        ctx.set_stroke_style_str(&colors.grid_line);
        ctx.stroke_rect(bx, bar_top, bar_w, bar_h);

        let is_root = telemetry.chord.as_ref().is_some_and(|c| c.root == *pc);
        let in_chord = telemetry
            .chord
            .as_ref()
            .is_some_and(|c| c.pitch_classes.contains(pc));
        if fill_h > 1.0 {
            ctx.set_fill_style_str(if is_root {
                &colors.accent_1
            } else if in_chord {
                &colors.accent_2
            } else {
                &colors.ink_secondary
            });
            ctx.fill_rect(bx, bar_top + bar_h - fill_h, bar_w, fill_h);
        }
        ctx.set_fill_style_str(if is_root {
            &colors.accent_1
        } else {
            &colors.ink_primary
        });
        let _ = ctx.fill_text(pc.name_sharp(), bx + bar_w * 0.5, h - 14.0);
    }
}

fn draw_tuner(
    ctx: &CanvasRenderingContext2d,
    w: f64,
    h: f64,
    telemetry: &AudioTelemetry,
    tuning: &Tuning,
    colors: &ThemeColors,
    time_sec: f64,
) {
    let left_w = (w * 0.25).clamp(160.0, 260.0);
    let gauge_l = left_w + 16.0;
    let gauge_r = w - 24.0;
    let gauge_w = (gauge_r - gauge_l).max(200.0);
    let mid_x = 0.5 * (gauge_l + gauge_r);

    let pitch = telemetry.pitch.as_ref();
    let cents = pitch.map(|p| p.cents as f64).unwrap_or(0.0);
    let in_tune = pitch.is_some() && cents.abs() <= 3.0;
    let near_tune = pitch.is_some() && cents.abs() <= 8.0;

    // Left note/Hz readout box
    ctx.set_stroke_style_str(if in_tune {
        &colors.ok
    } else {
        &colors.neck_edge
    });
    ctx.set_line_width(2.0);
    ctx.stroke_rect(14.0, 14.0, left_w - 16.0, h - 28.0);

    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    let note_txt = pitch.map(|p| p.note_label.as_str()).unwrap_or("--");
    ctx.set_fill_style_str(if in_tune {
        &colors.ok
    } else if pitch.is_some() {
        &colors.accent_1
    } else {
        &colors.ink_muted
    });
    ctx.set_font("700 44px 'Space Grotesk', sans-serif");
    let _ = ctx.fill_text(note_txt, 14.0 + (left_w - 16.0) * 0.5, h * 0.40);

    ctx.set_fill_style_str(&colors.ink_secondary);
    ctx.set_font("700 13px 'JetBrains Mono', monospace");
    let hz_txt = pitch
        .map(|p| format!("{:.2} Hz", p.freq_hz))
        .unwrap_or_else(|| "NO SIGNAL".into());
    let _ = ctx.fill_text(&hz_txt, 14.0 + (left_w - 16.0) * 0.5, h * 0.67);

    let cents_txt = pitch
        .map(|p| {
            if p.cents.abs() <= 3.0 {
                "IN TUNE [LOCKED]".into()
            } else {
                format!("{:+.1} ¢", p.cents)
            }
        })
        .unwrap_or_else(|| "±0.0 ¢".into());
    ctx.set_fill_style_str(if in_tune {
        &colors.ok
    } else if near_tune {
        &colors.accent_2
    } else {
        &colors.warn
    });
    ctx.set_font("700 11px 'JetBrains Mono', monospace");
    let _ = ctx.fill_text(&cents_txt, 14.0 + (left_w - 16.0) * 0.5, h * 0.80);

    // Animated Parallelogram Strobe Strip
    let strobe_y = 22.0;
    let strobe_h = 34.0;
    ctx.set_stroke_style_str(&colors.neck_edge);
    ctx.set_line_width(1.5);
    ctx.stroke_rect(gauge_l, strobe_y, gauge_w, strobe_h);

    ctx.save();
    ctx.begin_path();
    ctx.rect(gauge_l + 1.0, strobe_y + 1.0, gauge_w - 2.0, strobe_h - 2.0);
    ctx.clip();

    if let Some(p) = pitch {
        let block_w = 24.0;
        let step = 48.0;
        let speed = if in_tune { 0.0 } else { (p.cents as f64) * 3.8 };
        let offset = (time_sec * speed).rem_euclid(step);
        let fill_col = if in_tune {
            &colors.ok
        } else if near_tune {
            &colors.accent_1
        } else {
            &colors.accent_2
        };
        ctx.set_fill_style_str(fill_col);
        let mut x = gauge_l - step + offset;
        while x < gauge_r + step {
            ctx.begin_path();
            ctx.move_to(x + 8.0, strobe_y);
            ctx.line_to(x + 8.0 + block_w, strobe_y);
            ctx.line_to(x + block_w, strobe_y + strobe_h);
            ctx.line_to(x, strobe_y + strobe_h);
            ctx.close_path();
            ctx.fill();
            x += step;
        }
    }
    ctx.restore();

    // Linear Cent Rail (-50¢ .. 0 .. +50¢)
    let rail_y = h * 0.53;
    ctx.set_stroke_style_str(&colors.neck_edge);
    ctx.set_line_width(2.0);
    ctx.begin_path();
    ctx.move_to(gauge_l, rail_y);
    ctx.line_to(gauge_r, rail_y);
    ctx.stroke();

    ctx.set_font("600 10px 'JetBrains Mono', monospace");
    ctx.set_text_align("center");
    for tick in (-50..=50).step_by(5) {
        let t = (tick as f64 + 50.0) / 100.0;
        let tx = gauge_l + t * gauge_w;
        let is_major = tick % 10 == 0;
        let is_zero = tick == 0;
        let th = if is_zero {
            24.0
        } else if is_major {
            14.0
        } else {
            7.0
        };
        ctx.set_stroke_style_str(if is_zero {
            &colors.accent_1
        } else {
            &colors.ink_muted
        });
        ctx.set_line_width(if is_zero { 2.5 } else { 1.0 });
        ctx.begin_path();
        ctx.move_to(tx, rail_y - th);
        ctx.line_to(tx, rail_y + th);
        ctx.stroke();
        if is_major {
            ctx.set_fill_style_str(if is_zero {
                &colors.ink_primary
            } else {
                &colors.ink_muted
            });
            let tick_lbl = if is_zero {
                "0".to_string()
            } else {
                format!("{:+}", tick)
            };
            let _ = ctx.fill_text(&tick_lbl, tx, rail_y - 34.0);
        }
    }

    // Sharp needle diamond on linear rail
    if pitch.is_some() {
        let t = (cents.clamp(-50.0, 50.0) + 50.0) / 100.0;
        let nx = gauge_l + t * gauge_w;
        let col = if in_tune {
            &colors.ok
        } else if near_tune {
            &colors.accent_1
        } else {
            &colors.warn
        };
        ctx.begin_path();
        ctx.move_to(nx, rail_y - 16.0);
        ctx.line_to(nx + 10.0, rail_y);
        ctx.line_to(nx, rail_y + 16.0);
        ctx.line_to(nx - 10.0, rail_y);
        ctx.close_path();
        ctx.set_fill_style_str(col);
        ctx.fill();
        ctx.set_stroke_style_str(&colors.ink_primary);
        ctx.set_line_width(1.6);
        ctx.stroke();
    } else {
        // Resting center reticle
        ctx.set_stroke_style_str(&colors.ink_muted);
        ctx.stroke_rect(mid_x - 8.0, rail_y - 8.0, 16.0, 16.0);
    }

    // 6-String Quick Target Rail
    let box_y = h - 42.0;
    let box_h = 28.0;
    let slot = gauge_w / NUM_STRINGS as f64;
    ctx.set_font("700 11px 'JetBrains Mono', monospace");
    for s in 0..NUM_STRINGS {
        let bx = gauge_l + s as f64 * slot + 3.0;
        let bw = slot - 6.0;
        let is_active = pitch.is_some_and(|p| p.nearest_string == s);
        let is_locked = is_active && pitch.is_some_and(|p| p.string_cents.abs() <= 4.0);
        ctx.set_fill_style_str(if is_locked {
            &colors.ok
        } else if is_active {
            &colors.accent_1
        } else {
            &colors.bg_panel
        });
        ctx.fill_rect(bx, box_y, bw, box_h);
        ctx.set_stroke_style_str(if is_active {
            &colors.ink_primary
        } else {
            &colors.neck_edge
        });
        ctx.set_line_width(1.5);
        ctx.stroke_rect(bx, box_y, bw, box_h);

        ctx.set_fill_style_str(if is_locked {
            "#050505"
        } else if is_active {
            &colors.accent_1_ink
        } else {
            &colors.ink_secondary
        });
        let _ = ctx.fill_text(
            &format!("{} · {}", Tuning::string_number(s), tuning.string_label(s)),
            bx + bw * 0.5,
            box_y + box_h * 0.5,
        );
    }
}
