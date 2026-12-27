//! Custom context menu (owner request: modern, themed, not the Windows default).
//! Model, layout, hit testing and drawing; the window lives in main.rs.

use crate::paint::{
    Painter, Rect, TextStyle, Theme, ThemeKind, alpha, draw_marker, draw_panel, rect, shadow_margin,
};
use crate::settings::MarkerStyle;

pub const MENU_W: f32 = 304.0;
/// The ring's right-click quick menu is narrower.
pub const RING_MENU_W: f32 = 228.0;

/// Panel width in DIPs for a page, excluding shadow margins.
pub fn width(page: Page) -> f32 {
    match page {
        Page::Ring(_) => RING_MENU_W,
        _ => MENU_W,
    }
}
const PAD: f32 = 6.0;
const ITEM_H: f32 = 36.0;
const SEG_H: f32 = 44.0;
const SEP_H: f32 = 9.0;
const NOTE_H: f32 = 24.0;
const LABEL_H: f32 = 26.0;
/// Marker style picker: a small ring preview above each label.
const PICK_H: f32 = 74.0;
const RADIUS: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Settings,
    Demo,
    /// Right-click on a ring: quick actions for that provider.
    Ring(aum_domain::ProviderId),
}

/// Owner review scenarios for `--motion-demo` (simulated data only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    Launch,
    SmallUpdate,
    LargeUpdate,
    Burst,
    ConfirmedReset,
    ExpectedReset,
    Warning,
    RemoveAdd,
    Theme,
    Fullscreen,
    RefreshOne,
    RapidRefresh,
    MarkerCycle,
    TimePasses,
}

