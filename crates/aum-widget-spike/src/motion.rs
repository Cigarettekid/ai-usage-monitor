//! Central motion system (I-004m, docs/MOTION_DESIGN.md).
//!
//! Every duration and curve the widget uses lives here. Values are time-based
//! (a function of elapsed time, never of frame count), so 60 Hz and high-refresh
//! displays show the same motion. DirectComposition evaluates curves on its own
//! thread; it only accepts cubic polynomial segments, so each easing curve is
//! approximated with piecewise Hermite cubics. The app keeps the exact curve to
//! retarget interrupted transitions from the value currently on screen.

use std::time::{Duration, Instant};

use windows::Win32::Graphics::DirectComposition::{IDCompositionAnimation, IDCompositionDevice};
use windows::core::Result;

/// Duration tokens (ms values from the owner's brief).
pub mod t {
    use std::time::Duration;
    const fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }
    pub const INSTANT: Duration = ms(80);
    pub const FAST: Duration = ms(150);
    pub const CLOSE: Duration = ms(160);
    pub const NORMAL: Duration = ms(240);
    pub const LAYOUT: Duration = ms(280);
    pub const RESET: Duration = ms(550);
    pub const LAUNCH: Duration = ms(650);
    pub const STAGGER: Duration = ms(80);
    pub const SNAP: Duration = ms(220);
    pub const THEME: Duration = ms(220);
    /// Hover intent before details reveal.
    pub const HOVER_INTENT: Duration = FAST;
}

/// Spatial tokens.
pub const POPUP_SCALE_FROM: f32 = 0.96;
pub const POPUP_SHIFT_DIP: f32 = 6.0;
pub const RING_HOVER_SCALE: f32 = 1.05;
pub const DRAG_LIFT_SCALE: f32 = 1.02;
pub const LAUNCH_RISE_DIP: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    /// CSS `cubic-bezier(x1, y1, x2, y2)`.
    Bezier(f32, f32, f32, f32),
}

/// Entering, progress and hover: fast response, long gentle settle, no overshoot.
pub const EASE_OUT: Curve = Curve::Bezier(0.16, 1.0, 0.3, 1.0);
/// Layout glides, resets and crossfades.
pub const EASE_IN_OUT: Curve = Curve::Bezier(0.4, 0.0, 0.2, 1.0);
/// Leaving.
pub const EASE_IN: Curve = Curve::Bezier(0.4, 0.0, 1.0, 1.0);

/// Duration of a progress change of `delta` percentage points: 180–500 ms.
pub fn progress_duration(delta_points: f32) -> Duration {
    let ms = (180.0 + 8.0 * delta_points.abs()).clamp(180.0, 500.0);
    Duration::from_millis(ms as u64)
}

fn bezier_1d(a: f32, b: f32, t: f32) -> f32 {
    // P0 = 0, P1 = a, P2 = b, P3 = 1
    let mt = 1.0 - t;
    3.0 * mt * mt * t * a + 3.0 * mt * t * t * b + t * t * t
}

fn bezier_1d_dt(a: f32, b: f32, t: f32) -> f32 {
    let mt = 1.0 - t;
    3.0 * mt * mt * a + 6.0 * mt * t * (b - a) + 3.0 * t * t * (1.0 - b)
}

impl Curve {
    pub fn eval(self, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        let Curve::Bezier(x1, y1, x2, y2) = self;
        if u <= 0.0 || u >= 1.0 {
            return u;
        }
        // Solve x(t) = u: Newton, then bisection if Newton stalls.
        let mut t = u;
        for _ in 0..8 {
            let x = bezier_1d(x1, x2, t) - u;
            if x.abs() < 1e-6 {
                return bezier_1d(y1, y2, t);
            }
            let d = bezier_1d_dt(x1, x2, t);
            if d.abs() < 1e-6 {
                break;
            }
            t = (t - x / d).clamp(0.0, 1.0);
        }
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        t = u;
        for _ in 0..30 {
            let x = bezier_1d(x1, x2, t);
            if (x - u).abs() < 1e-6 {
                break;
            }
            if x < u {
                lo = t;
            } else {
                hi = t;
            }
            t = 0.5 * (lo + hi);
        }
        bezier_1d(y1, y2, t)
    }

    /// d(eval)/du, numerically (only used to build compositor segments).
    fn slope(self, u: f32) -> f32 {
        let h = 1e-3;
        let a = (u - h).max(0.0);
        let b = (u + h).min(1.0);
        (self.eval(b) - self.eval(a)) / (b - a)
    }
}

