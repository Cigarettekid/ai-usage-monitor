//! Compositor-driven motion. DirectComposition evaluates the curves on its own
//! thread, so a reveal or dismiss costs no app frames. The app keeps an analytic
//! copy of each curve so an interrupted transition can retarget from the value
//! currently on screen (UI_DESIGN "Retarget interrupted transitions").

use std::time::{Duration, Instant};

use windows::Win32::Graphics::DirectComposition::{IDCompositionAnimation, IDCompositionDevice};
use windows::core::Result;

/// Ease-out cubic: quick start, gentle stop.
pub fn ease_out(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    1.0 - (1.0 - u).powi(3)
}

#[derive(Clone, Copy, Debug)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub start: Instant,
    pub dur: Duration,
}

impl Tween {
    pub fn settled(v: f32) -> Self {
        Self {
            from: v,
            to: v,
            start: Instant::now(),
            dur: Duration::ZERO,
        }
    }
    pub fn new(from: f32, to: f32, dur: Duration) -> Self {
        Self {
            from,
            to,
            start: Instant::now(),
            dur,
        }
    }
    pub fn value_at(&self, now: Instant) -> f32 {
        if self.dur.is_zero() {
            return self.to;
        }
        let u = now.duration_since(self.start).as_secs_f32() / self.dur.as_secs_f32();
        self.from + (self.to - self.from) * ease_out(u)
    }
    pub fn value(&self) -> f32 {
        self.value_at(Instant::now())
    }
    pub fn done(&self) -> bool {
        Instant::now().duration_since(self.start) >= self.dur
    }

    /// The same curve as a DirectComposition animation (cubic polynomial segment).
    pub fn to_dcomp(self, dev: &IDCompositionDevice) -> Result<IDCompositionAnimation> {
        // SAFETY: animation object owned by us; coefficients are finite.
        unsafe {
            let a = dev.CreateAnimation()?;
            let t = self.dur.as_secs_f32();
            let d = self.to - self.from;
            if t > 0.0 {
                // v(t) = from + d * (3u - 3u^2 + u^3), u = t / T
                a.AddCubic(
                    0.0,
                    self.from,
                    3.0 * d / t,
                    -3.0 * d / (t * t),
                    d / (t * t * t),
                )?;
            }
            a.End(t as f64, self.to)?;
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
        // Quick start: more than half the distance in the first third.
        assert!(ease_out(1.0 / 3.0) > 0.6);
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
