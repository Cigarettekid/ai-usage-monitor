//! View model for the spike: provider readings (demo or live) and display text.
//!
//! Live mode reuses the I-001 readers unchanged: the Claude cache parser (never the
//! credential file) and the read-only Codex app-server client.

use std::path::PathBuf;
use std::time::Duration;

use aum_domain::{
    CycleSemantics, HOUR, LimitWindow, Millis, Observation, PlanEvidence, ProviderId, ResetState,
    SourceKind, UtcMillis, WindowKind,
};
use aum_providers::claude_cache;
use aum_providers::codex::{client, discovery, process};

/// Data older than this is drawn muted with a clock badge (spike placeholder value).
pub const STALE_AFTER: Millis = Millis(HOUR.0);

#[derive(Clone, Debug)]
pub enum Feed {
    Loading,
    Ready(Observation),
    Unavailable(String),
}

#[derive(Clone, Debug)]
pub struct ProviderView {
    pub provider: ProviderId,
    pub feed: Feed,
}

impl ProviderView {
    pub fn observation(&self) -> Option<&Observation> {
        match &self.feed {
            Feed::Ready(o) => Some(o),
            _ => None,
        }
    }
}

/// Ring and chip state for one provider at `now`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Freshness {
    Live,
    Cached,
    Stale,
    Missing,
}

pub fn freshness(v: &ProviderView, now: UtcMillis) -> Freshness {
    let Some(o) = v.observation() else {
        return Freshness::Missing;
    };
    let age = o.age(now);
    if age.0 > STALE_AFTER.0 {
        Freshness::Stale
    } else if o.source == SourceKind::ClaudeClientCache {
        Freshness::Cached
    } else {
        Freshness::Live
    }
}

pub fn chip_text(v: &ProviderView, now: UtcMillis) -> String {
    match &v.feed {
        Feed::Loading => "Connecting".into(),
        Feed::Unavailable(_) => "Unavailable".into(),
        Feed::Ready(o) => match freshness(v, now) {
            Freshness::Live => "Live".into(),
            Freshness::Cached => format!("Cached · {}", short_span(o.age(now))),
            Freshness::Stale => format!("Stale · {}", short_span(o.age(now))),
            Freshness::Missing => "Unavailable".into(),
        },
    }
}

pub fn plan_text(o: &Observation) -> String {
    match &o.plan {
        PlanEvidence::Detected(p) => format!("{} (detected)", capitalize(p)),
        PlanEvidence::Unofficial(p) => format!("{} (unofficial)", capitalize(p)),
        PlanEvidence::Manual(p) => format!("{} (manual)", capitalize(p)),
        PlanEvidence::Unknown => "Unknown plan".into(),
    }
}

/// Second header line: honest about where the numbers came from and how old they are.
pub fn subtitle(v: &ProviderView, now: UtcMillis) -> String {
    match &v.feed {
        Feed::Loading => "Reading usage…".into(),
        Feed::Unavailable(why) => why.clone(),
        Feed::Ready(o) => {
            let age = short_span(o.age(now));
            match o.source {
                SourceKind::ClaudeClientCache => {
                    format!("As of Claude Code's last usage update · {age} ago")
                }
                _ => format!("Verified {age} ago"),
            }
        }
    }
}

/// Footer lines per provider (source and the trusted-mode caveat, P-006 wording
/// corrected by the I-000b finding that ordinary responses do not refresh the cache).
pub fn footer(v: &ProviderView, every: &str) -> Vec<String> {
    match v.provider {
        ProviderId::Claude => vec![
            "Source: Claude app cache (unofficial, read-only)".into(),
            format!("Checks /usage: {every}. Refresh Claude"),
            "from the tray icon. Age follows the last fetch.".into(),
        ],
        ProviderId::Codex => vec![
            "Source: Codex app server (read-only)".into(),
            format!("Reads: {every}."),
        ],
    }
}

