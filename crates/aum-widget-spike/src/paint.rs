//! Drawing: ring icons, the detail popup and the context menu. All coordinates
//! are DIPs.

use std::f32::consts::PI;

use aum_domain::{ProviderId, UtcMillis};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_FLAT,
    D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_CUSTOM, D2D1_DASH_STYLE_SOLID,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_LINE_JOIN_ROUND, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES1, D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, ID2D1DeviceContext, ID2D1DeviceContext5, ID2D1SolidColorBrush,
    ID2D1StrokeStyle1, ID2D1SvgDocument,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, IDWriteFactory,
};
use windows::core::{HSTRING, Interface, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::gfx::Gfx;
use crate::logo::Logos;
use crate::model::{self, Feed, Freshness, ProviderView};
use crate::settings::{MarkerStyle, WarnStyle};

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
    pub accent: D2D1_COLOR_F,
    pub warn: D2D1_COLOR_F,
    pub danger: D2D1_COLOR_F,
}

/// Provider brand colors: Claude orange and OpenAI green.
pub const CLAUDE_ORANGE: D2D1_COLOR_F = hex(0xD97757, 1.0);
pub const OPENAI_GREEN: D2D1_COLOR_F = hex(0x10A37F, 1.0);
/// Antigravity's main colour (owner decision, I-016).
pub const STEEL_BLUE: D2D1_COLOR_F = hex(0x4682B4, 1.0);

const fn hex(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
        g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
        b: (rgb & 0xFF) as f32 / 255.0,
        a,
    }
}

pub fn alpha(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { a: c.a * a, ..c }
}

pub fn provider_color(p: ProviderId) -> D2D1_COLOR_F {
    match p {
        ProviderId::Claude => CLAUDE_ORANGE,
        ProviderId::Codex => OPENAI_GREEN,
        ProviderId::Gemini => STEEL_BLUE,
    }
}

impl Theme {
    pub fn new(kind: ThemeKind, system_dark: bool) -> Self {
        let dark = match kind {
            ThemeKind::Light => false,
            ThemeKind::Dark => true,
            ThemeKind::Glass => system_dark,
        };
        if dark {
            Self {
                kind,
                dark,
                surface: hex(0x1B1D22, 1.0),
                text: hex(0xF5F7FA, 1.0),
                accent: hex(0x55ABFF, 1.0),
                warn: hex(0xFFB547, 1.0),
                danger: hex(0xFF5A5F, 1.0),
            }
        } else {
            Self {
                kind,
                dark,
                surface: hex(0xFFFFFF, 1.0),
                text: hex(0x172033, 1.0),
                accent: hex(0x075CB5, 1.0),
                warn: hex(0xA14F00, 1.0),
                danger: hex(0xD92D20, 1.0),
            }
        }
    }
    pub fn muted(&self) -> D2D1_COLOR_F {
        alpha(self.text, 0.70)
    }
    pub fn track(&self) -> D2D1_COLOR_F {
        alpha(self.text, 0.14)
    }
}

// ---------------- primitives ----------------

pub struct Painter<'a> {
    pub dc: &'a ID2D1DeviceContext,
    pub gfx: &'a Gfx,
}

pub struct TextStyle {
    pub size: f32,
    pub weight: DWRITE_FONT_WEIGHT,
    pub align: DWRITE_TEXT_ALIGNMENT,
    pub color: D2D1_COLOR_F,
    pub tabular: bool,
}

