//! Claude source C3: the documented status-line JSON (terminal CLI).
//!
//! Only `rate_limits` and `session_id` are deserialized. `transcript_path`, `cwd`,
//! `workspace` and every other field are skipped and never stored or forwarded
//! (SECURITY.md "Untrusted input"). The payload has no identity and no observation
//! time; the caller decides trust (Trusted vs Strict mode).

use aum_domain::{
    CycleSemantics, LimitWindow, Observation, PlanEvidence, ProviderId, SourceKind, UtcMillis,
    WindowKind,
};
use serde::Deserialize;

/// Maximum accepted stdin payload (SECURITY.md).
pub const MAX_PAYLOAD_BYTES: usize = 256 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum StatusLineError {
    TooLarge,
    Malformed,
    /// Valid payload without `rate_limits` (before the first API response, or not a subscriber).
    NoRateLimits,
}

#[derive(Deserialize)]
struct Payload {
    session_id: Option<String>,
    rate_limits: Option<RateLimits>,
}

#[derive(Deserialize)]
struct RateLimits {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}

#[derive(Deserialize)]
struct Window {
    used_percentage: Option<f64>,
    resets_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatusLineReading {
    /// Opaque session identifier, used only to detect session changes.
    pub session_id: Option<String>,
    pub observation: Observation,
    pub rejected_windows: Vec<&'static str>,
}

pub fn parse(bytes: &[u8], received_at: UtcMillis) -> Result<StatusLineReading, StatusLineError> {
    if bytes.len() > MAX_PAYLOAD_BYTES {
        return Err(StatusLineError::TooLarge);
    }
    let p: Payload = serde_json::from_slice(bytes).map_err(|_| StatusLineError::Malformed)?;
    let rl = p.rate_limits.ok_or(StatusLineError::NoRateLimits)?;
    let mut windows = Vec::new();
    let mut rejected = Vec::new();
    for (name, w, kind) in [
        ("five_hour", rl.five_hour, WindowKind::FiveHour),
        ("seven_day", rl.seven_day, WindowKind::Weekly),
    ] {
        let Some(w) = w else { continue };
        let used = w.used_percentage.map(aum_domain::validate_used_percent);
        let resets = w.resets_at.map(UtcMillis::from_unix_secs);
        match (used, resets) {
            (Some(Ok(used)), Some(Some(end))) => windows.push(LimitWindow {
                duration: kind.nominal_duration(),
                kind,
                used_percent: used,
                resets_at: Some(end),
                started_at: None,
                semantics: CycleSemantics::FixedDerived,
            }),
            _ => rejected.push(name),
        }
    }
    if windows.is_empty() && rejected.is_empty() {
        return Err(StatusLineError::NoRateLimits);
    }
    Ok(StatusLineReading {
        session_id: p.session_id.filter(|s| !s.is_empty()),
        observation: Observation {
            provider: ProviderId::Claude,
            source: SourceKind::ClaudeStatusLine,
            observed_at: None,
            received_at,
            account_ref: None,
            plan: PlanEvidence::Unknown,
            windows,
        },
        rejected_windows: rejected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECV: UtcMillis = UtcMillis(1_797_105_000_000);

    #[test]
    fn parses_documented_shape_and_drops_sensitive_fields() {
        let json = br#"{"session_id":"s-1","transcript_path":"C:/CANARY/transcript.jsonl","cwd":"C:/CANARY",
            "workspace":{"repo":"CANARY"},"model":{"id":"x"},
            "rate_limits":{"five_hour":{"used_percentage":23.5,"resets_at":1797117600},
                           "seven_day":{"used_percentage":41.2,"resets_at":1797310800},
                           "spend_limit":{"used_percentage":62.8,"resets_at":1797310800,"used_usd":1.0}}}"#;
        let r = parse(json, RECV).unwrap();
        assert_eq!(r.session_id.as_deref(), Some("s-1"));
        assert_eq!(r.observation.windows.len(), 2);
        assert_eq!(
            r.observation.observed_at, None,
            "status line carries no observation time"
        );
        assert!(!format!("{r:?}").contains("CANARY"));
    }

    #[test]
    fn absent_and_partial_windows() {
        assert_eq!(
            parse(br#"{"session_id":"s"}"#, RECV),
            Err(StatusLineError::NoRateLimits)
        );
        assert_eq!(
            parse(br#"{"rate_limits":{}}"#, RECV),
            Err(StatusLineError::NoRateLimits)
        );
        let weekly_only =
            br#"{"rate_limits":{"seven_day":{"used_percentage":5,"resets_at":1797310800}}}"#;
        let r = parse(weekly_only, RECV).unwrap();
        assert!(r.observation.window(&WindowKind::FiveHour).is_none());
        assert!(r.observation.window(&WindowKind::Weekly).is_some());
    }

    #[test]
    fn malformed_values_are_rejected_not_clamped() {
        let json = br#"{"rate_limits":{"five_hour":{"used_percentage":-3,"resets_at":1797117600},
            "seven_day":{"used_percentage":40,"resets_at":1797117600000}}}"#;
        let r = parse(json, RECV).unwrap();
        assert!(r.observation.windows.is_empty());
        assert_eq!(r.rejected_windows, vec!["five_hour", "seven_day"]);
        assert_eq!(parse(b"not json", RECV), Err(StatusLineError::Malformed));
        assert_eq!(
            parse(&vec![b' '; MAX_PAYLOAD_BYTES + 1], RECV),
            Err(StatusLineError::TooLarge)
        );
    }

    #[test]
    fn deep_nesting_is_rejected_safely() {
        let mut s = String::from("{\"x\":");
        s.push_str(&"[".repeat(10_000));
        assert_eq!(parse(s.as_bytes(), RECV), Err(StatusLineError::Malformed));
    }
}