pub struct RowText {
    pub label: String,
    pub value: String,
    pub used: f64,
    pub elapsed: Option<f64>,
    pub line1: String,
    pub line2: String,
    pub awaiting: bool,
}

pub fn rows(o: &Observation, now: UtcMillis) -> Vec<RowText> {
    let mut out: Vec<&LimitWindow> = o.windows.iter().collect();
    out.sort_by_key(|w| match w.kind {
        WindowKind::FiveHour => 0,
        WindowKind::Weekly => 1,
        WindowKind::Other(_) => 2,
    });
    out.into_iter().map(|w| row(w, now)).collect()
}

fn row(w: &LimitWindow, now: UtcMillis) -> RowText {
    let used = w.used_percent;
    let value = format!("{} used · {} left", pct(used), pct(100.0 - used));
    let state = w.reset_state(now);
    let awaiting = matches!(state, ResetState::AwaitingConfirmation);
    let elapsed = if awaiting {
        None
    } else {
        w.elapsed_percent(now)
    };
    let line1 = match state {
        ResetState::In(left) => match (w.cycle_start(), elapsed) {
            (Some(s), Some(_)) => format!(
                "{} elapsed · resets in {}",
                short_span(now.since(s)),
                short_span(left)
            ),
            _ => format!("Resets in {}", short_span(left)),
        },
        ResetState::AwaitingConfirmation => {
            "Expected reset passed · awaiting a fresh reading".into()
        }
        ResetState::Unknown => match w.semantics {
            CycleSemantics::Unknown if used == 0.0 => "Not started".into(),
            _ => "Reset time unknown".into(),
        },
    };
    let line2 = match w.resets_at {
        Some(t) if !awaiting => crate::localtime::format(t),
        Some(t) => format!("Expected {}", crate::localtime::format(t)),
        None => String::new(),
    };
    RowText {
        label: w.kind.label().to_string(),
        value,
        used,
        elapsed,
        line1,
        line2,
        awaiting,
    }
}

pub fn pct(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{:.0}%", v)
    } else {
        format!("{:.1}%", v)
    }
}