impl TextStyle {
    pub fn new(size: f32, color: D2D1_COLOR_F) -> Self {
        Self {
            size,
            weight: DWRITE_FONT_WEIGHT_NORMAL,
            align: DWRITE_TEXT_ALIGNMENT_LEADING,
            color,
            tabular: false,
        }
    }
    pub fn semibold(mut self) -> Self {
        self.weight = DWRITE_FONT_WEIGHT_SEMI_BOLD;
        self
    }
    pub fn right(mut self) -> Self {
        self.align = DWRITE_TEXT_ALIGNMENT_TRAILING;
        self
    }
    pub fn center(mut self) -> Self {
        self.align = DWRITE_TEXT_ALIGNMENT_CENTER;
        self
    }
    pub fn tabular(mut self) -> Self {
        self.tabular = true;
        self
    }
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Painter<'_> {
    pub fn brush(&self, c: D2D1_COLOR_F) -> ID2D1SolidColorBrush {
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

    /// Draws text (trimmed with an ellipsis when too long); returns its width.
    pub fn text(&self, s: &str, r: Rect, st: &TextStyle) {
        self.text_in(w!("Segoe UI Variable Text"), s, r, st);
    }

    /// Like `text`, returning the drawn width.
    pub fn text_w(&self, s: &str, r: Rect, st: &TextStyle) -> f32 {
        self.text_in(w!("Segoe UI Variable Text"), s, r, st)
    }

    pub fn icon(&self, glyph: char, size: f32, r: Rect, color: D2D1_COLOR_F) {
        let st = TextStyle::new(size, color).center();
        self.text_in(w!("Segoe Fluent Icons"), &glyph.to_string(), r, &st);
    }

    fn text_in(&self, family: windows::core::PCWSTR, s: &str, r: Rect, st: &TextStyle) -> f32 {
        let dw: &IDWriteFactory = &self.gfx.dwrite;
        let wide: Vec<u16> = s.encode_utf16().collect();
        // SAFETY: DirectWrite objects created and used on this thread only.
        unsafe {
            let fmt = dw
                .CreateTextFormat(
                    family,
                    None,
                    st.weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    st.size,
                    &HSTRING::from(""),
                )
                .expect("format");
            let _ = fmt.SetTextAlignment(st.align);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(sign) = dw.CreateEllipsisTrimmingSign(&fmt) {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = fmt.SetTrimming(&trim, &sign);
            }
            let layout = dw.CreateTextLayout(&wide, &fmt, r.w, r.h).expect("layout");
            if st.tabular {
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
            self.dc.DrawTextLayout(
                Vector2 { x: r.x, y: r.y },
                &layout,
                &self.brush(st.color),
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut m);
            m.width.min(r.w)
        }
    }

    pub fn fill_round(&self, r: Rect, radius: f32, c: D2D1_COLOR_F) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: r.x,
                top: r.y,
                right: r.x + r.w,
                bottom: r.y + r.h,
            },
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: drawing on an active target.
        unsafe { self.dc.FillRoundedRectangle(&rr, &self.brush(c)) }
    }

