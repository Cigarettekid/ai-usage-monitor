//! Motion curves shared by app-driven and compositor-driven animation.
//!
//! DirectComposition evaluates curves on its own thread, so reveals cost no app
//! frames. It only accepts cubic polynomial segments, so any easing curve (e.g. the
//! CSS-style cubic-bezier "Apple" curves) is approximated with piecewise Hermite
//! cubics. The app keeps the exact curve to retarget interrupted transitions from
//! the value currently on screen.

use std::time::{Duration, Instant};

use windows::Win32::Graphics::DirectComposition::{IDCompositionAnimation, IDCompositionDevice};
use windows::core::Result;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    /// 1 - (1 - u)^3.
    EaseOutCubic,
    /// CSS `cubic-bezier(x1, y1, x2, y2)`.
    Bezier(f32, f32, f32, f32),
}

/// Fast response, long gentle settle (no overshoot): used for opening.
pub const SMOOTH_OUT: Curve = Curve::Bezier(0.16, 1.0, 0.3, 1.0);
/// Soft acceleration out of view: used for closing.
pub const SMOOTH_IN: Curve = Curve::Bezier(0.4, 0.0, 0.7, 0.2);
/// Gentle in-out for hover growth.
pub const SOFT: Curve = Curve::Bezier(0.25, 0.8, 0.25, 1.0);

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
        match self {
            Curve::EaseOutCubic => 1.0 - (1.0 - u).powi(3),
            Curve::Bezier(x1, y1, x2, y2) => {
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
        }
    }

    /// d(eval)/du, numerically (only used to build compositor segments).
    fn slope(self, u: f32) -> f32 {
        let h = 1e-3;
        let a = (u - h).max(0.0);
        let b = (u + h).min(1.0);
        (self.eval(b) - self.eval(a)) / (b - a)
    }
}

#[cfg(test)]
pub fn ease_out(u: f32) -> f32 {
    Curve::EaseOutCubic.eval(u)
}

#[derive(Clone, Copy, Debug)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub start: Instant,
    pub dur: Duration,
    pub curve: Curve,
}

impl Tween {
    pub fn settled(v: f32) -> Self {
        Self {
            from: v,
            to: v,
            start: Instant::now(),
            dur: Duration::ZERO,
            curve: Curve::EaseOutCubic,
        }
    }
    #[cfg(test)]
    pub fn new(from: f32, to: f32, dur: Duration) -> Self {
        Self::with(from, to, dur, Curve::EaseOutCubic)
    }
    pub fn with(from: f32, to: f32, dur: Duration, curve: Curve) -> Self {
        Self {
            from,
            to,
            start: Instant::now(),
            dur,
            curve,
        }
    }
    pub fn value_at(&self, now: Instant) -> f32 {
        if self.dur.is_zero() {
            return self.to;
        }
        let u = now.duration_since(self.start).as_secs_f32() / self.dur.as_secs_f32();
        self.from + (self.to - self.from) * self.curve.eval(u)
    }
    pub fn value(&self) -> f32 {
        self.value_at(Instant::now())
    }
    pub fn done(&self) -> bool {
        Instant::now().duration_since(self.start) >= self.dur
    }

    /// The same curve as a DirectComposition animation: piecewise Hermite cubics.
    pub fn to_dcomp(self, dev: &IDCompositionDevice) -> Result<IDCompositionAnimation> {
        const SEGMENTS: usize = 12;
        // SAFETY: animation object owned by us; coefficients are finite.
        unsafe {
            let a = dev.CreateAnimation()?;
            let total = self.dur.as_secs_f32();
            let d = self.to - self.from;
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
                    a.AddCubic((k as f32 * h) as f64, v0, m0, c2, c3)?;
                }
            }
            a.End(total as f64, self.to)?;
            Ok(a)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_out_endpoints_and_monotonic() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(2.0), 1.0);
        let mut last = 0.0;
        for i in 1..=20 {
            let v = ease_out(i as f32 / 20.0);
            assert!(v >= last);
            last = v;
        }
        assert!(ease_out(1.0 / 3.0) > 0.6);
    }

    #[test]
    fn smooth_out_starts_fast_and_never_overshoots() {
        let mut last = 0.0;
        for i in 1..=100 {
            let v = SMOOTH_OUT.eval(i as f32 / 100.0);
            assert!(v >= last - 1e-5, "monotonic at {i}");
            assert!(v <= 1.0 + 1e-4, "no overshoot at {i}");
            last = v;
        }
        assert!(SMOOTH_OUT.eval(0.25) > 0.7);
        assert!((SMOOTH_OUT.eval(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn tween_retargets_from_current_value() {
        let t = Tween::new(0.0, 1.0, Duration::from_millis(160));
        let mid = t.value_at(t.start + Duration::from_millis(80));
        assert!(mid > 0.5 && mid < 1.0);
        assert_eq!(t.value_at(t.start + Duration::from_millis(500)), 1.0);
        assert_eq!(Tween::settled(0.3).value(), 0.3);
    }
}
