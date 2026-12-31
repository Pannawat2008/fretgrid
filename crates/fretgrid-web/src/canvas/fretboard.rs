use std::f64::consts::PI;

use fretgrid_core::theory::NUM_STRINGS;
use fretgrid_core::{
    AudioTelemetry, BarreInfo, FretboardOrientation, Interval, PitchClass, Tuning,
};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use super::{sync_canvas_dpi, ThemeColors};

#[derive(Clone, Debug)]
pub struct FretMarker {
    pub string_idx: usize,
    pub fret: u8,
    pub is_root: bool,
    pub label: String,
    pub is_target: bool,
    pub is_chord_tone: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FretboardOverlay {
    pub markers: Vec<FretMarker>,
    pub muted_strings: [bool; NUM_STRINGS],
    pub open_strings: [bool; NUM_STRINGS],
    pub barre: Option<BarreInfo>,
    pub caged_windows: Vec<(u8, u8)>,
    pub caged_label: Option<String>,
    pub hover_pos: Option<(usize, u8)>,
    pub target_frets: Vec<(usize, u8)>,
}

#[derive(Clone, Copy, Debug)]
pub struct FretboardConfig {
    pub max_fret: u8,
    pub left_handed: bool,
    pub orientation: FretboardOrientation,
    pub show_intervals: bool,
    pub root_pc: PitchClass,
    pub time_sec: f64,
}

struct FretGeometry {
    w: f64,
    h: f64,
    top_pad: f64,
    bottom_pad: f64,
    neck_left: f64,
    neck_right: f64,
    max_fret: u8,
    left_handed: bool,
    orientation: FretboardOrientation,
}

impl FretGeometry {
    fn new(w: f64, h: f64, cfg: FretboardConfig) -> Self {
        let left_pad = 58.0;
        let right_pad = 30.0;
        let top_pad = 30.0;
        let bottom_pad = 30.0;
        Self {
            w,
            h,
            top_pad,
            bottom_pad,
            neck_left: left_pad,
            neck_right: w - right_pad,
            max_fret: cfg.max_fret,
            left_handed: cfg.left_handed,
            orientation: cfg.orientation,
        }
    }

    /// Returns normalized `[0..1]` fret wire position using equal-temperament logarithmic spacing.
    fn norm_fret_wire(&self, fret: u8) -> f64 {
        if fret == 0 {
            return 0.0;
        }
        let max_d = 1.0 - 2.0_f64.powf(-(self.max_fret as f64) / 12.0);
        let d = 1.0 - 2.0_f64.powf(-(fret as f64) / 12.0);
        (d / max_d).clamp(0.0, 1.0)
    }

    fn x_for_fret_wire(&self, fret: u8) -> f64 {
        let nut_gap = 28.0;
        let playable_w = (self.neck_right - self.neck_left - nut_gap).max(120.0);
        let t = self.norm_fret_wire(fret);
        if self.left_handed {
            self.neck_right - nut_gap - t * playable_w
        } else {
            self.neck_left + nut_gap + t * playable_w
        }
    }

    fn x_center_for_fret(&self, fret: u8) -> f64 {
        if fret == 0 {
            if self.left_handed {
                self.neck_right - 13.0
            } else {
                self.neck_left + 13.0
            }
        } else {
            let x0 = self.x_for_fret_wire(fret - 1);
            let x1 = self.x_for_fret_wire(fret);
            0.5 * (x0 + x1)
        }
    }

    fn neck_half_height_at_x(&self, x: f64) -> f64 {
        let base_hh = (self.h - self.top_pad - self.bottom_pad) * 0.5;
        let t = if self.left_handed {
            ((self.neck_right - x) / (self.neck_right - self.neck_left).max(1.0)).clamp(0.0, 1.0)
        } else {
            ((x - self.neck_left) / (self.neck_right - self.neck_left).max(1.0)).clamp(0.0, 1.0)
        };
        // Subtle architectural taper: slightly narrower at nut, full width at fret 24
        base_hh * (0.86 + 0.14 * t)
    }