    pub fn edge_round(&self, r: Rect, radius: f32, c: D2D1_COLOR_F, sw: f32) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: r.x,
                top: r.y,
                right: r.x + r.w,
                bottom: r.y + r.h,
            },
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: drawing on an active target.
        unsafe { self.dc.DrawRoundedRectangle(&rr, &self.brush(c), sw, None) }
    }

    pub fn circle(&self, cx: f32, cy: f32, r: f32, c: D2D1_COLOR_F) {
        let e = D2D1_ELLIPSE {
            point: Vector2 { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        // SAFETY: drawing on an active target.
        unsafe { self.dc.FillEllipse(&e, &self.brush(c)) }
    }

    pub fn ring(&self, cx: f32, cy: f32, r: f32, c: D2D1_COLOR_F, sw: f32, dashes: Option<&[f32]>) {
        let e = D2D1_ELLIPSE {
            point: Vector2 { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        let st = self.stroke(false, dashes);
        // SAFETY: drawing on an active target.
        unsafe { self.dc.DrawEllipse(&e, &self.brush(c), sw, &st) }
    }

    /// Straight line; `round` gives round caps, otherwise flat.
    pub fn line(&self, a: (f32, f32), b: (f32, f32), c: D2D1_COLOR_F, sw: f32, round: bool) {
        // SAFETY: drawing on an active target.
        unsafe {
            self.dc.DrawLine(
                Vector2 { x: a.0, y: a.1 },
                Vector2 { x: b.0, y: b.1 },
                &self.brush(c),
                sw,
                &self.stroke(round, None),
            )
        }
    }

    /// Clockwise arc from 12 o'clock covering `frac` of the circle.
    pub fn arc(&self, cx: f32, cy: f32, r: f32, frac: f32, c: D2D1_COLOR_F, sw: f32) {
        let frac = frac.clamp(0.0, 1.0);
        if frac <= 0.002 {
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

    /// Draws an SVG mark into a `size` square at (x, y).
    pub fn svg(&self, doc: &ID2D1SvgDocument, x: f32, y: f32, size: f32) {
        // SAFETY: transform saved and restored around the draw.
        unsafe {
            let Ok(dc5) = self.dc.cast::<ID2D1DeviceContext5>() else {
                return;
            };
            let mut old = Matrix3x2::default();
            self.dc.GetTransform(&mut old);
            let _ = doc.SetViewportSize(D2D_SIZE_F {
                width: size,
                height: size,
            });
            self.dc.SetTransform(&(Matrix3x2::translation(x, y) * old));
            dc5.DrawSvgDocument(doc);
            self.dc.SetTransform(&old);
        }
    }
}

pub fn logo_for<'a>(logos: &'a Logos, p: ProviderId, t: &Theme) -> Option<&'a ID2D1SvgDocument> {
    match p {
        ProviderId::Claude => logos.claude.as_ref(),
        ProviderId::Codex => {
            if t.dark {
                logos.codex_on_dark.as_ref()
            } else {
                logos.codex_on_light.as_ref()
            }
        }
        ProviderId::Gemini => logos.gemini.as_ref(),
    }
}

/// Usage color: the provider's brand color (kept at every level, I-004m C4), red
/// only for the optional full-arc warning style, grey when the reading is stale
/// or awaiting a post-reset confirmation.
pub fn level_color(t: &Theme, provider: ProviderId, warn_full: bool, muted: bool) -> D2D1_COLOR_F {
    if muted {
        alpha(t.text, 0.42)
    } else if warn_full {
        t.danger
    } else {
        provider_color(provider)
    }
}

// ---------------- rings ----------------

pub const RING_SIZE: f32 = 44.0;
pub const RING_GAP: f32 = 8.0;
/// Transparent margin around each ring layer (in RING_SIZE units) so nothing
/// drawn near the edge, such as the hover halo, is ever cut by the bitmap bounds.
pub const RING_BLEED: f32 = 4.0;
/// Ring layer side including the bleed on both sides.
pub const RING_LAYER: f32 = RING_SIZE + 2.0 * RING_BLEED;

/// Runs `f` with the origin moved inside the bleed margin.
fn bled(p: &Painter, f: impl FnOnce()) {
    // SAFETY: transform saved and restored around the draw.
    unsafe {
        let mut old = Matrix3x2::default();
        p.dc.GetTransform(&mut old);
        p.dc.SetTransform(&(Matrix3x2::translation(RING_BLEED, RING_BLEED) * old));
        f();
        p.dc.SetTransform(&old);
    }
}

/// Hover/selection emphasis: a soft brand-tinted halo that fades to nothing
/// outside the disc (no hard border). Drawn once into its own cached layer and
/// faded in and out by the compositor.
pub fn draw_ring_halo(p: &Painter, t: &Theme, provider: ProviderId) {
    bled(p, || {
        let (cx, cy) = (RING_SIZE / 2.0, RING_SIZE / 2.0);
        let peak = if t.dark { 0.30 } else { 0.24 };
        let steps = 9;
        for k in 0..steps {
            let u = k as f32 / steps as f32;
            let a = peak * (1.0 - u) * (1.0 - u);
            p.ring(
                cx,
                cy,
                21.2 + u * 3.0,
                alpha(provider_color(provider), a),
                0.45,
                None,
            );
        }
    });
}

/// One track of a ring: drawn when the limit exists, broken when it is missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Present,
    Missing,
}

/// The static layer of one ring: disc, tracks, logo and badges. Drawn once per
/// change of this spec (or theme, size, DPI) and cached; hover scaling transforms
/// the cached bitmap in the compositor, so the logo is never re-rendered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticSpec {
    pub provider: ProviderId,
    pub tracks: [Track; 2],
    /// No reading yet: quiet logo with tracks, no arcs and no "?".
    pub loading: bool,
    /// The provider reported that it cannot supply a reading.
    pub unavailable: bool,
}

/// The arc layer: displayed consumed fractions (possibly mid-animation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcSpec {
    pub provider: ProviderId,
    pub values: [Option<f32>; 2],
    pub muted: [bool; 2],
    /// At or above the warning threshold (true reading, not the animated value).
    pub warn: [bool; 2],
    pub style: WarnStyle,
    /// Badges sit in the arc layer, above the arcs, so an arc never covers them.
    pub badge_clock: bool,
    pub pinned: bool,
    /// Displayed elapsed-cycle fractions (possibly mid-animation); `None` hides
    /// the marker (no trusted cycle, awaiting a reset, or no limit).
    pub marks: [Option<f32>; 2],
    /// Marker looks drawn on top of each other: the outgoing style fading out and
    /// the current style fading in while the style or visibility changes.
    pub looks: [Option<MarkLook>; 2],
}

