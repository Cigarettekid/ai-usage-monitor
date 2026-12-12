//! Drawing: ring icons and the detail popup. All coordinates are DIPs.

use std::f32::consts::PI;

use aum_domain::{ProviderId, UtcMillis};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_FLAT,
    D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_CUSTOM, D2D1_DASH_STYLE_SOLID,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_LINE_JOIN_ROUND, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES1, D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, ID2D1DeviceContext, ID2D1SolidColorBrush, ID2D1StrokeStyle1,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_NO_WRAP, IDWriteFactory,
};
use windows::core::{HSTRING, w};
use windows_numerics::Vector2;

use crate::gfx::Gfx;
use crate::model::{self, Feed, Freshness, ProviderView};

// ---------------- theme ----------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeKind {
    Light,
    Dark,
    Glass,
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub kind: ThemeKind,
    pub dark: bool,
    pub surface: D2D1_COLOR_F,
    pub text: D2D1_COLOR_F,
    pub fill: D2D1_COLOR_F,
    pub warn: D2D1_COLOR_F,
}

const fn hex(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
        g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
        b: (rgb & 0xFF) as f32 / 255.0,
        a,
    }
}

fn alpha(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { a: c.a * a, ..c }
}

impl Theme {
    pub fn new(kind: ThemeKind, system_dark: bool) -> Self {
        let dark = match kind {
            ThemeKind::Light => false,
            ThemeKind::Dark => true,
            ThemeKind::Glass => system_dark,
        };
        let (surface, text, fill, warn) = if dark {
            (
                hex(0x1B1D22, 1.0),
                hex(0xF5F7FA, 1.0),
                hex(0x55ABFF, 1.0),
                hex(0xFFB547, 1.0),
            )
        } else {
            (
                hex(0xFFFFFF, 1.0),
                hex(0x172033, 1.0),
                hex(0x075CB5, 1.0),
                hex(0xA14F00, 1.0),
            )
        };
        Self {
            kind,
            dark,
            surface,
            text,
            fill,
            warn,
        }
    }
    fn muted(&self) -> D2D1_COLOR_F {
        alpha(self.text, 0.70)
    }
    fn track(&self) -> D2D1_COLOR_F {
        alpha(self.text, 0.16)
    }
}

// ---------------- primitives ----------------

pub struct Painter<'a> {
    pub dc: &'a ID2D1DeviceContext,
    pub gfx: &'a Gfx,
}