    fn y_for_string(&self, string_idx: usize, x: f64) -> f64 {
        let mid_y = 0.5 * (self.top_pad + (self.h - self.bottom_pad));
        let hh = self.neck_half_height_at_x(x) * 0.84;
        let visual_row = match self.orientation {
            // High e (idx 5) on top row 0, Low E (idx 0) on bottom row 5
            FretboardOrientation::TabHighTop => (NUM_STRINGS - 1 - string_idx) as f64,
            // Low E (idx 0) on top row 0, High e (idx 5) on bottom row 5
            FretboardOrientation::PovLowTop => string_idx as f64,
        };
        let norm = (visual_row / (NUM_STRINGS - 1) as f64) * 2.0 - 1.0;
        mid_y + norm * hh
    }

    fn hit_test(&self, px: f64, py: f64) -> Option<(usize, u8)> {
        if py < self.top_pad - 6.0 || py > self.h - self.bottom_pad + 6.0 {
            return None;
        }
        if px < self.neck_left - 8.0 || px > self.neck_right + 8.0 {
            return None;
        }
        // Find fret
        let mut found_fret = 0u8;
        let nut_x = self.x_for_fret_wire(0);
        if (!self.left_handed && px <= nut_x) || (self.left_handed && px >= nut_x) {
            found_fret = 0;
        } else {
            for f in 1..=self.max_fret {
                let x0 = self.x_for_fret_wire(f - 1);
                let x1 = self.x_for_fret_wire(f);
                let lo = x0.min(x1);
                let hi = x0.max(x1);
                if px >= lo && px <= hi {
                    found_fret = f;
                    break;
                }
                found_fret = self.max_fret;
            }
        }
        // Find nearest string
        let mut best_s = 0usize;
        let mut best_dy = f64::INFINITY;
        for s in 0..NUM_STRINGS {
            let sy = self.y_for_string(s, px);
            let dy = (py - sy).abs();
            if dy < best_dy {
                best_dy = dy;
                best_s = s;
            }
        }
        Some((best_s, found_fret))
    }
}

pub fn hit_test_fretboard(
    canvas: &HtmlCanvasElement,
    client_x: f64,
    client_y: f64,
    cfg: FretboardConfig,
) -> Option<(usize, u8)> {
    let rect = canvas.get_bounding_client_rect();
    let px = client_x - rect.left();
    let py = client_y - rect.top();
    let geom = FretGeometry::new(rect.width(), rect.height(), cfg);
    geom.hit_test(px, py)
}

pub fn render_fretboard(
    canvas: &HtmlCanvasElement,
    ctx: &CanvasRenderingContext2d,
    tuning: &Tuning,
    telemetry: &AudioTelemetry,
    overlay: &FretboardOverlay,
    cfg: FretboardConfig,
    colors: &ThemeColors,
) {
    let time_sec = cfg.time_sec;
    let (w, h, dpr) = sync_canvas_dpi(canvas);
    ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0).ok();

    let geom = FretGeometry::new(w, h, cfg);
    let mid_y = 0.5 * (geom.top_pad + (h - geom.bottom_pad));

    // Background clear
    ctx.set_fill_style_str(&colors.bg_void);
    ctx.fill_rect(0.0, 0.0, w, h);

    // Tapered quadrilateral neck silhouette
    let nut_x = geom.x_for_fret_wire(0);
    let end_x = geom.x_for_fret_wire(cfg.max_fret);
    let hh_nut = geom.neck_half_height_at_x(nut_x);
    let hh_end = geom.neck_half_height_at_x(end_x);