/// One marker style at an opacity (for the style crossfade).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkLook {
    pub style: MarkerStyle,
    pub alpha: f32,
}

pub fn monogram(p: ProviderId) -> &'static str {
    match p {
        ProviderId::Claude => "Cl",
        ProviderId::Codex => "Cx",
        ProviderId::Gemini => "Gm",
    }
}

const STROKE: f32 = 3.2;

fn radii() -> [f32; 2] {
    let r_outer = 21.0 - 1.4 - STROKE / 2.0;
    [r_outer, r_outer - STROKE - 1.8]
}

/// Static layer centered in a RING_SIZE square at the origin.
pub fn draw_ring_static(p: &Painter, t: &Theme, logos: &Logos, spec: &StaticSpec) {
    bled(p, || draw_ring_static_inner(p, t, logos, spec));
}

fn draw_ring_static_inner(p: &Painter, t: &Theme, logos: &Logos, spec: &StaticSpec) {
    let (cx, cy) = (RING_SIZE / 2.0, RING_SIZE / 2.0);
    let disc = alpha(
        t.surface,
        if t.kind == ThemeKind::Glass {
            0.88
        } else {
            0.97
        },
    );
    p.circle(cx, cy, 21.0, disc);
    p.ring(cx, cy, 21.0, alpha(t.text, 0.10), 1.0, None);
    for (r, track) in radii().into_iter().zip(spec.tracks) {
        match track {
            Track::Present => p.ring(cx, cy, r, t.track(), STROKE, None),
            // Missing data: broken neutral track, never a 0% arc.
            Track::Missing => p.ring(
                cx,
                cy,
                r,
                alpha(t.text, if spec.loading { 0.18 } else { 0.30 }),
                STROKE * 0.7,
                Some(&[1.2, 1.4]),
            ),
        }
    }
    let size = 15.0;
    match (spec.unavailable, logo_for(logos, spec.provider, t)) {
        (true, _) => p.text(
            "?",
            rect(cx - 10.0, cy - 9.0, 20.0, 18.0),
            &TextStyle::new(13.0, t.text).semibold().center(),
        ),
        (false, Some(doc)) => p.svg(doc, cx - size / 2.0, cy - size / 2.0, size),
        (false, None) => p.text(
            monogram(spec.provider),
            rect(cx - 10.0, cy - 8.0, 20.0, 16.0),
            &TextStyle::new(10.5, t.text).semibold().center(),
        ),
    }
}

/// Arc layer: consumed arcs clockwise from 12 o'clock in the brand color, with
/// a small red end-cap dot at or above the warning threshold (C4).
pub fn draw_ring_arcs(p: &Painter, t: &Theme, spec: &ArcSpec) {
    bled(p, || draw_ring_arcs_inner(p, t, spec));
}

fn draw_ring_arcs_inner(p: &Painter, t: &Theme, spec: &ArcSpec) {
    let (cx, cy) = (RING_SIZE / 2.0, RING_SIZE / 2.0);
    for (k, r) in radii().into_iter().enumerate() {
        let Some(f) = spec.values[k] else { continue };
        let warn = spec.warn[k] && !spec.muted[k];
        let full = warn && spec.style == WarnStyle::FullArc;
        p.arc(
            cx,
            cy,
            r,
            f,
            level_color(t, spec.provider, full, spec.muted[k]),
            STROKE,
        );
        if warn && spec.style == WarnStyle::EndCap && f > 0.002 {
            let a = -PI / 2.0 + f.clamp(0.0, 1.0) * 2.0 * PI;
            let (ex, ey) = (cx + r * a.cos(), cy + r * a.sin());
            p.circle(ex, ey, STROKE * 0.5 + 0.9, t.surface);
            p.circle(ex, ey, STROKE * 0.5 + 0.2, t.danger);
        }
    }
    // Elapsed markers above the arcs and end caps, below the badges.
    for (k, r) in radii().into_iter().enumerate() {
        let Some(f) = spec.marks[k] else { continue };
        for look in spec.looks.iter().flatten() {
            draw_marker(p, t, cx, cy, r, f, look.style, look.alpha, spec.muted[k]);
        }
    }
    // Badges last: always on top of the arcs.
    if spec.badge_clock {
        p.circle(cx + 14.5, cy + 14.5, 6.5, t.surface);
        p.icon(
            '\u{E823}',
            9.0,
            rect(cx + 8.0, cy + 8.0, 13.0, 13.0),
            t.text,
        );
    }
    if spec.pinned {
        p.circle(cx + 14.5, cy - 14.5, 7.3, t.surface);
        p.circle(cx + 14.5, cy - 14.5, 6.5, provider_color(spec.provider));
        p.icon(
            '\u{E840}',
            8.0,
            rect(cx + 8.0, cy - 21.0, 13.0, 13.0),
            hex(0xFFFFFF, 1.0),
        );
    }
}

