//! Normalized quota observations and the pure math behind rings, markers and countdowns.
//!
//! Rules (ARCHITECTURE.md "Reconciliation and time", UI_UX_REQUIREMENTS.md "Quota semantics"):
//! - unknown is never zero; malformed values are rejected, not clamped;
//! - an elapsed marker exists only when the cycle start is known or validly derived;
//! - countdowns never go negative; a passed reset means "awaiting confirmation".

use crate::time::{DAY, HOUR, Millis, UtcMillis};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProviderId {
    Claude,
    Codex,
    /// Gemini models in Google Antigravity (read with the Antigravity CLI).
    Gemini,
}

impl ProviderId {
    pub fn name(self) -> &'static str {
        match self {
            ProviderId::Claude => "Claude",
            ProviderId::Codex => "Codex",
            ProviderId::Gemini => "Gemini",
        }
    }
}

/// Where an observation came from. Each source is labeled in the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceKind {
    /// Official Claude client's local usage cache (unofficial, read-only).
    ClaudeClientCache,
    /// Claude Code status-line receiver (documented, terminal CLI).
    ClaudeStatusLine,
    /// Codex app-server `account/rateLimits/read` or its update notification.
    CodexAppServer,
    /// Antigravity CLI `agy usage --output-format json` (official, no agent turn).
    AntigravityCli,
}

impl SourceKind {
    pub fn label(self) -> &'static str {
        match self {
            SourceKind::ClaudeClientCache => "Claude app cache (unofficial)",
            SourceKind::ClaudeStatusLine => "Claude Code status line",
            SourceKind::CodexAppServer => "Codex app server",
            SourceKind::AntigravityCli => "Antigravity CLI",
        }
    }
}

/// The general windows drawn as rings, plus anything else a provider reports.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum WindowKind {
    FiveHour,
    Weekly,
    /// Provider-specific bucket (model pool, credit window, ...), keyed by provider name.
    Other(String),
}

impl WindowKind {
    pub fn label(&self) -> &str {
        match self {
            WindowKind::FiveHour => "Five hours",
            WindowKind::Weekly => "Weekly",
            WindowKind::Other(name) => name,
        }
    }

    /// Nominal duration for the two general windows.
    pub fn nominal_duration(&self) -> Option<Millis> {
        match self {
            WindowKind::FiveHour => Some(Millis(5 * HOUR.0)),
            WindowKind::Weekly => Some(Millis(7 * DAY.0)),
            WindowKind::Other(_) => None,
        }
    }
}

/// How trustworthy the cycle boundaries are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CycleSemantics {
    /// Provider states both start and end (e.g. Claude weekly `window_started_at`).
    FixedExplicit,
    /// Fixed cycle whose start is derived as `resets_at - duration` (owner Q3);
    /// labeled as derived in the UI and re-validated on every observation.
    FixedDerived,
    /// Rolling or shifting window: reset shown, no elapsed marker or pace.
    Rolling,
    /// Not yet known.
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LimitWindow {
    pub kind: WindowKind,
    /// Percent of the quota consumed, validated to `0.0..=100.0`.
    pub used_percent: f64,
    pub resets_at: Option<UtcMillis>,
    pub duration: Option<Millis>,
    /// Explicit cycle start when the provider supplies one.
    pub started_at: Option<UtcMillis>,
    pub semantics: CycleSemantics,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanEvidence {
    /// From a documented field (e.g. Codex `planType`).
    Detected(String),
    /// From an undocumented field of the official client's own output (owner Q4).
    Unofficial(String),
    /// Chosen by the user; never grants capabilities.
    Manual(String),
    Unknown,
}

/// One normalized reading from one source. Identity values are opaque and must
/// never be logged or persisted in clear text (SECURITY.md "Privacy and attribution").
#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    pub provider: ProviderId,
    pub source: SourceKind,
    /// When the provider data was observed (e.g. cache `fetchedAtMs`), if known.
    pub observed_at: Option<UtcMillis>,
    /// When this process received it.
    pub received_at: UtcMillis,
    /// Opaque provider account identifier, if the source supplies one.
    pub account_ref: Option<AccountRef>,
    pub plan: PlanEvidence,
    pub windows: Vec<LimitWindow>,
}

