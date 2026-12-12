//! Claude source C2: the official Claude client's local usage cache (owner Q7).
//!
//! `~/.claude.json` is written by Claude Code / the VS Code extension. It also holds
//! account profile data, so only the allowlisted `cachedUsageUtilization` key is
//! deserialized; every other key is skipped by serde without being materialized.
//! The credential file (`.credentials.json`) is never opened by this module.
//!
//! Undocumented and subject to change: unknown or missing fields degrade to
//! "unavailable", never to zero (I-000 report).

use aum_domain::{
    AccountRef, CycleSemantics, LimitWindow, Observation, PlanEvidence, ProviderId, SourceKind,
    UtcMillis, WindowKind,
};
use serde::Deserialize;

/// Largest cache file accepted. Observed size is about 190 KB (I-000b).
pub const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum CacheError {
    TooLarge,
    /// Not valid JSON, e.g. read during a partial write. Keep the last good value.
    Malformed,
    /// The allowlisted key is absent (signed out, never fetched, or format changed).
    Absent,
    /// The key exists but lacks `fetchedAtMs`; data cannot be dated.
    Undated,
}

#[derive(Deserialize)]
struct Root {
    #[serde(rename = "cachedUsageUtilization")]
    cached: Option<Cached>,
}

#[derive(Deserialize)]
struct Cached {
    #[serde(rename = "fetchedAtMs")]
    fetched_at_ms: Option<i64>,
    #[serde(rename = "accountUuid")]
    account_uuid: Option<String>,
    utilization: Option<Utilization>,
}

#[derive(Deserialize)]
struct Utilization {
    five_hour: Option<RawWindow>,
    seven_day: Option<RawWindow>,
    seven_day_breakdown: Option<Breakdown>,
}

#[derive(Deserialize)]
struct RawWindow {
    utilization: Option<f64>,
    utilization_precise: Option<f64>,
    resets_at: Option<String>,
}

#[derive(Deserialize)]
struct Breakdown {
    window_started_at: Option<String>,
}

/// A dated reading from the cache. `observation.observed_at` is `fetchedAtMs`.
#[derive(Debug, Clone, PartialEq)]
pub struct CacheReading {
    pub fetched_at: UtcMillis,
    pub observation: Observation,
    /// Windows present in the payload but rejected as malformed (for diagnostics).
    pub rejected_windows: Vec<&'static str>,
}

/// Parses the whole `~/.claude.json` content, extracting only the usage cache.
pub fn parse(bytes: &[u8], received_at: UtcMillis) -> Result<CacheReading, CacheError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(CacheError::TooLarge);
    }
    let root: Root = serde_json::from_slice(bytes).map_err(|_| CacheError::Malformed)?;
    let cached = root.cached.ok_or(CacheError::Absent)?;
    let fetched_at = cached
        .fetched_at_ms
        .and_then(UtcMillis::from_unix_millis)
        .ok_or(CacheError::Undated)?;

    let mut windows = Vec::new();
    let mut rejected = Vec::new();
    if let Some(u) = cached.utilization {
        let weekly_start = u
            .seven_day_breakdown
            .and_then(|b| b.window_started_at)
            .and_then(|s| UtcMillis::parse_rfc3339(&s));
        for (name, raw, kind, explicit_start) in [
            ("five_hour", u.five_hour, WindowKind::FiveHour, None),
            ("seven_day", u.seven_day, WindowKind::Weekly, weekly_start),
        ] {
            let Some(raw) = raw else { continue };
            match convert(raw, kind, explicit_start) {
                Ok(Some(w)) => windows.push(w),
                Ok(None) => {}
                Err(()) => rejected.push(name),
            }
        }
    }

    Ok(CacheReading {
        fetched_at,
        observation: Observation {
            provider: ProviderId::Claude,
            source: SourceKind::ClaudeClientCache,
            observed_at: Some(fetched_at),
            received_at,
            account_ref: cached.account_uuid.and_then(AccountRef::new),
            plan: PlanEvidence::Unknown,
            windows,
        },
        rejected_windows: rejected,
    })
}