    ctx.begin_path();
    ctx.move_to(nut_x, mid_y - hh_nut);
    ctx.line_to(end_x, mid_y - hh_end);
    ctx.line_to(end_x, mid_y + hh_end);
    ctx.line_to(nut_x, mid_y + hh_nut);
    ctx.close_path();
    ctx.set_fill_style_str(&colors.neck_bg);
    ctx.fill();
    ctx.set_stroke_style_str(&colors.neck_edge);
    ctx.set_line_width(2.0);
    ctx.stroke();

    // Subtle interior truss/axis hairline
    ctx.begin_path();
    ctx.move_to(nut_x, mid_y);
    ctx.line_to(end_x, mid_y);
    ctx.set_stroke_style_str(&colors.grid_line);
    ctx.set_line_width(1.0);
    ctx.stroke();

    // CAGED region highlight boxes
    for &(f_lo, f_hi) in &overlay.caged_windows {
        if f_lo > cfg.max_fret {
            continue;
        }
        let hi = f_hi.min(cfg.max_fret);
        let x0 = if f_lo == 0 {
            nut_x
        } else {
            geom.x_for_fret_wire(f_lo - 1)
        };
        let x1 = geom.x_for_fret_wire(hi);
        let hh0 = geom.neck_half_height_at_x(x0);
        let hh1 = geom.neck_half_height_at_x(x1);
        ctx.begin_path();
        ctx.move_to(x0, mid_y - hh0);
        ctx.line_to(x1, mid_y - hh1);
        ctx.line_to(x1, mid_y + hh1);
        ctx.line_to(x0, mid_y + hh0);
        ctx.close_path();
        ctx.set_fill_style_str(&colors.accent_2_dim);
        ctx.fill();
        ctx.set_stroke_style_str(&colors.accent_2);
        ctx.set_line_width(1.5);
        ctx.stroke();

        if let Some(ref lbl) = overlay.caged_label {
            ctx.set_fill_style_str(&colors.accent_2);
            ctx.set_font("700 9px 'JetBrains Mono', monospace");
            ctx.set_text_align("left");
            ctx.set_text_baseline("bottom");
            let lx = x0.min(x1) + 4.0;
            let ty = mid_y - hh0.max(hh1) - 3.0;
            let _ = ctx.fill_text(lbl, lx, ty.max(12.0));
        }
    }

    // Geometric Rhombus Fret Inlays
    let single_inlays = [3u8, 5, 7, 9, 15, 17, 19, 21];
    let double_inlays = [12u8, 24];
    for f in 1..=cfg.max_fret {
        let cx = geom.x_center_for_fret(f);
        let hh = geom.neck_half_height_at_x(cx);
        if single_inlays.contains(&f) {
            draw_diamond(ctx, cx, mid_y, 7.0, &colors.inlay_fill, &colors.neck_edge, 1.0);
        } else if double_inlays.contains(&f) {
            draw_diamond(
                ctx,
                cx,
                mid_y - hh * 0.42,
                7.5,
                &colors.inlay_fill,
                &colors.accent_2,
                1.0,
            );
            draw_diamond(
                ctx,
                cx,
                mid_y + hh * 0.42,
                7.5,
                &colors.inlay_fill,
                &colors.accent_2,
                1.0,
            );
        }
    }

    // Fret Wires + Top/Bottom Fret Numbers
    ctx.set_font("600 10px 'JetBrains Mono', monospace");
    ctx.set_text_align("center");
    for f in 1..=cfg.max_fret {
        let fx = geom.x_for_fret_wire(f);
        let hh = geom.neck_half_height_at_x(fx);
        let is_octave = f == 12 || f == 24;
        ctx.begin_path();
        ctx.move_to(fx, mid_y - hh);
        ctx.line_to(fx, mid_y + hh);
        ctx.set_stroke_style_str(if is_octave {
            &colors.ink_primary
        } else {
            &colors.fret_wire
        });
        ctx.set_line_width(if is_octave { 2.5 } else { 1.4 });
        ctx.stroke();

        // Fret labels
        let is_marked = single_inlays.contains(&f) || double_inlays.contains(&f);
        let cx = geom.x_center_for_fret(f);
        ctx.set_fill_style_str(if is_marked {
            &colors.ink_primary
        } else {
            &colors.ink_muted
        });
        ctx.set_text_baseline("middle");
        let _ = ctx.fill_text(&f.to_string(), cx, h - 14.0);
        if is_marked || f == 1 {
            let _ = ctx.fill_text(&f.to_string(), cx, 14.0);
        }
    }