impl Scenario {
    pub const ALL: [Scenario; 14] = [
        Scenario::Launch,
        Scenario::SmallUpdate,
        Scenario::LargeUpdate,
        Scenario::Burst,
        Scenario::ConfirmedReset,
        Scenario::ExpectedReset,
        Scenario::Warning,
        Scenario::RemoveAdd,
        Scenario::Theme,
        Scenario::Fullscreen,
        Scenario::RefreshOne,
        Scenario::RapidRefresh,
        Scenario::MarkerCycle,
        Scenario::TimePasses,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Scenario::Launch => "Launch reveal",
            Scenario::SmallUpdate => "Small usage update",
            Scenario::LargeUpdate => "Large usage update",
            Scenario::Burst => "Burst of readings (retarget)",
            Scenario::ConfirmedReset => "Confirmed reset",
            Scenario::ExpectedReset => "Expected reset (no move)",
            Scenario::Warning => "Cross the warning threshold",
            Scenario::RemoveAdd => "Remove or add a provider",
            Scenario::Theme => "Next theme (crossfade)",
            Scenario::Fullscreen => "Fullscreen hide and restore",
            Scenario::RefreshOne => "Manual refresh of one ring",
            Scenario::RapidRefresh => "Rapid repeated refresh",
            Scenario::MarkerCycle => "Next elapsed marker style",
            Scenario::TimePasses => "Time passes (markers move)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    RefreshClaude,
    RefreshCodex,
    RefreshGemini,
    /// Refresh one provider from its ring menu and replay its launch reveal.
    RefreshRing(aum_domain::ProviderId),
    Simulate,
    Theme(ThemeKind),
    Size(u32),
    Page(Page),
    Motion(crate::motion::MotionMode),
    Warn(crate::settings::WarnStyle),
    ClaudeEvery(crate::settings::Interval),
    CodexEvery(crate::settings::Interval),
    GeminiEvery(crate::settings::Interval),
    /// Select the typed-minutes interval for a provider.
    Custom(aum_domain::ProviderId),
    /// −/+ on the typed minutes.
    Step(aum_domain::ProviderId, i32),
    /// Focus the minutes field for typing.
    Edit(aum_domain::ProviderId),
    ToggleSnap,
    ToggleLowResource,
    ToggleFollowWindows,
    ToggleMarkers,
    Marker(MarkerStyle),
    Demo(Scenario),
    DemoReplay,
    DemoStop,
    ToggleDemoOverride,
    ToggleWidget,
    Quit,
}

impl Action {
    /// Settings and navigation keep the menu open; everything else closes it.
    pub fn keeps_menu(self) -> bool {
        matches!(
            self,
            Action::Page(_)
                | Action::Theme(_)
                | Action::Size(_)
                | Action::Motion(_)
                | Action::Warn(_)
                | Action::ClaudeEvery(_)
                | Action::CodexEvery(_)
                | Action::GeminiEvery(_)
                | Action::Custom(_)
                | Action::Step(..)
                | Action::Edit(_)
                | Action::ToggleSnap
                | Action::ToggleLowResource
                | Action::ToggleFollowWindows
                | Action::ToggleMarkers
                | Action::Marker(_)
                | Action::ToggleDemoOverride
        )
    }
}

#[derive(Clone, Debug)]
pub enum Row {
    Item {
        icon: char,
        label: String,
        action: Action,
        enabled: bool,
        toggle: Option<bool>,
        danger: bool,
    },
    Segmented {
        options: Vec<(String, Action, bool)>,
    },
    /// "Every [−] [ 30 ] [+] min": segments 0 = −, 1 = field, 2 = +.
    Stepper {
        label: String,
        value: String,
        editing: bool,
        actions: [Action; 3],
    },
    /// Segmented choice of marker style, each segment with a live preview.
    Markers {
        options: Vec<(MarkerStyle, Action, bool)>,
        /// Previews drawn dimmed when markers are switched off.
        enabled: bool,
    },
    Label(String),
    Note(String),
    /// A note drawn in the danger color.
    Warn(String),
    Separator,
}

/// A hit or hover target: row index and, for segmented rows, the segment.
pub type Target = (usize, Option<usize>);

fn row_h(r: &Row) -> f32 {
    match r {
        Row::Item { .. } => ITEM_H,
        Row::Segmented { .. } => SEG_H,
        Row::Markers { .. } => PICK_H,
        Row::Label(_) => LABEL_H,
        Row::Note(_) | Row::Warn(_) => NOTE_H,
        Row::Stepper { .. } => ITEM_H,
        Row::Separator => SEP_H,
    }
}

/// Panel height in DIPs, excluding shadow margins.
pub fn height(rows: &[Row]) -> f32 {
    2.0 * PAD + rows.iter().map(row_h).sum::<f32>()
}

fn row_rects(rows: &[Row], m: f32, w: f32) -> Vec<Rect> {
    let mut y = m + PAD;
    rows.iter()
        .map(|r| {
            let h = row_h(r);
            let out = rect(m + PAD, y, w - 2.0 * PAD, h);
            y += h;
            out
        })
        .collect()
}

/// −, field and + boxes of a stepper row, right-aligned before the unit.
fn stepper_rects(r: Rect) -> [Rect; 3] {
    let (b, f, gap, unit) = (28.0, 60.0, 6.0, 34.0);
    let right = r.x + r.w - unit;
    let y = r.y + (r.h - b) / 2.0;
    let plus = rect(right - b, y, b, b);
    let field = rect(plus.x - gap - f, y, f, b);
    let minus = rect(field.x - gap - b, y, b, b);
    [minus, field, plus]
}

/// Segment boxes, widths weighted by label length so long labels get room.
fn segment_rects(r: Rect, options: &[(String, Action, bool)]) -> Vec<Rect> {
    let inner = rect(r.x + 8.0, r.y + 6.0, r.w - 16.0, r.h - 12.0);
    let weights: Vec<f32> = options
        .iter()
        .map(|o| o.0.chars().count().max(2) as f32 + 3.0)
        .collect();
    let total: f32 = weights.iter().sum();
    let mut x = inner.x + 2.0;
    weights
        .iter()
        .map(|wt| {
            let w = (inner.w - 4.0) * wt / total;
            let out = rect(x, inner.y + 2.0, w, inner.h - 4.0);
            x += w;
            out
        })
        .collect()
}

/// Equal-width segment boxes for the marker picker.
fn pick_rects(r: Rect, n: usize) -> Vec<Rect> {
    let inner = rect(r.x + 8.0, r.y + 6.0, r.w - 16.0, r.h - 12.0);
    let w = (inner.w - 4.0) / n.max(1) as f32;
    (0..n)
        .map(|k| {
            rect(
                inner.x + 2.0 + k as f32 * w,
                inner.y + 2.0,
                w,
                inner.h - 4.0,
            )
        })
        .collect()
}

/// Hit test in DIPs relative to the window (including shadow margin `m`).
/// `w` is the panel width (without margins).
pub fn hit(rows: &[Row], m: f32, w: f32, x: f32, y: f32) -> Option<Target> {
    for (i, (row, r)) in rows.iter().zip(row_rects(rows, m, w)).enumerate() {
        if y < r.y || y >= r.y + r.h || x < r.x || x >= r.x + r.w {
            continue;
        }
        return match row {
            Row::Item { enabled: true, .. } => Some((i, None)),
            Row::Segmented { options } => segment_rects(r, options)
                .iter()
                .position(|s| x >= s.x && x < s.x + s.w)
                .map(|k| (i, Some(k))),
            Row::Markers { options, .. } => pick_rects(r, options.len())
                .iter()
                .position(|s| x >= s.x && x < s.x + s.w)
                .map(|k| (i, Some(k))),
            Row::Stepper { .. } => stepper_rects(r)
                .iter()
                .position(|s| x >= s.x && x < s.x + s.w && y >= s.y && y < s.y + s.h)
                .map(|k| (i, Some(k))),
            _ => None,
        };
    }
    None
}

pub fn action(rows: &[Row], t: Target) -> Option<Action> {
    match (&rows[t.0], t.1) {
        (
            Row::Item {
                action,
                enabled: true,
                ..
            },
            None,
        ) => Some(*action),
        (Row::Segmented { options }, Some(k)) => options.get(k).map(|o| o.1),
        (Row::Markers { options, .. }, Some(k)) => options.get(k).map(|o| o.1),
        (Row::Stepper { actions, .. }, Some(k)) => actions.get(k).copied(),
        _ => None,
    }
}

/// Keyboard order of actionable targets.
pub fn targets(rows: &[Row]) -> Vec<Target> {
    let mut out = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        match r {
            Row::Item { enabled: true, .. } => out.push((i, None)),
            Row::Segmented { options } => out.extend((0..options.len()).map(|k| (i, Some(k)))),
            Row::Markers { options, .. } => out.extend((0..options.len()).map(|k| (i, Some(k)))),
            Row::Stepper { .. } => out.extend((0..3).map(|k| (i, Some(k)))),
            _ => {}
        }
    }
    out
}

