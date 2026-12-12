//! Injectable clocks. Production code reads time only through [`Clock`], so tests
//! can drive resets, sleep/resume and clock jumps deterministically (A05, A07).

use std::cell::Cell;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::time::{Millis, UtcMillis};

pub trait Clock {
    /// Wall-clock UTC. May jump (user change, NTP, resume).
    fn now_utc(&self) -> UtcMillis;
    /// Monotonic milliseconds for deadlines and spacing; never jumps backwards.
    fn now_mono(&self) -> Millis;
}

/// The real system clock.
#[derive(Debug)]
pub struct SystemClock {
    origin: std::time::Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        SystemClock {
            origin: std::time::Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now_utc(&self) -> UtcMillis {
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
            .unwrap_or(0);
        UtcMillis(ms)
    }

    fn now_mono(&self) -> Millis {
        Millis(i64::try_from(self.origin.elapsed().as_millis()).unwrap_or(i64::MAX))
    }
}

/// Deterministic clock for tests. Wall and monotonic time advance together unless
/// a wall jump is simulated.
#[derive(Debug)]
pub struct FakeClock {
    utc: Cell<UtcMillis>,
    mono: Cell<Millis>,
}

impl FakeClock {
    pub fn at(utc: UtcMillis) -> Self {
        FakeClock {
            utc: Cell::new(utc),
            mono: Cell::new(Millis(0)),
        }
    }

    pub fn advance(&self, d: Millis) {
        assert!(d.0 >= 0, "monotonic time cannot go backwards");
        self.utc.set(self.utc.get().plus(d));
        self.mono.set(Millis(self.mono.get().0 + d.0));
    }

    /// Simulates a wall-clock change without monotonic progress.
    pub fn jump_wall(&self, to: UtcMillis) {
        self.utc.set(to);
    }
}

impl Clock for FakeClock {
    fn now_utc(&self) -> UtcMillis {
        self.utc.get()
    }
    fn now_mono(&self) -> Millis {
        self.mono.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::MINUTE;

    #[test]
    fn fake_clock_advances_and_jumps() {
        let start = UtcMillis::from_unix_secs(1_797_100_000).unwrap();
        let c = FakeClock::at(start);
        c.advance(MINUTE);
        assert_eq!(c.now_utc(), start.plus(MINUTE));
        assert_eq!(c.now_mono(), MINUTE);
        c.jump_wall(start);
        assert_eq!(c.now_utc(), start);
        assert_eq!(
            c.now_mono(),
            MINUTE,
            "monotonic time unaffected by wall jump"
        );
    }

    #[test]
    fn system_clock_is_plausible() {
        let c = SystemClock::new();
        assert!(UtcMillis::from_unix_millis(c.now_utc().0).is_some());
        assert!(c.now_mono().0 >= 0);
    }
}