impl Observation {
    pub fn window(&self, kind: &WindowKind) -> Option<&LimitWindow> {
        self.windows.iter().find(|w| &w.kind == kind)
    }

    /// Age of the data at `now`, preferring the provider observation time.
    pub fn age(&self, now: UtcMillis) -> Millis {
        now.since(self.observed_at.unwrap_or(self.received_at))
    }
}

/// An opaque provider account identifier. Its `Debug` output is redacted so that
/// diagnostics can never print it; compare with `==`, never display it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AccountRef(String);

impl AccountRef {
    /// Wraps a non-empty identifier.
    pub fn new(id: String) -> Option<Self> {
        (!id.is_empty()).then_some(AccountRef(id))
    }

    /// Raw value, for in-memory comparison and salted hashing only.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for AccountRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AccountRef(<redacted>)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PercentError {
    NotFinite,
    OutOfRange,
}

/// Validates a provider "used" percentage. Never clamps: out-of-range input is malformed.
pub fn validate_used_percent(v: f64) -> Result<f64, PercentError> {
    if !v.is_finite() {
        return Err(PercentError::NotFinite);
    }
    if !(0.0..=100.0).contains(&v) {
        return Err(PercentError::OutOfRange);
    }
    Ok(v)
}

/// Converts a verified "remaining" percentage to "used".
pub fn used_from_remaining(remaining: f64) -> Result<f64, PercentError> {
    validate_used_percent(remaining).map(|r| 100.0 - r)
}

impl LimitWindow {
    /// The cycle start, if trustworthy: explicit, or derived for a fixed cycle.
    pub fn cycle_start(&self) -> Option<UtcMillis> {
        match self.semantics {
            CycleSemantics::FixedExplicit => self.started_at,
            CycleSemantics::FixedDerived => {
                match (self.started_at, self.resets_at, self.duration) {
                    (Some(s), _, _) => Some(s),
                    (None, Some(end), Some(d)) if d.0 > 0 => Some(end.minus(d)),
                    _ => None,
                }
            }
            CycleSemantics::Rolling | CycleSemantics::Unknown => None,
        }
    }

    /// Elapsed percent of the cycle, `clamp(100 * (now - start) / (end - start), 0, 100)`.
    /// `None` when boundaries are untrusted or inconsistent (no fabricated marker).
    pub fn elapsed_percent(&self, now: UtcMillis) -> Option<f64> {
        let start = self.cycle_start()?;
        let end = self.resets_at?;
        if end <= start {
            return None;
        }
        let pct = 100.0 * (now.0 - start.0) as f64 / (end.0 - start.0) as f64;
        Some(pct.clamp(0.0, 100.0))
    }