impl Painter<'_> {
    fn brush(&self, c: D2D1_COLOR_F) -> ID2D1SolidColorBrush {
        // SAFETY: brush creation on a live device context.
        unsafe { self.dc.CreateSolidColorBrush(&c, None).expect("brush") }
    }

    fn stroke(&self, round: bool, dashes: Option<&[f32]>) -> ID2D1StrokeStyle1 {
        let cap = if round {
            D2D1_CAP_STYLE_ROUND
        } else {
            D2D1_CAP_STYLE_FLAT
        };
        let props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: cap,
            endCap: cap,
            dashCap: cap,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 1.0,
            dashStyle: if dashes.is_some() {
                D2D1_DASH_STYLE_CUSTOM
            } else {
                D2D1_DASH_STYLE_SOLID
            },
            dashOffset: 0.0,
            transformType: D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
        };
        // SAFETY: factory call with stack properties.
        unsafe {
            self.gfx
                .d2d_factory
                .CreateStrokeStyle(&props, dashes)
                .expect("stroke")
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &self,
        s: &str,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        align: DWRITE_TEXT_ALIGNMENT,
        color: D2D1_COLOR_F,
        tabular: bool,
    ) {
        text_impl(
            self,
            w!("Segoe UI Variable Text"),
            s,
            size,
            weight,
            (x, y, w, h),
            align,
            color,
            tabular,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn icon(&self, glyph: char, size: f32, x: f32, y: f32, w: f32, h: f32, color: D2D1_COLOR_F) {
        text_impl(
            self,
            w!("Segoe Fluent Icons"),
            &glyph.to_string(),
            size,
            DWRITE_FONT_WEIGHT_NORMAL,
            (x, y, w, h),
            DWRITE_TEXT_ALIGNMENT_CENTER,
            color,
            false,
        );
    }

    fn round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: D2D1_COLOR_F) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: r,
            radiusY: r,
        };
        // SAFETY: drawing on an active target.
        unsafe { self.dc.FillRoundedRectangle(&rr, &self.brush(c)) }
    }

    #[allow(clippy::too_many_arguments)]
    fn round_rect_edge(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: D2D1_COLOR_F, sw: f32) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: r,
            radiusY: r,
        };
        // SAFETY: drawing on an active target.
        unsafe { self.dc.DrawRoundedRectangle(&rr, &self.brush(c), sw, None) }
    }

    fn circle(&self, cx: f32, cy: f32, r: f32, c: D2D1_COLOR_F) {
        let e = D2D1_ELLIPSE {
            point: Vector2 { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        // SAFETY: drawing on an active target.
        unsafe { self.dc.FillEllipse(&e, &self.brush(c)) }
    }

    fn ring(&self, cx: f32, cy: f32, r: f32, c: D2D1_COLOR_F, sw: f32, dashes: Option<&[f32]>) {
        let e = D2D1_ELLIPSE {
            point: Vector2 { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        let st = self.stroke(false, dashes);
        // SAFETY: drawing on an active target.
        unsafe { self.dc.DrawEllipse(&e, &self.brush(c), sw, &st) }
    }

    /// Clockwise arc from 12 o'clock covering `frac` of the circle.
    fn arc(&self, cx: f32, cy: f32, r: f32, frac: f32, c: D2D1_COLOR_F, sw: f32) {
        let frac = frac.clamp(0.0, 1.0);
        if frac <= 0.001 {
            return;
        }
        if frac >= 0.999 {
            self.ring(cx, cy, r, c, sw, None);
            return;
        }
        let a = -PI / 2.0 + frac * 2.0 * PI;
        let start = Vector2 { x: cx, y: cy - r };
        let end = Vector2 {
            x: cx + r * a.cos(),
            y: cy + r * a.sin(),
        };
        // SAFETY: geometry built and closed before use.
        unsafe {
            let geo = self.gfx.d2d_factory.CreatePathGeometry().expect("geometry");
            let sink = geo.Open().expect("sink");
            sink.BeginFigure(start, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: end,
                size: D2D_SIZE_F {
                    width: r,
                    height: r,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if frac > 0.5 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close().expect("close");
            self.dc
                .DrawGeometry(&geo, &self.brush(c), sw, &self.stroke(true, None));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn text_impl(
    p: &Painter,
    family: windows::core::PCWSTR,
    s: &str,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    (x, y, w, h): (f32, f32, f32, f32),
    align: DWRITE_TEXT_ALIGNMENT,
    color: D2D1_COLOR_F,
    tabular: bool,
) {
    let dw: &IDWriteFactory = &p.gfx.dwrite;
    let wide: Vec<u16> = s.encode_utf16().collect();
    // SAFETY: DirectWrite objects created and used on this thread only.
    unsafe {
        let fmt = dw
            .CreateTextFormat(
                family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                &HSTRING::from(""),
            )
            .expect("format");
        let _ = fmt.SetTextAlignment(align);
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        let layout = dw.CreateTextLayout(&wide, &fmt, w, h).expect("layout");
        if tabular {
            let typo = dw.CreateTypography().expect("typography");
            let _ = typo.AddFontFeature(DWRITE_FONT_FEATURE {
                nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                parameter: 1,
            });
            let _ = layout.SetTypography(
                &typo,
                DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: wide.len() as u32,
                },
            );
        }
        p.dc.DrawTextLayout(
            Vector2 { x, y },
            &layout,
            &p.brush(color),
            D2D1_DRAW_TEXT_OPTIONS_NONE,
        );
    }
}

// ---------------- rings ----------------

pub const RING_SIZE: f32 = 44.0;
pub const RING_GAP: f32 = 8.0;

/// What one ring icon shows. Values are the (possibly animating) displayed fractions.
pub struct RingSpec {
    pub provider: ProviderId,
    pub outer: Option<f32>,
    pub inner: Option<f32>,
    pub freshness: Freshness,
    pub outer_awaiting: bool,
    pub inner_awaiting: bool,
    pub selected: bool,
    pub pinned: bool,
}

pub fn monogram(p: ProviderId) -> &'static str {
    match p {
        ProviderId::Claude => "Cl",
        ProviderId::Codex => "Cx",
    }
}

pub fn draw_ring(p: &Painter, t: &Theme, y0: f32, spec: &RingSpec) {
    let (cx, cy) = (RING_SIZE / 2.0, y0 + RING_SIZE / 2.0);
    // Opaque disc so the rings stay legible over any wallpaper.
    p.circle(
        cx,
        cy,
        21.0,
        alpha(
            t.surface,
            if t.kind == ThemeKind::Glass {
                0.86
            } else {
                0.96
            },
        ),
    );
    p.ring(cx, cy, 21.0, alpha(t.text, 0.10), 1.0, None);
    let sw = 3.0;
    let r_outer = 21.0 - 1.5 - 1.5;
    let r_inner = r_outer - sw - 2.0;
    let muted = matches!(spec.freshness, Freshness::Stale);
    for (r, v, awaiting) in [
        (r_outer, spec.outer, spec.outer_awaiting),
        (r_inner, spec.inner, spec.inner_awaiting),
    ] {
        match v {
            Some(f) => {
                p.ring(cx, cy, r, t.track(), sw, None);
                let c = if muted || awaiting {
                    alpha(t.text, 0.42)
                } else {
                    t.fill
                };
                p.arc(cx, cy, r, f, c, sw);
            }
            // Missing data: broken neutral track.
            None => p.ring(cx, cy, r, alpha(t.text, 0.30), sw * 0.7, Some(&[1.2, 1.4])),
        }
    }
    let label = if spec.freshness == Freshness::Missing {
        "?"
    } else {
        monogram(spec.provider)
    };
    p.text(
        label,
        10.5,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        cx - 10.0,
        cy - 8.0,
        20.0,
        16.0,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        t.text,
        false,
    );
    if muted || spec.outer_awaiting || spec.inner_awaiting {
        // Clock badge, bottom right.
        p.circle(cx + 14.5, cy + 14.5, 6.5, t.surface);
        p.icon('\u{E823}', 9.0, cx + 8.0, cy + 8.0, 13.0, 13.0, t.text);
    }
    if spec.selected {
        p.ring(cx, cy, 21.8, alpha(t.fill, 0.85), 1.4, None);
    }
    if spec.pinned {
        p.circle(cx + 14.5, cy - 14.5, 6.5, t.fill);
        p.icon('\u{E840}', 8.0, cx + 8.0, cy - 21.0, 13.0, 13.0, t.surface);
    }
}

// ---------------- popup ----------------

pub const POPUP_W: f32 = 340.0;
const PAD: f32 = 16.0;

/// Margin around the panel for the drawn shadow (solid themes only).
pub fn shadow_margin(t: &Theme) -> f32 {
    if t.kind == ThemeKind::Glass {
        0.0
    } else {
        14.0
    }
}

pub fn draw_shell(p: &Painter, t: &Theme, w: f32, h: f32) {
    let m = shadow_margin(t);
    if t.kind == ThemeKind::Glass {
        // DWM system backdrop sits behind; add a tint so text stays crisp.
        p.round_rect(
            0.0,
            0.0,
            w,
            h,
            0.0,
            alpha(t.surface, if t.dark { 0.55 } else { 0.62 }),
        );
        return;
    }
    // One soft shadow approximated with stacked translucent rounded rects.
    for i in 0..7 {
        let g = i as f32 * 2.0;
        p.round_rect(
            m - g * 0.5,
            m - g * 0.5 + 3.0,
            w - 2.0 * m + g,
            h - 2.0 * m + g,
            16.0 + g * 0.5,
            D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.035,
            },
        );
    }
    p.round_rect(m, m, w - 2.0 * m, h - 2.0 * m, 16.0, t.surface);
    p.round_rect_edge(
        m + 0.5,
        m + 0.5,
        w - 2.0 * m - 1.0,
        h - 2.0 * m - 1.0,
        15.5,
        alpha(t.text, 0.12),
        1.0,
    );
}

pub struct PopupSpec<'a> {
    pub view: &'a ProviderView,
    pub now: UtcMillis,
    pub pinned: bool,
}

/// Height of the panel content in DIPs (excluding shadow margins).
pub fn popup_height(spec: &PopupSpec) -> f32 {
    layout(None, None, spec)
}

pub fn draw_content(p: &Painter, t: &Theme, spec: &PopupSpec) {
    layout(Some(p), Some(t), spec);
}

fn layout(p: Option<&Painter>, t: Option<&Theme>, spec: &PopupSpec) -> f32 {
    let m = t.map(shadow_margin).unwrap_or(0.0);
    let (x0, inner_w) = (m + PAD, POPUP_W - 2.0 * PAD);
    let mut y = m + PAD;
    let v = spec.view;
    let now = spec.now;
    let draw = |f: &dyn Fn(&Painter, &Theme)| {
        if let (Some(p), Some(t)) = (p, t) {
            f(p, t)
        }
    };

    // Header: provider · plan, status chip, pin glyph.
    let title = match v.observation() {
        Some(o) => format!("{} · {}", v.provider.name(), model::plan_text(o)),
        None => v.provider.name().to_string(),
    };
    let chip = model::chip_text(v, now);
    let fresh = model::freshness(v, now);
    draw(&|p, t| {
        let chip_w = 14.0 + chip.chars().count() as f32 * 6.4;
        let cx = x0 + inner_w - chip_w;
        let (bg, fg) = match fresh {
            Freshness::Live => (alpha(t.fill, 0.14), t.fill),
            Freshness::Stale => (alpha(t.warn, 0.16), t.warn),
            _ => (alpha(t.text, 0.08), t.muted()),
        };
        p.round_rect(cx, y + 1.0, chip_w, 20.0, 10.0, bg);
        p.text(
            &chip,
            12.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            cx,
            y + 1.0,
            chip_w,
            20.0,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            fg,
            true,
        );
        let mut title_w = inner_w - chip_w - 8.0;
        if spec.pinned {
            p.icon('\u{E840}', 12.0, cx - 22.0, y + 2.0, 18.0, 18.0, t.fill);
            title_w -= 22.0;
        }
        p.text(
            &title,
            16.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            x0,
            y,
            title_w,
            22.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            t.text,
            false,
        );
    });
    y += 22.0;
    let sub = model::subtitle(v, now);
    draw(&|p, t| {
        p.text(
            &sub,
            13.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            x0,
            y,
            inner_w,
            18.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            t.muted(),
            true,
        )
    });
    y += 18.0;

    match &v.feed {
        Feed::Ready(o) => {
            let rows = model::rows(o, now);
            if rows.is_empty() {
                y += 12.0;
                draw(&|p, t| {
                    p.text(
                        "Limit unavailable",
                        14.0,
                        DWRITE_FONT_WEIGHT_NORMAL,
                        x0,
                        y,
                        inner_w,
                        20.0,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                        t.text,
                        false,
                    )
                });
                y += 20.0;
            }
            for r in rows {
                y += 20.0;
                draw(&|p, t| {
                    p.text(
                        &r.label,
                        14.0,
                        DWRITE_FONT_WEIGHT_SEMI_BOLD,
                        x0,
                        y,
                        inner_w * 0.45,
                        20.0,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                        t.text,
                        false,
                    );
                    p.text(
                        &r.value,
                        14.0,
                        DWRITE_FONT_WEIGHT_NORMAL,
                        x0 + inner_w * 0.3,
                        y,
                        inner_w * 0.7,
                        20.0,
                        DWRITE_TEXT_ALIGNMENT_TRAILING,
                        t.text,
                        true,
                    );
                });
                y += 20.0 + 8.0;
                draw(&|p, t| {
                    p.round_rect(x0, y, inner_w, 6.0, 3.0, t.track());
                    let fw = (inner_w * (r.used as f32 / 100.0)).clamp(0.0, inner_w);
                    if fw > 0.5 {
                        let c = if r.awaiting || fresh == Freshness::Stale {
                            alpha(t.text, 0.42)
                        } else {
                            t.fill
                        };
                        p.round_rect(x0, y, fw.max(6.0), 6.0, 3.0, c);
                    }
                    if let Some(e) = r.elapsed {
                        // Two-tone elapsed tick extending above and below the bar.
                        let tx = x0 + inner_w * (e as f32 / 100.0);
                        p.round_rect(tx - 2.0, y - 5.0, 4.0, 16.0, 2.0, t.surface);
                        p.round_rect(tx - 1.0, y - 4.0, 2.0, 14.0, 1.0, t.text);
                    }
                });
                y += 6.0 + 8.0;
                draw(&|p, t| {
                    p.text(
                        &r.line1,
                        13.0,
                        DWRITE_FONT_WEIGHT_NORMAL,
                        x0,
                        y,
                        inner_w,
                        18.0,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                        t.muted(),
                        true,
                    )
                });
                y += 18.0;
                if !r.line2.is_empty() {
                    draw(&|p, t| {
                        p.text(
                            &r.line2,
                            13.0,
                            DWRITE_FONT_WEIGHT_NORMAL,
                            x0,
                            y,
                            inner_w,
                            18.0,
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                            t.muted(),
                            true,
                        )
                    });
                    y += 18.0;
                }
            }
        }
        Feed::Loading | Feed::Unavailable(_) => {}
    }

    // Footer: source, caveat, interaction hint.
    y += 16.0;
    let mut lines = model::footer(v);
    lines.push(if spec.pinned {
        "Click to unpin · Right-click for options".into()
    } else {
        "Click to pin · Right-click for options".into()
    });
    for (i, l) in lines.iter().enumerate() {
        let last = i + 1 == lines.len();
        if last {
            y += 6.0;
        }
        draw(&|p, t| {
            p.text(
                l,
                12.0,
                DWRITE_FONT_WEIGHT_NORMAL,
                x0,
                y,
                inner_w,
                16.0,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                if last { t.muted() } else { alpha(t.text, 0.62) },
                false,
            )
        });
        y += 16.0;
    }
    y + PAD - m
}