    // Double-Framed Architectural Nut
    let nut_w = 7.0;
    let nut_left = if cfg.left_handed { nut_x } else { nut_x - nut_w };
    ctx.set_fill_style_str(&colors.nut_fill);
    ctx.fill_rect(nut_left, mid_y - hh_nut - 2.0, nut_w, hh_nut * 2.0 + 4.0);

    // Open-string tuning labels + X/O badges
    let label_x = if cfg.left_handed {
        geom.w - 22.0
    } else {
        22.0
    };
    ctx.set_font("700 10px 'JetBrains Mono', monospace");
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    for s in 0..NUM_STRINGS {
        let sy = geom.y_for_string(s, nut_x);
        let label = tuning.string_label(s);
        let is_vib = telemetry.strings[s].amplitude > 0.04;
        ctx.set_fill_style_str(if is_vib {
            &colors.accent_1
        } else {
            &colors.ink_secondary
        });
        let _ = ctx.fill_text(&label, label_x, sy);

        // X / O badge inside nut bay
        let badge_x = geom.x_center_for_fret(0);
        if overlay.muted_strings[s] {
            ctx.set_fill_style_str(&colors.danger);
            let _ = ctx.fill_text("X", badge_x, sy);
        } else if overlay.open_strings[s] {
            ctx.set_stroke_style_str(&colors.accent_1);
            ctx.set_line_width(1.8);
            ctx.stroke_rect(badge_x - 6.0, sy - 6.0, 12.0, 12.0);
        }
    }

    // Graduated-Gauge Strings with Real-Time Standing-Wave Vibration
    for (s, &sv) in telemetry.strings.iter().enumerate() {
        let gauge = 3.2 - (s as f64) * 0.44;
        let base_color = if s < 3 {
            &colors.string_wound
        } else {
            &colors.string_base
        };

        let x_start = nut_x;
        let x_end = end_x;
        let y_start = geom.y_for_string(s, x_start);
        let y_end = geom.y_for_string(s, x_end);

        if sv.amplitude > 0.008 {
            let active_f = sv.active_fret.unwrap_or(0).min(cfg.max_fret);
            let node_x = if active_f == 0 {
                nut_x
            } else {
                geom.x_for_fret_wire(active_f)
            };
            let node_y = geom.y_for_string(s, node_x);

            // Dead portion behind fretted note
            if active_f > 0 {
                ctx.begin_path();
                ctx.move_to(x_start, y_start);
                ctx.line_to(node_x, node_y);
                ctx.set_stroke_style_str(base_color);
                ctx.set_line_width(gauge);
                ctx.stroke();
            }

            // Secondary harmonic shimmer wave
            let max_px = (sv.amplitude as f64) * (9.5 - (s as f64) * 0.7);
            let segs = 40;
            ctx.begin_path();
            for i in 0..=segs {
                let t = i as f64 / segs as f64;
                let x = node_x + (x_end - node_x) * t;
                let base_y = geom.y_for_string(s, x);
                let env = (t * PI).sin();
                let dy = env * max_px * 0.85 * ((t * 2.0 * PI) + sv.phase as f64 * 1.8).sin();
                if i == 0 {
                    ctx.move_to(x, base_y + dy);
                } else {
                    ctx.line_to(x, base_y + dy);
                }
            }
            ctx.set_stroke_style_str(&colors.accent_2);
            ctx.set_line_width(1.6);
            ctx.stroke();

            // Primary standing-wave string core
            ctx.begin_path();
            for i in 0..=segs {
                let t = i as f64 / segs as f64;
                let x = node_x + (x_end - node_x) * t;
                let base_y = geom.y_for_string(s, x);
                let env = (t * PI).sin();
                let dy = env * max_px * (sv.phase as f64).sin();
                if i == 0 {
                    ctx.move_to(x, base_y + dy);
                } else {
                    ctx.line_to(x, base_y + dy);
                }
            }
            ctx.set_stroke_style_str(&colors.accent_1);
            ctx.set_line_width(gauge.max(1.8));
            ctx.stroke();
        } else {
            ctx.begin_path();
            ctx.move_to(x_start, y_start);
            ctx.line_to(x_end, y_end);
            ctx.set_stroke_style_str(base_color);
            ctx.set_line_width(gauge);
            ctx.stroke();
        }
    }

