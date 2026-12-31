pub mod fretboard;
pub mod telemetry;

use web_sys::window;

/// Reads live theme CSS variables so Canvas2D stays locked to Day/Night & accent presets.
#[derive(Clone, Debug)]
pub struct ThemeColors {
    pub bg_void: String,
    pub bg_panel: String,
    pub neck_bg: String,
    pub neck_edge: String,
    pub fret_wire: String,
    pub nut_fill: String,
    pub inlay_fill: String,
    pub string_base: String,
    pub string_wound: String,
    pub grid_line: String,
    pub ink_primary: String,
    pub ink_secondary: String,
    pub ink_muted: String,
    pub accent_1: String,
    pub accent_1_ink: String,
    pub accent_1_dim: String,
    pub accent_2: String,
    pub accent_2_ink: String,
    pub accent_2_dim: String,
    pub warn: String,
    pub danger: String,
    pub ok: String,
}

impl ThemeColors {
    pub fn from_dom() -> Self {
        let style = window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
            .and_then(|el| window().and_then(|w| w.get_computed_style(&el).ok().flatten()));
        let get = |name: &str, fallback: &str| -> String {
            style
                .as_ref()
                .and_then(|s| s.get_property_value(name).ok())
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| fallback.to_string())
        };
        Self {
            bg_void: get("--bg-void", "#050505"),
            bg_panel: get("--bg-panel", "#0e0e12"),
            neck_bg: get("--neck-bg", "#0c0c10"),
            neck_edge: get("--neck-edge", "#3d3d4f"),
            fret_wire: get("--fret-wire", "#68687e"),
            nut_fill: get("--nut-fill", "#fafafa"),
            inlay_fill: get("--inlay-fill", "#2c2c38"),
            string_base: get("--string-base", "#b8b8c8"),
            string_wound: get("--string-wound", "#d0d0de"),
            grid_line: get("--grid-line", "#1e1e28"),
            ink_primary: get("--ink-primary", "#fafafa"),
            ink_secondary: get("--ink-secondary", "#d4d4de"),
            ink_muted: get("--ink-muted", "#9898aa"),
            accent_1: get("--accent-1", "#c8ff00"),
            accent_1_ink: get("--accent-1-ink", "#050505"),
            accent_1_dim: get("--accent-1-dim", "rgba(200,255,0,0.16)"),
            accent_2: get("--accent-2", "#00e5ff"),
            accent_2_ink: get("--accent-2-ink", "#050505"),
            accent_2_dim: get("--accent-2-dim", "rgba(0,229,255,0.18)"),
            warn: get("--warn", "#ffb000"),
            danger: get("--danger", "#ff3b30"),
            ok: get("--ok", "#38e54d"),
        }
    }
}

/// Ensures canvas backing buffer matches CSS display size * devicePixelRatio.
pub fn sync_canvas_dpi(canvas: &web_sys::HtmlCanvasElement) -> (f64, f64, f64) {
    let rect = canvas.get_bounding_client_rect();
    let css_w = rect.width().max(320.0);
    let css_h = rect.height().max(120.0);
    let dpr = window().map(|w| w.device_pixel_ratio()).unwrap_or(1.0).clamp(1.0, 2.0);
    let target_w = (css_w * dpr).round() as u32;
    let target_h = (css_h * dpr).round() as u32;
    if canvas.width() != target_w {
        canvas.set_width(target_w);
    }
    if canvas.height() != target_h {
        canvas.set_height(target_h);
    }
    (css_w, css_h, dpr)
}