/// How far a radial tick reaches past the stroke on each side. Kept below half
/// the 1.8 DIP gap between the rings so two ticks at one angle never touch, and
/// inside the 21 DIP disc so the hover halo margin is unaffected.
const TICK_REACH: f32 = 0.8;

/// One elapsed-cycle marker at `frac` of ring radius `r`, clockwise from 12
/// o'clock. Every style is two-tone, a surface-colored outline under a line or
/// dot in the text color, so it reads on the brand arc, on the empty track and
/// on all three themes. Public for the Settings preview.
#[allow(clippy::too_many_arguments)]
pub fn draw_marker(
    p: &Painter,
    t: &Theme,
    cx: f32,
    cy: f32,
    r: f32,
    frac: f32,
    style: MarkerStyle,
    opacity: f32,
    muted: bool,
) {
    if opacity <= 0.001 {
        return;
    }
    let a = -PI / 2.0 + frac.clamp(0.0, 1.0) * 2.0 * PI;
    let (ux, uy) = (a.cos(), a.sin());
    let at = |rad: f32| (cx + rad * ux, cy + rad * uy);
    let edge = alpha(t.surface, opacity);
    let ink = alpha(t.text, opacity * if muted { 0.55 } else { 1.0 });
    let half = STROKE / 2.0;
    match style {
        MarkerStyle::Tick => {
            let (r0, r1) = (r - half - TICK_REACH, r + half + TICK_REACH);
            p.line(at(r0 - 0.2), at(r1 + 0.2), edge, 3.0, false);
            p.line(at(r0), at(r1), ink, 1.3, false);
        }
        MarkerStyle::Dot => {
            let (x, y) = at(r);
            p.circle(x, y, half + 0.7, edge);
            p.circle(x, y, half - 0.3, ink);
        }
        MarkerStyle::Cutout => {
            // A notch in the stroke only (nothing beyond it), with a hairline.
            p.line(at(r - half - 0.1), at(r + half + 0.1), edge, 3.0, false);
            p.line(at(r - half + 0.4), at(r + half - 0.4), ink, 1.1, false);
        }
    }
}

// ---------------- popup ----------------

pub const POPUP_W: f32 = 340.0;
const PAD: f32 = 16.0;

/// Margin around panels for the drawn shadow (solid themes only).
pub fn shadow_margin(t: &Theme) -> f32 {
    if t.kind == ThemeKind::Glass {
        0.0
    } else {
        16.0
    }
}

/// Panel background with one soft shadow (or a tint over the DWM backdrop).
pub fn draw_panel(p: &Painter, t: &Theme, w: f32, h: f32, radius: f32) {
    let m = shadow_margin(t);
    if t.kind == ThemeKind::Glass {
        p.fill_round(
            rect(0.0, 0.0, w, h),
            0.0,
            alpha(t.surface, if t.dark { 0.55 } else { 0.62 }),
        );
        return;
    }
    let shadow = if t.dark { 0.07 } else { 0.035 };
    for i in 0..8 {
        let g = i as f32 * 2.0;
        p.fill_round(
            rect(
                m - g * 0.5,
                m - g * 0.5 + 4.0,
                w - 2.0 * m + g,
                h - 2.0 * m + g,
            ),
            radius + g * 0.5,
            D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: shadow,
            },
        );
    }
    p.fill_round(rect(m, m, w - 2.0 * m, h - 2.0 * m), radius, t.surface);
    p.edge_round(
        rect(m + 0.5, m + 0.5, w - 2.0 * m - 1.0, h - 2.0 * m - 1.0),
        radius - 0.5,
        alpha(t.text, 0.12),
        1.0,
    );
}