    // Barre chord solid quadrilateral bar
    if let Some(ref b) = overlay.barre {
        if b.fret > 0 && b.fret <= cfg.max_fret {
            let bx = geom.x_center_for_fret(b.fret);
            let y1 = geom.y_for_string(b.from_string, bx);
            let y2 = geom.y_for_string(b.to_string, bx);
            let y_top = y1.min(y2);
            let bh = (y2 - y1).abs();
            ctx.set_fill_style_str(&colors.accent_1_dim);
            ctx.fill_rect(bx - 11.0, y_top - 10.0, 22.0, bh + 20.0);
            ctx.set_stroke_style_str(&colors.accent_1);
            ctx.set_line_width(2.0);
            ctx.stroke_rect(bx - 11.0, y_top - 10.0, 22.0, bh + 20.0);
        }
    }

    // Target anticipation frames (Trainer / Tab Player)
    let pulse = (time_sec * 5.0).sin().abs();
    for &(s, f) in &overlay.target_frets {
        if f > cfg.max_fret {
            continue;
        }
        let tx = geom.x_center_for_fret(f);
        let ty = geom.y_for_string(s, tx);
        let sz = 14.0 + pulse * 3.0;
        ctx.set_stroke_style_str(&colors.accent_2);
        ctx.set_line_width(2.2);
        ctx.stroke_rect(tx - sz, ty - sz, sz * 2.0, sz * 2.0);
    }

    // Interactive Scale / Chord / Triad Markers
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    for m in &overlay.markers {
        if m.fret > cfg.max_fret {
            continue;
        }
        let mx = geom.x_center_for_fret(m.fret);
        let my = geom.y_for_string(m.string_idx, mx);
        if m.is_root {
            draw_diamond(
                ctx,
                mx,
                my,
                12.5,
                &colors.accent_1,
                &colors.ink_primary,
                1.8,
            );
            ctx.set_fill_style_str(&colors.accent_1_ink);
            ctx.set_font("700 10px 'JetBrains Mono', monospace");
            let _ = ctx.fill_text(&m.label, mx, my + 0.5);
        } else if m.is_target || m.is_chord_tone {
            ctx.set_fill_style_str(&colors.accent_2);
            ctx.fill_rect(mx - 10.5, my - 10.5, 21.0, 21.0);
            ctx.set_stroke_style_str(&colors.ink_primary);
            ctx.set_line_width(1.5);
            ctx.stroke_rect(mx - 10.5, my - 10.5, 21.0, 21.0);
            ctx.set_fill_style_str(&colors.accent_2_ink);
            ctx.set_font("700 10px 'JetBrains Mono', monospace");
            let _ = ctx.fill_text(&m.label, mx, my + 0.5);
        } else {
            ctx.set_fill_style_str(&colors.bg_panel);
            ctx.fill_rect(mx - 9.5, my - 9.5, 19.0, 19.0);
            ctx.set_stroke_style_str(&colors.ink_primary);
            ctx.set_line_width(1.4);
            ctx.stroke_rect(mx - 9.5, my - 9.5, 19.0, 19.0);
            ctx.set_fill_style_str(&colors.ink_primary);
            ctx.set_font("700 9px 'JetBrains Mono', monospace");
            let _ = ctx.fill_text(&m.label, mx, my + 0.5);
        }
    }