/// An animated scalar. `retarget` always continues from the value on screen, so
/// interrupted transitions bend instead of jumping or queueing.
#[derive(Clone, Copy, Debug)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub start: Instant,
    pub delay: Duration,
    pub dur: Duration,
    pub curve: Curve,
}

impl Tween {
    pub fn settled(v: f32) -> Self {
        Self {
            from: v,
            to: v,
            start: Instant::now(),
            delay: Duration::ZERO,
            dur: Duration::ZERO,
            curve: EASE_OUT,
        }
    }
    pub fn with(from: f32, to: f32, dur: Duration, curve: Curve) -> Self {
        Self {
            from,
            to,
            start: Instant::now(),
            delay: Duration::ZERO,
            dur,
            curve,
        }
    }
    pub fn delayed(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }
    pub fn value_at(&self, now: Instant) -> f32 {
        let begin = self.start + self.delay;
        if now <= begin {
            return if self.dur.is_zero() && self.delay.is_zero() {
                self.to
            } else {
                self.from
            };
        }
        if self.dur.is_zero() {
            return self.to;
        }
        let u = now.duration_since(begin).as_secs_f32() / self.dur.as_secs_f32();
        self.from + (self.to - self.from) * self.curve.eval(u)
    }
    pub fn value(&self) -> f32 {
        self.value_at(Instant::now())
    }
    pub fn running_at(&self, now: Instant) -> bool {
        now < self.start + self.delay + self.dur
    }
    #[cfg(test)]
    pub fn running(&self) -> bool {
        self.running_at(Instant::now())
    }
    /// Continue from the current value toward `to`. A zero duration jumps.
    pub fn retarget_at(&mut self, now: Instant, to: f32, dur: Duration, curve: Curve) {
        let from = self.value_at(now);
        *self = Self {
            from,
            to,
            start: now,
            delay: Duration::ZERO,
            dur,
            curve,
        };
    }
    pub fn retarget(&mut self, to: f32, dur: Duration, curve: Curve) {
        self.retarget_at(Instant::now(), to, dur, curve);
    }
    /// Jump to the end state (explicit stop).
    pub fn finish(&mut self) {
        *self = Self::settled(self.to);
    }

    /// The same curve as a DirectComposition animation: piecewise Hermite cubics,
    /// preceded by a constant hold for any delay.
    pub fn to_dcomp(self, dev: &IDCompositionDevice) -> Result<IDCompositionAnimation> {
        const SEGMENTS: usize = 12;
        // SAFETY: animation object owned by us; coefficients are finite.
        unsafe {
            let a = dev.CreateAnimation()?;
            let total = self.dur.as_secs_f32();
            let lead = self.delay.as_secs_f32();
            let d = self.to - self.from;
            if lead > 0.0 {
                a.AddCubic(0.0, self.from, 0.0, 0.0, 0.0)?;
            }
            if total > 0.0 && d != 0.0 {
                let h = total / SEGMENTS as f32;
                for k in 0..SEGMENTS {
                    let (u0, u1) = (k as f32 / SEGMENTS as f32, (k + 1) as f32 / SEGMENTS as f32);
                    let v0 = self.from + d * self.curve.eval(u0);
                    let v1 = self.from + d * self.curve.eval(u1);
                    // Derivatives with respect to seconds.
                    let m0 = d * self.curve.slope(u0) / total;
                    let m1 = d * self.curve.slope(u1) / total;
                    let c2 = 3.0 * (v1 - v0) / (h * h) - (2.0 * m0 + m1) / h;
                    let c3 = (m0 + m1) / (h * h) - 2.0 * (v1 - v0) / (h * h * h);
                    a.AddCubic((lead + k as f32 * h) as f64, v0, m0, c2, c3)?;
                }
            }
            a.End((lead + total) as f64, self.to)?;
            Ok(a)
        }
    }
}

/// Motion level, ordered None < Reduced < Full.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MotionMode {
    None,
    Reduced,
    Full,
}