pub struct PopupSpec<'a> {
    pub view: &'a ProviderView,
    pub now: UtcMillis,
    pub pinned: bool,
    /// Displayed bar fractions for the five-hour and weekly rows while their rings
    /// animate (bars stay in step with the arcs); `None` draws the reading itself.
    pub bars: [Option<f32>; 2],
    /// Displayed elapsed-tick fractions while the ring markers animate; `None`
    /// draws the true elapsed position.
    pub ticks: [Option<f32>; 2],
    pub warn_at: f64,
    pub warn_style: WarnStyle,
    /// Refresh cadence for the footer, e.g. "every 5 min" or "manual only".
    pub every: &'a str,
}

/// Height of the panel content in DIPs (excluding shadow margins).
pub fn popup_height(spec: &PopupSpec) -> f32 {
    layout(None, spec)
}

pub fn draw_content(p: &Painter, t: &Theme, logos: &Logos, spec: &PopupSpec) {
    layout(Some((p, t, logos)), spec);
}

const PIN_HEIGHT: f32 = 30.0;

fn pin_rect(m: f32, panel_height: f32) -> Rect {
    rect(
        m + POPUP_W - PAD - 76.0,
        m + panel_height - PAD - PIN_HEIGHT,
        76.0,
        PIN_HEIGHT,
    )
}

pub fn pin_hit(t: &Theme, height: f32, x: f32, y: f32) -> bool {
    let m = shadow_margin(t);
    let r = pin_rect(m, height - 2.0 * m);
    (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y)
}