/// `Ok(None)`: window object present with neither utilization nor reset.
/// An unstarted window (utilization 0, no reset) is kept as a true 0% with unknown
/// reset. `Err`: malformed.
fn convert(
    raw: RawWindow,
    kind: WindowKind,
    explicit_start: Option<UtcMillis>,
) -> Result<Option<LimitWindow>, ()> {
    let used = raw.utilization_precise.or(raw.utilization);
    let resets_at = match raw.resets_at.as_deref() {
        Some(s) => Some(UtcMillis::parse_rfc3339(s).ok_or(())?),
        None => None,
    };
    let Some(used) = used else {
        return if resets_at.is_none() {
            Ok(None)
        } else {
            Err(())
        };
    };
    let used = aum_domain::validate_used_percent(used).map_err(|_| ())?;
    let duration = kind.nominal_duration();
    let (started_at, semantics) = match (explicit_start, resets_at, duration) {
        // Weekly: provider states the start; accept only if consistent with the end.
        (Some(s), Some(end), Some(d)) if end.since(s) == d => {
            (Some(s), CycleSemantics::FixedExplicit)
        }
        (Some(_), _, _) => (None, CycleSemantics::Unknown),
        // Five-hour: documented as fixed from first message; derived start, to be
        // re-validated by observing stable resets_at (owner Q3, I-000b).
        (None, Some(_), Some(_)) => (None, CycleSemantics::FixedDerived),
        _ => (None, CycleSemantics::Unknown),
    };
    Ok(Some(LimitWindow {
        kind,
        used_percent: used,
        resets_at,
        duration,
        started_at,
        semantics,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECV: UtcMillis = UtcMillis(1_797_105_000_000);

    fn fixture(name: &str) -> Vec<u8> {
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    #[test]
    fn parses_observed_shape_and_ignores_profile_data() {
        let r = parse(&fixture("claude_cache_active.json"), RECV).unwrap();
        assert_eq!(r.fetched_at.to_utc_string(), "2026-12-12 20:15:08 UTC");
        let o = &r.observation;
        assert_eq!(o.observed_at, Some(r.fetched_at));
        assert_eq!(
            o.account_ref.as_ref().map(AccountRef::expose),
            Some("00000000-0000-4000-8000-000000000001")
        );
        let fh = o.window(&WindowKind::FiveHour).unwrap();
        assert_eq!(fh.used_percent, 56.9);
        assert_eq!(fh.semantics, CycleSemantics::FixedDerived);
        assert_eq!(
            fh.resets_at.unwrap().to_utc_string(),
            "2026-12-12 22:20:00 UTC"
        );
        let wk = o.window(&WindowKind::Weekly).unwrap();
        assert_eq!(wk.used_percent, 25.3);
        assert_eq!(wk.semantics, CycleSemantics::FixedExplicit);
        assert!(wk.elapsed_percent(RECV).is_some());
        assert!(r.rejected_windows.is_empty());
        // Debug output must not contain the synthetic profile canary.
        assert!(!format!("{r:?}").contains("CANARY"));
    }

    #[test]
    fn unstarted_five_hour_window_is_reported_zero_with_unknown_reset() {
        // Observed on 2026-12-11: utilization 0 and resets_at null before first use.
        let r = parse(&fixture("claude_cache_idle.json"), RECV).unwrap();
        let fh = r.observation.window(&WindowKind::FiveHour).unwrap();
        assert_eq!(fh.used_percent, 0.0);
        assert_eq!(fh.resets_at, None);
        assert_eq!(fh.semantics, CycleSemantics::Unknown);
        assert_eq!(
            fh.elapsed_percent(RECV),
            None,
            "no marker for an unstarted window"
        );
        assert!(r.observation.window(&WindowKind::Weekly).is_some());
    }

    #[test]
    fn window_with_neither_value_nor_reset_is_skipped() {
        let json = br#"{"cachedUsageUtilization":{"fetchedAtMs":1797105000000,"utilization":{"five_hour":{"utilization":null,"resets_at":null}}}}"#;
        assert!(parse(json, RECV).unwrap().observation.windows.is_empty());
    }

    #[test]
    fn rejects_out_of_range_and_bad_dates_per_window() {
        let r = parse(&fixture("claude_cache_malformed_windows.json"), RECV).unwrap();
        assert_eq!(r.rejected_windows, vec!["five_hour", "seven_day"]);
        assert!(r.observation.windows.is_empty());
    }

    #[test]
    fn inconsistent_weekly_start_drops_to_unknown_semantics() {
        let json = br#"{"cachedUsageUtilization":{"fetchedAtMs":1797105000000,"utilization":{
            "seven_day":{"utilization":10,"resets_at":"2026-12-15T05:00:00Z"},
            "seven_day_breakdown":{"window_started_at":"2026-12-09T05:00:00Z"}}}}"#;
        let r = parse(json, RECV).unwrap();
        let wk = r.observation.window(&WindowKind::Weekly).unwrap();
        assert_eq!(wk.semantics, CycleSemantics::Unknown);
        assert_eq!(wk.elapsed_percent(RECV), None);
    }

    #[test]
    fn error_cases() {
        assert_eq!(
            parse(b"{\"cachedUsageUtilization\":", RECV),
            Err(CacheError::Malformed)
        );
        assert_eq!(parse(b"{\"projects\":{}}", RECV), Err(CacheError::Absent));
        assert_eq!(
            parse(b"{\"cachedUsageUtilization\":{\"utilization\":{}}}", RECV),
            Err(CacheError::Undated)
        );
        assert_eq!(
            parse(
                b"{\"cachedUsageUtilization\":{\"fetchedAtMs\":1797105000}}",
                RECV
            ),
            Err(CacheError::Undated),
            "seconds passed as ms"
        );
        let big = vec![b' '; MAX_FILE_BYTES + 1];
        assert_eq!(parse(&big, RECV), Err(CacheError::TooLarge));
    }

    #[test]
    fn tolerates_unknown_and_codenamed_keys() {
        let json = br#"{"cachedUsageUtilization":{"fetchedAtMs":1797105000000,"newThing":[1,2],
            "utilization":{"tangelo":null,"amber_cistern":{"x":1},"five_hour":{"utilization":3,"resets_at":"2026-12-12T22:20:00Z","extra":true}}}}"#;
        let r = parse(json, RECV).unwrap();
        assert_eq!(r.observation.windows.len(), 1);
    }
}