    /// Countdown state at `now`.
    pub fn reset_state(&self, now: UtcMillis) -> ResetState {
        match self.resets_at {
            None => ResetState::Unknown,
            Some(end) if now < end => ResetState::In(end.since(now)),
            Some(_) => ResetState::AwaitingConfirmation,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetState {
    /// Time remaining until the provider-reported reset (always positive).
    In(Millis),
    /// The reported reset has passed; show "Reset pending confirmation", never 0%.
    AwaitingConfirmation,
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> UtcMillis {
        UtcMillis::parse_rfc3339(s).unwrap()
    }

    fn five_hour(used: f64, resets: &str, sem: CycleSemantics) -> LimitWindow {
        LimitWindow {
            kind: WindowKind::FiveHour,
            used_percent: used,
            resets_at: Some(t(resets)),
            duration: WindowKind::FiveHour.nominal_duration(),
            started_at: None,
            semantics: sem,
        }
    }

    #[test]
    fn a04_marker_ordering_examples() {
        // 19% used at 71% elapsed: fill ends before the marker.
        let w = five_hour(19.0, "2026-12-12T22:00:00Z", CycleSemantics::FixedDerived);
        let now = t("2026-12-12T17:00:00Z").plus(Millis((0.71 * 5.0 * HOUR.0 as f64) as i64));
        let e = w.elapsed_percent(now).unwrap();
        assert!((e - 71.0).abs() < 0.01 && w.used_percent < e);
        // 80% used at 30% elapsed: fill exceeds the marker.
        let w = five_hour(80.0, "2026-12-12T22:00:00Z", CycleSemantics::FixedDerived);
        let e = w.elapsed_percent(t("2026-12-12T18:30:00Z")).unwrap();
        assert!((e - 30.0).abs() < 0.01 && w.used_percent > e);
    }

    #[test]
    fn a04_no_marker_without_trusted_start() {
        for sem in [CycleSemantics::Rolling, CycleSemantics::Unknown] {
            let w = five_hour(50.0, "2026-12-12T22:00:00Z", sem);
            assert_eq!(w.elapsed_percent(t("2026-12-12T20:00:00Z")), None);
        }
        let mut w = five_hour(50.0, "2026-12-12T22:00:00Z", CycleSemantics::FixedExplicit);
        assert_eq!(
            w.elapsed_percent(t("2026-12-12T20:00:00Z")),
            None,
            "explicit without start"
        );
        w.started_at = Some(t("2026-12-12T23:00:00Z"));
        assert_eq!(
            w.elapsed_percent(t("2026-12-12T20:00:00Z")),
            None,
            "end before start"
        );
    }

    #[test]
    fn a04_percent_validation_never_clamps() {
        assert_eq!(validate_used_percent(0.0), Ok(0.0));
        assert_eq!(validate_used_percent(100.0), Ok(100.0));
        assert_eq!(validate_used_percent(-0.1), Err(PercentError::OutOfRange));
        assert_eq!(validate_used_percent(100.1), Err(PercentError::OutOfRange));
        assert_eq!(
            validate_used_percent(f64::NAN),
            Err(PercentError::NotFinite)
        );
        assert_eq!(
            validate_used_percent(f64::INFINITY),
            Err(PercentError::NotFinite)
        );
        assert_eq!(used_from_remaining(81.0), Ok(19.0));
    }

    #[test]
    fn a05_countdown_boundaries() {
        let w = five_hour(10.0, "2026-12-12T22:20:00Z", CycleSemantics::FixedDerived);
        assert_eq!(
            w.reset_state(t("2026-12-12T22:19:59Z")),
            ResetState::In(Millis(1_000))
        );
        assert_eq!(
            w.reset_state(t("2026-12-12T22:20:00Z")),
            ResetState::AwaitingConfirmation
        );
        assert_eq!(
            w.reset_state(t("2026-12-12T22:20:01Z")),
            ResetState::AwaitingConfirmation
        );
        let mut unknown = w.clone();
        unknown.resets_at = None;
        assert_eq!(
            unknown.reset_state(t("2026-12-12T22:00:00Z")),
            ResetState::Unknown
        );
    }

    #[test]
    fn elapsed_clamps_outside_cycle() {
        let w = five_hour(10.0, "2026-12-12T22:00:00Z", CycleSemantics::FixedDerived);
        assert_eq!(w.elapsed_percent(t("2026-12-12T16:00:00Z")), Some(0.0));
        assert_eq!(w.elapsed_percent(t("2026-12-12T23:00:00Z")), Some(100.0));
    }

    #[test]
    fn account_ref_debug_is_redacted() {
        let a = AccountRef::new("secret-id".into()).unwrap();
        assert_eq!(format!("{a:?}"), "AccountRef(<redacted>)");
        assert_eq!(a.expose(), "secret-id");
        assert!(AccountRef::new(String::new()).is_none());
    }

    #[test]
    fn explicit_weekly_start_is_used() {
        let w = LimitWindow {
            kind: WindowKind::Weekly,
            used_percent: 25.3,
            resets_at: Some(t("2026-12-15T05:00:00Z")),
            duration: WindowKind::Weekly.nominal_duration(),
            started_at: Some(t("2026-12-08T05:00:00Z")),
            semantics: CycleSemantics::FixedExplicit,
        };
        let e = w.elapsed_percent(t("2026-12-11T17:00:00Z")).unwrap();
        assert!((e - 50.0).abs() < 0.01);
    }
}