/// Rounded span for labels: `2 d 3 h`, `1 h 30 m`, `12 min`, `now`.
pub fn short_span(d: Millis) -> String {
    let m = d.0.max(0) / 60_000;
    if m < 1 {
        "under 1 min".into()
    } else if m < 60 {
        format!("{m} min")
    } else if m < 24 * 60 {
        format!("{} h {} m", m / 60, m % 60)
    } else {
        format!("{} d {} h", m / 1440, (m % 1440) / 60)
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// ---------------- demo data ----------------

fn win(
    kind: WindowKind,
    used: f64,
    resets_in: Millis,
    dur: Millis,
    sem: CycleSemantics,
    now: UtcMillis,
) -> LimitWindow {
    LimitWindow {
        kind,
        used_percent: used,
        resets_at: Some(now.plus(resets_in)),
        duration: Some(dur),
        started_at: None,
        semantics: sem,
    }
}

pub fn demo(now: UtcMillis) -> Vec<ProviderView> {
    let min = |m: i64| Millis(m * 60_000);
    let claude = Observation {
        provider: ProviderId::Claude,
        source: SourceKind::ClaudeClientCache,
        observed_at: Some(now.minus(min(12))),
        received_at: now,
        account_ref: None,
        plan: PlanEvidence::Unknown,
        windows: vec![
            win(
                WindowKind::FiveHour,
                56.9,
                min(110),
                min(300),
                CycleSemantics::FixedDerived,
                now,
            ),
            win(
                WindowKind::Weekly,
                25.3,
                min(56 * 60),
                min(7 * 1440),
                CycleSemantics::FixedDerived,
                now,
            ),
        ],
    };
    let codex = Observation {
        provider: ProviderId::Codex,
        source: SourceKind::CodexAppServer,
        observed_at: Some(now.minus(min(2))),
        received_at: now,
        account_ref: None,
        plan: PlanEvidence::Detected("plus".into()),
        windows: vec![
            win(
                WindowKind::FiveHour,
                80.0,
                min(210),
                min(300),
                CycleSemantics::FixedDerived,
                now,
            ),
            win(
                WindowKind::Weekly,
                19.0,
                min(2 * 1440),
                min(7 * 1440),
                CycleSemantics::FixedDerived,
                now,
            ),
        ],
    };
    vec![
        ProviderView {
            provider: ProviderId::Claude,
            feed: Feed::Ready(claude),
        },
        ProviderView {
            provider: ProviderId::Codex,
            feed: Feed::Ready(codex),
        },
    ]
}

// ---------------- live data (reuses I-001 readers) ----------------

pub fn claude_cache_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

pub fn read_claude(now: UtcMillis) -> Feed {
    let Some(dir) = claude_cache_dir() else {
        return Feed::Unavailable("Home folder not found".into());
    };
    match std::fs::read(dir.join(".claude.json")) {
        Err(_) => Feed::Unavailable("Claude Code not found on this PC".into()),
        Ok(bytes) => match claude_cache::parse(&bytes, now) {
            Ok(r) => Feed::Ready(r.observation),
            Err(_) => Feed::Unavailable("Waiting for Claude Code activity".into()),
        },
    }
}

pub fn read_codex(now: impl Fn() -> UtcMillis) -> Feed {
    let installs = discovery::find_installs(&discovery::default_roots());
    let Some(inst) = installs.first() else {
        return Feed::Unavailable("Codex not found on this PC".into());
    };
    let Ok(mut t) = process::ProcessTransport::spawn(&inst.exe, &process::default_workdir()) else {
        return Feed::Unavailable("Codex could not be started".into());
    };
    let r = client::read_once(&mut t, Duration::from_secs(10), &now);
    let _ = t.shutdown(Duration::from_secs(3));
    match r {
        Ok(out) => Feed::Ready(out.limits.observation),
        Err(_) => Feed::Unavailable("Sign in using the provider".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_and_percentages() {
        assert_eq!(short_span(Millis(30_000)), "under 1 min");
        assert_eq!(short_span(Millis(12 * 60_000)), "12 min");
        assert_eq!(short_span(Millis(90 * 60_000)), "1 h 30 m");
        assert_eq!(short_span(Millis((2 * 1440 + 3 * 60) * 60_000)), "2 d 3 h");
        assert_eq!(pct(80.0), "80%");
        assert_eq!(pct(56.9), "56.9%");
    }

    #[test]
    fn demo_rows_have_elapsed_markers_and_honest_chips() {
        let now = UtcMillis(1_797_100_000_000);
        let views = demo(now);
        let claude = views[0].observation().unwrap();
        let rows = rows(claude, now);
        assert_eq!(rows[0].label, "Five hours");
        assert!(rows[0].elapsed.is_some());
        assert!(chip_text(&views[0], now).starts_with("Cached"));
        assert_eq!(chip_text(&views[1], now), "Live");
    }

    #[test]
    fn passed_reset_is_awaiting_not_zero() {
        let now = UtcMillis(1_797_100_000_000);
        let views = demo(now);
        let later = now.plus(Millis(4 * 3_600_000));
        let r = &rows(views[1].observation().unwrap(), later)[0];
        assert!(r.awaiting);
        assert!(r.elapsed.is_none());
        assert_eq!(r.value, "80% used · 20% left");
        assert!(r.line1.contains("awaiting a fresh reading"));
        assert_eq!(freshness(&views[1], later), Freshness::Stale);
    }

    #[test]
    fn missing_feed_is_never_zero() {
        let v = ProviderView {
            provider: ProviderId::Codex,
            feed: Feed::Unavailable("Codex not found on this PC".into()),
        };
        assert_eq!(freshness(&v, UtcMillis(0)), Freshness::Missing);
        assert_eq!(subtitle(&v, UtcMillis(0)), "Codex not found on this PC");
    }
}