    // Live Detected Pitch Expanding Double-Diamond Beacon + Cent Offset Chevrons
    if let Some(ref p) = telemetry.pitch {
        if let Some((s_idx, fret)) = tuning.preferred_position_for_midi(p.midi, cfg.max_fret) {
            let bx = geom.x_center_for_fret(fret);
            let by = geom.y_for_string(s_idx, bx);
            let in_tune = p.cents.abs() <= 5.0;
            let beacon_color = if in_tune { &colors.ok } else { &colors.accent_1 };
            let outer_r = 18.0 + ((time_sec * 6.0).sin() * 2.5);
            draw_diamond(ctx, bx, by, outer_r, "rgba(0,0,0,0)", beacon_color, 2.4);
            draw_diamond(ctx, bx, by, 13.0, beacon_color, &colors.ink_primary, 1.5);
            ctx.set_fill_style_str(if in_tune { "#050505" } else { &colors.accent_1_ink });
            ctx.set_font("700 10px 'JetBrains Mono', monospace");
            let _ = ctx.fill_text(p.pitch_class.name_sharp(), bx, by + 0.5);

            // Micro cent chevron above beacon
            if p.cents.abs() > 4.0 {
                let dir = if p.cents > 0.0 { 1.0 } else { -1.0 };
                let cx = bx + dir * 21.0;
                ctx.begin_path();
                ctx.move_to(cx, by - 6.0);
                ctx.line_to(cx + dir * 6.0, by);
                ctx.line_to(cx, by + 6.0);
                ctx.set_stroke_style_str(&colors.warn);
                ctx.set_line_width(2.0);
                ctx.stroke();
            }
        }
    }

    // Pointer Hover Reticle
    if let Some((hs, hf)) = overlay.hover_pos {
        if hf <= cfg.max_fret {
            let hx = geom.x_center_for_fret(hf);
            let hy = geom.y_for_string(hs, hx);
            ctx.set_stroke_style_str(&colors.ink_primary);
            ctx.set_line_width(1.5);
            ctx.stroke_rect(hx - 13.0, hy - 13.0, 26.0, 26.0);
            let pc = tuning.pitch_class_at(hs, hf);
            let iv = Interval::from_semitones(cfg.root_pc.interval_to(pc));
            let info = format!(
                "{} · {}",
                pc.name_sharp(),
                if cfg.show_intervals {
                    iv.short
                } else {
                    "CLICK"
                }
            );
            ctx.set_fill_style_str(&colors.ink_primary);
            ctx.fill_rect(hx - 32.0, (hy - 34.0).max(2.0), 64.0, 16.0);
            ctx.set_fill_style_str(&colors.bg_void);
            ctx.set_font("700 9px 'JetBrains Mono', monospace");
            let _ = ctx.fill_text(&info, hx, (hy - 26.0).max(10.0));
        }
    }
}

fn draw_diamond(
    ctx: &CanvasRenderingContext2d,
    cx: f64,
    cy: f64,
    r: f64,
    fill: &str,
    stroke: &str,
    lw: f64,
) {
    ctx.begin_path();
    ctx.move_to(cx, cy - r);
    ctx.line_to(cx + r, cy);
    ctx.line_to(cx, cy + r);
    ctx.line_to(cx - r, cy);
    ctx.close_path();
    if fill != "rgba(0,0,0,0)" {
        ctx.set_fill_style_str(fill);
        ctx.fill();
    }
    ctx.set_stroke_style_str(stroke);
    ctx.set_line_width(lw);
    ctx.stroke();
}