impl MotionMode {
    /// `min(user, Windows animation setting, Low Resource override)`.
    pub fn effective(user: MotionMode, system_animations: bool, low_resource: bool) -> MotionMode {
        let mut m = user;
        if !system_animations {
            m = m.min(MotionMode::None);
        }
        if low_resource {
            m = m.min(MotionMode::None);
        }
        m
    }
    pub fn any(self) -> bool {
        self != MotionMode::None
    }
    /// Scale and translation (not just fades).
    pub fn spatial(self) -> bool {
        self == MotionMode::Full
    }
    /// A duration under this mode: None → zero, Reduced → at most 200 ms.
    pub fn dur(self, d: Duration) -> Duration {
        match self {
            MotionMode::None => Duration::ZERO,
            MotionMode::Reduced => d.min(Duration::from_millis(200)),
            MotionMode::Full => d,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            MotionMode::None => "none",
            MotionMode::Reduced => "reduced",
            MotionMode::Full => "full",
        }
    }
    pub fn from_key(s: &str) -> Option<MotionMode> {
        match s {
            "none" => Some(MotionMode::None),
            "reduced" => Some(MotionMode::Reduced),
            "full" => Some(MotionMode::Full),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    #[test]
    fn curves_are_monotonic_and_never_overshoot() {
        for c in [EASE_OUT, EASE_IN_OUT, EASE_IN] {
            let mut last = 0.0;
            for i in 1..=100 {
                let v = c.eval(i as f32 / 100.0);
                assert!(v >= last - 1e-5, "{c:?} monotonic at {i}");
                assert!(v <= 1.0 + 1e-4, "{c:?} no overshoot at {i}");
                last = v;
            }
            assert!((c.eval(1.0) - 1.0).abs() < 1e-6);
            assert_eq!(c.eval(0.0), 0.0);
        }
        assert!(EASE_OUT.eval(0.25) > 0.7, "ease-out starts fast");
        assert!(EASE_IN.eval(0.25) < 0.15, "ease-in starts slow");
    }

    #[test]
    fn retarget_continues_from_the_value_on_screen() {
        let mut a = Tween::with(0.0, 0.8, ms(400), EASE_OUT);
        let t0 = a.start;
        let mid = a.value_at(t0 + ms(100));
        assert!(mid > 0.0 && mid < 0.8);
        a.retarget_at(t0 + ms(100), 0.3, ms(300), EASE_OUT);
        // Continuity: no jump at the retarget instant, no dip toward zero.
        assert!((a.value_at(t0 + ms(100)) - mid).abs() < 1e-6);
        for k in 0..=30 {
            let v = a.value_at(t0 + ms(100 + k * 10));
            assert!(
                v >= 0.3 - 1e-5 && v <= mid + 1e-5,
                "stays between {mid} and 0.3: {v}"
            );
        }
        assert_eq!(a.value_at(t0 + ms(1000)), 0.3);
        assert!(!a.running_at(t0 + ms(401)));
    }

    #[test]
    fn delay_holds_the_start_value() {
        let a = Tween::with(0.0, 1.0, ms(200), EASE_OUT).delayed(ms(80));
        assert_eq!(a.value_at(a.start + ms(40)), 0.0);
        assert!(a.value_at(a.start + ms(180)) > 0.0);
        assert!(a.running_at(a.start + ms(270)));
        assert!(!a.running_at(a.start + ms(281)));
    }

    #[test]
    fn settled_and_finished_values_terminate() {
        let s = Tween::settled(0.4);
        assert_eq!(s.value(), 0.4);
        assert!(!s.running());
        let mut a = Tween::with(0.0, 1.0, ms(10_000), EASE_OUT);
        assert!(a.running());
        a.finish();
        assert!(!a.running());
        assert_eq!(a.value(), 1.0);
    }

    #[test]
    fn progress_duration_adapts_to_the_change() {
        assert_eq!(progress_duration(0.5), ms(184));
        assert_eq!(progress_duration(1.0), ms(188));
        assert_eq!(progress_duration(-10.0), ms(260));
        assert_eq!(progress_duration(40.0), ms(500));
        assert_eq!(progress_duration(95.0), ms(500));
    }

    #[test]
    fn motion_mode_is_lowered_by_system_and_low_resource() {
        use MotionMode::*;
        assert_eq!(MotionMode::effective(Full, true, false), Full);
        assert_eq!(MotionMode::effective(Reduced, true, false), Reduced);
        assert_eq!(MotionMode::effective(Full, false, false), None);
        assert_eq!(MotionMode::effective(Full, true, true), None);
        assert_eq!(MotionMode::effective(None, true, false), None);
        assert_eq!(Reduced.dur(ms(650)), ms(200));
        assert_eq!(None.dur(ms(650)), Duration::ZERO);
        assert_eq!(Full.dur(ms(650)), ms(650));
        for m in [None, Reduced, Full] {
            assert_eq!(MotionMode::from_key(m.key()), Some(m));
        }
    }
}