fn layout(ctx: Option<(&Painter, &Theme, &Logos)>, spec: &PopupSpec) -> f32 {
    let m = ctx.map(|(_, t, _)| shadow_margin(t)).unwrap_or(0.0);
    let (x0, inner_w) = (m + PAD, POPUP_W - 2.0 * PAD);
    let mut y = m + PAD;
    let v = spec.view;
    let now = spec.now;
    let draw = |f: &dyn Fn(&Painter, &Theme, &Logos)| {
        if let Some((p, t, l)) = ctx {
            f(p, t, l)
        }
    };

    // Header: mark, provider · plan, pin glyph, status chip.
    let title = v.provider.name().to_string();
    let plan = v.observation().map(model::plan_text).unwrap_or_default();
    let chip = model::chip_text(v, now);
    let fresh = model::freshness(v, now);
    draw(&|p, t, logos| {
        let chip_w = 16.0 + chip.chars().count() as f32 * 6.4;
        let cx = x0 + inner_w - chip_w;
        let (bg, fg) = match fresh {
            Freshness::Live => (
                alpha(provider_color(v.provider), 0.16),
                provider_color(v.provider),
            ),
            Freshness::Stale => (alpha(t.warn, 0.16), t.warn),
            _ => (alpha(t.text, 0.08), t.muted()),
        };
        p.fill_round(rect(cx, y + 1.0, chip_w, 20.0), 10.0, bg);
        p.text(
            &chip,
            rect(cx, y + 1.0, chip_w, 20.0),
            &TextStyle::new(12.0, fg).semibold().center().tabular(),
        );
        let mut tx = x0;
        if let Some(doc) = logo_for(logos, v.provider, t) {
            p.svg(doc, x0, y + 3.0, 16.0);
            tx += 24.0;
        }
        let mut title_w = x0 + inner_w - chip_w - 8.0 - tx;
        if spec.pinned {
            p.icon(
                '\u{E840}',
                12.0,
                rect(cx - 22.0, y + 2.0, 18.0, 18.0),
                provider_color(v.provider),
            );
            title_w -= 22.0;
        }
        let name_w = p.text_w(
            &title,
            rect(tx, y, title_w, 22.0),
            &TextStyle::new(16.0, t.text).semibold(),
        );
        let plan_x = tx + name_w + 8.0;
        let plan_w = tx + title_w - plan_x;
        if !plan.is_empty() && plan_w > 24.0 {
            p.text(
                &plan,
                rect(plan_x, y + 1.0, plan_w, 22.0),
                &TextStyle::new(13.0, t.muted()),
            );
        }
    });
    y += 22.0;
    let sub = model::subtitle(v, now);
    draw(&|p, t, _| {
        p.text(
            &sub,
            rect(x0, y, inner_w, 18.0),
            &TextStyle::new(13.0, t.muted()).tabular(),
        )
    });
    y += 18.0;

    if let Feed::Ready(o) = &v.feed {
        let rows = model::rows(o, now);
        if rows.is_empty() && v.unavailable.is_empty() {
            y += 12.0;
            draw(&|p, t, _| {
                p.text(
                    "Limit unavailable",
                    rect(x0, y, inner_w, 20.0),
                    &TextStyle::new(14.0, t.text),
                )
            });
            y += 20.0;
        }
        for (ri, r) in rows.into_iter().enumerate() {
            let warn = spec.warn_style != WarnStyle::Off
                && r.used >= spec.warn_at
                && !r.awaiting
                && fresh != Freshness::Stale;
            y += 20.0;
            draw(&|p, t, _| {
                p.text(
                    &r.label,
                    rect(x0, y, inner_w * 0.45, 20.0),
                    &TextStyle::new(14.0, t.text).semibold(),
                );
                // Warning text, never color alone.
                let (value, color) = if warn {
                    (format!("High · {}", r.value), t.danger)
                } else {
                    (r.value.clone(), t.text)
                };
                p.text(
                    &value,
                    rect(x0 + inner_w * 0.25, y, inner_w * 0.75, 20.0),
                    &TextStyle::new(14.0, color).right().tabular(),
                );
            });
            let shown = spec
                .bars
                .get(ri)
                .copied()
                .flatten()
                .unwrap_or(r.used as f32 / 100.0);
            y += 28.0;
            draw(&|p, t, _| {
                p.fill_round(rect(x0, y, inner_w, 6.0), 3.0, t.track());
                let fw = (inner_w * shown).clamp(0.0, inner_w);
                if fw > 0.5 {
                    let c = level_color(
                        t,
                        v.provider,
                        warn && spec.warn_style == WarnStyle::FullArc,
                        r.awaiting || fresh == Freshness::Stale,
                    );
                    p.fill_round(rect(x0, y, fw.max(6.0), 6.0), 3.0, c);
                }
                let tick = spec.ticks.get(ri).copied().flatten();
                if let Some(e) = r.elapsed.map(|e| tick.unwrap_or(e as f32 / 100.0)) {
                    // Two-tone elapsed tick extending above and below the bar.
                    let tx = x0 + inner_w * e.clamp(0.0, 1.0);
                    p.fill_round(rect(tx - 2.0, y - 5.0, 4.0, 16.0), 2.0, t.surface);
                    p.fill_round(rect(tx - 1.0, y - 4.0, 2.0, 14.0), 1.0, t.text);
                }
            });
            y += 14.0;
            draw(&|p, t, _| {
                p.text(
                    &r.line1,
                    rect(x0, y, inner_w, 18.0),
                    &TextStyle::new(13.0, t.muted()).tabular(),
                )
            });
            y += 18.0;
            if !r.line2.is_empty() {
                draw(&|p, t, _| {
                    p.text(
                        &r.line2,
                        rect(x0, y, inner_w, 18.0),
                        &TextStyle::new(13.0, t.muted()).tabular(),
                    )
                });
                y += 18.0;
            }
        }
        // Listed by the provider without a usable value: named, never drawn as 0%.
        for label in &v.unavailable {
            y += 20.0;
            draw(&|p, t, _| {
                p.text(
                    label,
                    rect(x0, y, inner_w * 0.6, 20.0),
                    &TextStyle::new(14.0, t.text).semibold(),
                );
                p.text(
                    "Unavailable",
                    rect(x0 + inner_w * 0.4, y, inner_w * 0.6, 20.0),
                    &TextStyle::new(14.0, t.muted()).right(),
                );
            });
            y += 20.0;
        }
    }

    y += 16.0;
    for line in model::footer(v, spec.every) {
        draw(&|p, t, _| {
            p.text(
                &line,
                rect(x0, y, inner_w, 16.0),
                &TextStyle::new(12.0, alpha(t.text, 0.62)),
            )
        });
        y += 16.0;
    }
    y += 10.0;
    draw(&|p, t, _| {
        let r = pin_rect(m, y - m + PIN_HEIGHT + PAD);
        p.text(
            "Options: tray icon (right-click)",
            rect(x0, y, inner_w - r.w, PIN_HEIGHT),
            &TextStyle::new(12.0, t.muted()),
        );
        let bg = if spec.pinned {
            alpha(provider_color(v.provider), 0.22)
        } else {
            alpha(t.text, 0.10)
        };
        p.fill_round(r, 10.0, bg);
        p.text(
            if spec.pinned { "Unpin" } else { "Pin" },
            r,
            &TextStyle::new(13.0, t.text).semibold().center(),
        );
    });
    y += PIN_HEIGHT;
    y + PAD - m
}