pub fn draw(p: &Painter, t: &Theme, rows: &[Row], hover: Option<Target>, w: f32, h: f32) {
    let m = shadow_margin(t);
    draw_panel(p, t, w, h, RADIUS);
    let hover_bg = alpha(t.text, if t.dark { 0.09 } else { 0.06 });
    for (i, (row, r)) in rows.iter().zip(row_rects(rows, m, w - 2.0 * m)).enumerate() {
        match row {
            Row::Item {
                icon,
                label,
                enabled,
                toggle,
                danger,
                ..
            } => {
                let hovered = hover == Some((i, None));
                if hovered {
                    p.fill_round(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), 7.0, hover_bg);
                }
                let fg = if !enabled {
                    alpha(t.text, 0.40)
                } else if *danger && hovered {
                    t.danger
                } else {
                    t.text
                };
                p.icon(*icon, 14.0, rect(r.x + 8.0, r.y, 22.0, r.h), alpha(fg, 0.9));
                p.text(
                    label,
                    rect(r.x + 38.0, r.y, r.w - 90.0, r.h),
                    &TextStyle::new(13.5, fg),
                );
                if let Some(on) = toggle {
                    // Pill switch.
                    let (sw, sh) = (34.0, 18.0);
                    let sx = r.x + r.w - sw - 10.0;
                    let sy = r.y + (r.h - sh) / 2.0;
                    let track = if *on { t.accent } else { alpha(t.text, 0.22) };
                    p.fill_round(rect(sx, sy, sw, sh), sh / 2.0, track);
                    let kx = if *on {
                        sx + sw - sh / 2.0
                    } else {
                        sx + sh / 2.0
                    };
                    p.circle(
                        kx,
                        sy + sh / 2.0,
                        sh / 2.0 - 3.0,
                        crate::paint::alpha(t.surface, 1.0),
                    );
                }
            }
            Row::Segmented { options } => {
                let inner = rect(r.x + 8.0, r.y + 6.0, r.w - 16.0, r.h - 12.0);
                p.fill_round(inner, 9.0, alpha(t.text, if t.dark { 0.07 } else { 0.05 }));
                for (k, (s, (label, _, selected))) in
                    segment_rects(r, options).iter().zip(options).enumerate()
                {
                    if *selected {
                        p.fill_round(
                            *s,
                            7.0,
                            if t.dark {
                                alpha(t.text, 0.16)
                            } else {
                                t.surface
                            },
                        );
                        if !t.dark {
                            p.edge_round(*s, 7.0, alpha(t.text, 0.10), 1.0);
                        }
                    } else if hover == Some((i, Some(k))) {
                        p.fill_round(*s, 7.0, hover_bg);
                    }
                    let st =
                        TextStyle::new(12.5, if *selected { t.text } else { t.muted() }).center();
                    let st = if *selected { st.semibold() } else { st };
                    p.text(label, *s, &st);
                }
            }
            Row::Markers { options, enabled } => {
                let inner = rect(r.x + 8.0, r.y + 6.0, r.w - 16.0, r.h - 12.0);
                p.fill_round(inner, 9.0, alpha(t.text, if t.dark { 0.07 } else { 0.05 }));
                for (k, (s, (style, _, selected))) in
                    pick_rects(r, options.len()).iter().zip(options).enumerate()
                {
                    if *selected {
                        p.fill_round(
                            *s,
                            7.0,
                            if t.dark {
                                alpha(t.text, 0.16)
                            } else {
                                t.surface
                            },
                        );
                        if !t.dark {
                            p.edge_round(*s, 7.0, alpha(t.text, 0.10), 1.0);
                        }
                    } else if hover == Some((i, Some(k))) {
                        p.fill_round(*s, 7.0, hover_bg);
                    }
                    // Preview: a ring segment with its arc and the marker, at the
                    // ring's own stroke, so the style is judged at true size.
                    let (cx, cy, rr) = (s.x + s.w / 2.0, s.y + 19.0, 12.0);
                    let dim = if *enabled { 1.0 } else { 0.4 };
                    p.ring(cx, cy, rr, alpha(t.text, 0.14 * dim), 3.2, None);
                    p.arc(cx, cy, rr, 0.62, alpha(t.accent, dim), 3.2);
                    draw_marker(p, t, cx, cy, rr, 0.40, *style, dim, false);
                    let st =
                        TextStyle::new(12.0, if *selected { t.text } else { t.muted() }).center();
                    let st = if *selected { st.semibold() } else { st };
                    p.text(style.label(), rect(s.x, s.y + 36.0, s.w, 18.0), &st);
                }
            }
            Row::Label(s) => {
                p.text(
                    s,
                    rect(r.x + 10.0, r.y + 4.0, r.w - 20.0, r.h - 4.0),
                    &TextStyle::new(11.5, alpha(t.text, 0.55)).semibold(),
                );
            }
            Row::Stepper {
                label,
                value,
                editing,
                ..
            } => {
                p.text(
                    label,
                    rect(r.x + 10.0, r.y, r.w * 0.4, r.h),
                    &TextStyle::new(13.0, t.text),
                );
                let boxes = stepper_rects(r);
                let fill = alpha(t.text, if t.dark { 0.07 } else { 0.05 });
                for (k, (b, glyph)) in boxes.iter().zip(["−", "", "+"]).enumerate() {
                    let hovered = hover == Some((i, Some(k)));
                    p.fill_round(*b, 7.0, if hovered { hover_bg } else { fill });
                    if k == 1 {
                        if *editing {
                            p.edge_round(*b, 7.0, t.accent, 1.5);
                        }
                        let shown = if *editing {
                            format!("{value}|")
                        } else {
                            value.clone()
                        };
                        p.text(
                            &shown,
                            *b,
                            &TextStyle::new(13.0, t.text).semibold().center().tabular(),
                        );
                    } else {
                        p.text(glyph, *b, &TextStyle::new(15.0, t.text).center());
                    }
                }
                p.text(
                    "min",
                    rect(r.x + r.w - 30.0, r.y, 30.0, r.h),
                    &TextStyle::new(12.5, t.muted()),
                );
            }
            Row::Warn(s) => {
                p.text(
                    s,
                    rect(r.x + 10.0, r.y, r.w - 20.0, r.h),
                    &TextStyle::new(11.5, t.danger).semibold(),
                );
            }
            Row::Note(s) => {
                p.text(
                    s,
                    rect(r.x + 10.0, r.y, r.w - 20.0, r.h),
                    &TextStyle::new(11.5, alpha(t.text, 0.55)).tabular(),
                );
            }
            Row::Separator => {
                p.fill_round(
                    rect(r.x + 6.0, r.y + r.h / 2.0 - 0.5, r.w - 12.0, 1.0),
                    0.5,
                    alpha(t.text, 0.10),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Row> {
        vec![
            Row::Item {
                icon: 'a',
                label: "Refresh".into(),
                action: Action::RefreshCodex,
                enabled: true,
                toggle: None,
                danger: false,
            },
            Row::Separator,
            Row::Segmented {
                options: vec![
                    ("Light".into(), Action::Theme(ThemeKind::Light), false),
                    ("Dark".into(), Action::Theme(ThemeKind::Dark), true),
                    ("Glass".into(), Action::Theme(ThemeKind::Glass), false),
                ],
            },
            Row::Item {
                icon: 'b',
                label: "Disabled".into(),
                action: Action::Quit,
                enabled: false,
                toggle: None,
                danger: false,
            },
        ]
    }

    #[test]
    fn hit_testing_and_targets() {
        let rows = sample();
        let m = 0.0;
        // First item.
        assert_eq!(hit(&rows, m, MENU_W, 40.0, PAD + 10.0), Some((0, None)));
        // Separator is inert.
        assert_eq!(hit(&rows, m, MENU_W, 40.0, PAD + ITEM_H + 4.0), None);
        // Segmented row: rightmost segment.
        let seg_y = PAD + ITEM_H + SEP_H + SEG_H / 2.0;
        assert_eq!(
            hit(&rows, m, MENU_W, MENU_W - 30.0, seg_y),
            Some((2, Some(2)))
        );
        assert_eq!(
            action(&rows, (2, Some(0))),
            Some(Action::Theme(ThemeKind::Light))
        );
        // Disabled item cannot be hit or targeted.
        assert_eq!(
            hit(&rows, m, MENU_W, 40.0, PAD + ITEM_H + SEP_H + SEG_H + 10.0),
            None
        );
        assert_eq!(
            targets(&rows),
            vec![(0, None), (2, Some(0)), (2, Some(1)), (2, Some(2))]
        );
        assert!((height(&rows) - (2.0 * PAD + 2.0 * ITEM_H + SEP_H + SEG_H)).abs() < 1e-3);
    }

    #[test]
    fn marker_picker_hits_each_style() {
        let rows = vec![Row::Markers {
            options: MarkerStyle::ALL
                .into_iter()
                .map(|m| (m, Action::Marker(m), m == MarkerStyle::Tick))
                .collect(),
            enabled: true,
        }];
        let y = PAD + PICK_H / 2.0;
        assert_eq!(hit(&rows, 0.0, MENU_W, 30.0, y), Some((0, Some(0))));
        assert_eq!(hit(&rows, 0.0, MENU_W, MENU_W / 2.0, y), Some((0, Some(1))));
        assert_eq!(
            hit(&rows, 0.0, MENU_W, MENU_W - 30.0, y),
            Some((0, Some(2)))
        );
        assert_eq!(
            action(&rows, (0, Some(2))),
            Some(Action::Marker(MarkerStyle::Cutout))
        );
        assert_eq!(targets(&rows).len(), 3);
        assert!(Action::Marker(MarkerStyle::Dot).keeps_menu());
        assert!(Action::ToggleMarkers.keeps_menu());
    }
}
