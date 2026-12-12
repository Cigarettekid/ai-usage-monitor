//! Pure domain types for AI Usage Monitor: time, clocks, quota observations and math.
//! No I/O, no platform calls. See ARCHITECTURE.md.

pub mod clock;
pub mod quota;
pub mod time;

pub use clock::{Clock, FakeClock, SystemClock};
pub use quota::{
    AccountRef, CycleSemantics, LimitWindow, Observation, PercentError, PlanEvidence, ProviderId,
    ResetState, SourceKind, WindowKind, used_from_remaining, validate_used_percent,
};
pub use time::{DAY, HOUR, MINUTE, Millis, SECOND, UtcMillis};
