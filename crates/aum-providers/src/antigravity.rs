//! Gemini source: the Antigravity CLI's own quota report (P-008, I-016).
//!
//! `agy usage --output-format json` (CLI 1.5.22+) prints the signed-in account's
//! quota without starting an agent turn. This module only parses that output; the
//! widget runs the command. Nothing here reads Antigravity's files or tokens.
//!
//! Rules (Astra review 2026-12-17):
//! - the reply must be a successful `usage` command with turn and token counters
//!   present and zero; anything else is unsafe and pauses automatic reads;
//! - unknown is never zero: a bucket without a valid remaining fraction becomes an
//!   "unavailable" row, never a 0% or 100% arc;
//! - only the Gemini group feeds the ring; other groups become detail rows;
//! - cycles start as `Unknown` (no elapsed marker) until [`qualify_cycles`] sees the
//!   same reset time on two readings;
//! - the output has no account id and no observation time, so `observed_at` is
//!   `None`: the widget shows when it checked, not when Google measured.

use aum_domain::{
    CycleSemantics, LimitWindow, Observation, PlanEvidence, ProviderId, SourceKind, UtcMillis,
    WindowKind, validate_used_percent,
};
use serde::Deserialize;
use serde_json::Value;

/// Largest reply accepted. Observed: 924 bytes.
pub const MAX_OUTPUT_BYTES: usize = 64 * 1024;
/// First CLI version with the `usage` subcommand.
pub const MIN_VERSION: [u32; 3] = [1, 5, 22];
/// The group the ring shows.
pub const GEMINI_GROUP: &str = "Gemini Models";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailKind {
    /// Not signed in to Antigravity.
    SignIn,
    /// Signed in with a Gemini API key: quota is not available.
    ApiKey,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageError {
    TooLarge,
    Malformed,
    /// The CLI reported a failure.
    Failed(FailKind),
    /// Missing or non-zero turn/token counters, or not the `usage` command.
    /// Automatic reads must stop: a future CLI might spend quota.
    Unsafe(&'static str),
}

/// One successful report.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub observation: Observation,
    /// Labels of buckets that exist but carry no usable remaining fraction.
    pub unavailable: Vec<String>,
}

#[derive(Deserialize)]
struct Root {
    status: Option<String>,
    num_turns: Option<Value>,
    usage: Option<Tokens>,
    response: Option<String>,
    command: Option<Command>,
}

#[derive(Deserialize)]
struct Tokens {
    input_tokens: Option<Value>,
    output_tokens: Option<Value>,
    thinking_tokens: Option<Value>,
    cache_read_tokens: Option<Value>,
    total_tokens: Option<Value>,
}

#[derive(Deserialize)]
struct Command {
    name: Option<String>,
    data: Option<Data>,
}

#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    #[serde(default)]
    name: String,
    #[serde(default)]
    buckets: Vec<Bucket>,
}

#[derive(Deserialize)]
struct Bucket {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    window: String,
    remaining_fraction: Option<Value>,
    reset_time: Option<String>,
}

/// `Some(true)` when the counter is present and zero, `Some(false)` when present
/// and non-zero (or not a number), `None` when absent.
fn zero(v: &Option<Value>) -> Option<bool> {
    v.as_ref().map(|v| v.as_f64() == Some(0.0))
}

fn spent(root: &Root) -> Result<(), &'static str> {
    let turns = zero(&root.num_turns).ok_or("no turn counter")?;
    let t = root.usage.as_ref().ok_or("no token counters")?;
    let total = zero(&t.total_tokens).ok_or("no token total")?;
    let parts = [
        &t.input_tokens,
        &t.output_tokens,
        &t.thinking_tokens,
        &t.cache_read_tokens,
    ];
    if !turns || !total || parts.iter().any(|p| zero(p) == Some(false)) {
        return Err("the check used a model turn or tokens");
    }
    Ok(())
}

fn classify(text: &str) -> FailKind {
    let t = text.to_ascii_lowercase();
    if t.contains("api key") || t.contains("api_key") {
        FailKind::ApiKey
    } else if [
        "sign in",
        "signin",
        "sign-in",
        "log in",
        "login",
        "authenticat",
        "unauthorized",
    ]
    .iter()
    .any(|k| t.contains(k))
    {
        FailKind::SignIn
    } else {
        FailKind::Other
    }
}

/// Window kind from the bucket's `window` value. Only "weekly" is observed; the
/// five-hour spellings are accepted defensively and still need qualification.
pub fn window_kind(window: &str) -> Option<WindowKind> {
    let w: String = window
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    match w.as_str() {
        "weekly" | "week" | "7d" | "sevenday" => Some(WindowKind::Weekly),
        "fivehour" | "fivehours" | "5h" | "5hour" | "5hours" | "5hr" => Some(WindowKind::FiveHour),
        _ => None,
    }
}

fn short_window(b: &Bucket) -> String {
    match window_kind(&b.window) {
        Some(WindowKind::Weekly) => "weekly".into(),
        Some(WindowKind::FiveHour) => "5 h".into(),
        _ if !b.name.is_empty() => b.name.clone(),
        _ if !b.window.is_empty() => b.window.clone(),
        _ => b.id.clone(),
    }
}

/// Valid fraction in `0..=1` as a used percentage; anything else is unknown.
fn used_percent(v: &Option<Value>) -> Option<f64> {
    let f = v.as_ref()?.as_f64()?;
    if !(0.0..=1.0).contains(&f) {
        return None;
    }
    validate_used_percent(100.0 * (1.0 - f)).ok()
}

fn is_gemini(g: &Group) -> bool {
    g.name.trim().eq_ignore_ascii_case(GEMINI_GROUP)
        || g.buckets.iter().any(|b| b.id.starts_with("gemini-"))
}

pub fn parse(bytes: &[u8], now: UtcMillis) -> Result<Reading, UsageError> {
    if bytes.len() > MAX_OUTPUT_BYTES {
        return Err(UsageError::TooLarge);
    }
    let root: Root = serde_json::from_slice(bytes).map_err(|_| UsageError::Malformed)?;
    let status = root.status.as_deref().ok_or(UsageError::Malformed)?;
    if status != "SUCCESS" {
        // A failure that still reports spending is unsafe; otherwise classify it.
        if zero(&root.num_turns) == Some(false)
            || root
                .usage
                .as_ref()
                .is_some_and(|t| zero(&t.total_tokens) == Some(false))
        {
            return Err(UsageError::Unsafe("the check used a model turn or tokens"));
        }
        return Err(UsageError::Failed(classify(
            root.response.as_deref().unwrap_or(status),
        )));
    }
    spent(&root).map_err(UsageError::Unsafe)?;
    let cmd = root.command.ok_or(UsageError::Unsafe("no command"))?;
    if cmd.name.as_deref() != Some("usage") {
        return Err(UsageError::Unsafe("not the usage command"));
    }
    let groups = cmd.data.map(|d| d.groups).unwrap_or_default();
    let main = groups.iter().position(is_gemini);
    let mut windows: Vec<LimitWindow> = Vec::new();
    let mut unavailable = Vec::new();
    for (gi, g) in groups.iter().enumerate() {
        for b in &g.buckets {
            let kind = match (Some(gi) == main, window_kind(&b.window)) {
                // Ring windows; a duplicate keeps its identity as a detail row.
                (true, Some(k)) if !windows.iter().any(|w| w.kind == k) => k,
                (true, _) => WindowKind::Other(format!("Gemini · {}", short_window(b))),
                (false, _) => WindowKind::Other(format!("{} · {}", g.name.trim(), short_window(b))),
            };
            let Some(used) = used_percent(&b.remaining_fraction) else {
                unavailable.push(kind.label().to_string());
                continue;
            };
            windows.push(LimitWindow {
                duration: kind.nominal_duration(),
                kind,
                used_percent: used,
                resets_at: b.reset_time.as_deref().and_then(UtcMillis::parse_rfc3339),
                started_at: None,
                semantics: CycleSemantics::Unknown,
            });
        }
    }
    Ok(Reading {
        observation: Observation {
            provider: ProviderId::Gemini,
            source: SourceKind::AntigravityCli,
            observed_at: None,
            received_at: now,
            account_ref: None,
            plan: PlanEvidence::Unknown,
            windows,
        },
        unavailable,
    })
}

/// A ring window's cycle is trusted once two readings report the same reset time
/// (within a minute). Its start is then its reset minus its own nominal length
/// (five hours or seven days, never mixed). A changed reset starts over.
pub fn qualify_cycles(prev: Option<&Observation>, next: &mut Observation) {
    for w in next.windows.iter_mut() {
        if !matches!(w.kind, WindowKind::FiveHour | WindowKind::Weekly) {
            continue;
        }
        let same = prev
            .and_then(|p| p.window(&w.kind))
            .and_then(|p| p.resets_at)
            .zip(w.resets_at)
            .is_some_and(|(a, b)| (a.0 - b.0).abs() <= 60_000);
        w.semantics = if same && w.duration.is_some() {
            CycleSemantics::FixedDerived
        } else {
            CycleSemantics::Unknown
        };
    }
}

/// Version from `agy --version` output such as `1.6.0`.
pub fn parse_version(text: &str) -> Option<[u32; 3]> {
    let token = text.split_whitespace().find(|t| {
        t.trim_start_matches('v')
            .starts_with(|c: char| c.is_ascii_digit())
    })?;
    let mut parts = token.trim_start_matches('v').split('.');
    let mut out = [0u32; 3];
    for slot in out.iter_mut() {
        let digits: String = parts
            .next()?
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        *slot = digits.parse().ok()?;
    }
    Some(out)
}

/// Has the `usage` subcommand.
pub fn supports_usage(v: [u32; 3]) -> bool {
    v >= MIN_VERSION
}

/// Tested by the I-016 probe (1.6.x). Newer builds are used but labeled untested.
pub fn qualified(v: [u32; 3]) -> bool {
    v[0] == 1 && v[1] == 6
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: UtcMillis = UtcMillis(1_797_600_000_000);

    /// Shape observed on 2026-12-17 (CLI 1.6.0), response text shortened.
    const WEEKLY_ONLY: &str = r#"{"conversation_id":"","status":"SUCCESS","response":"Gemini Models\tWeekly Limit Remaining\t68%","duration_seconds":0,"num_turns":0,
      "usage":{"input_tokens":0,"output_tokens":0,"thinking_tokens":0,"cache_read_tokens":0,"total_tokens":0},
      "command":{"name":"usage","data":{"description":"d","groups":[{"name":"Gemini Models","description":"Models within this group: example model",
      "buckets":[{"id":"gemini-weekly","name":"Weekly Limit Remaining","description":"x","window":"weekly","remaining_fraction":0.6789,"reset_time":"2026-12-24T12:00:00Z"}]}]}}}"#;

    fn with(groups: &str) -> String {
        format!(
            r#"{{"status":"SUCCESS","num_turns":0,"usage":{{"input_tokens":0,"output_tokens":0,"total_tokens":0}},"command":{{"name":"usage","data":{{"groups":{groups}}}}}}}"#
        )
    }

    #[test]
    fn weekly_only_maps_to_the_inner_ring() {
        let r = parse(WEEKLY_ONLY.as_bytes(), NOW).unwrap();
        let o = &r.observation;
        assert_eq!(o.provider, ProviderId::Gemini);
        assert_eq!(o.source, SourceKind::AntigravityCli);
        assert_eq!(o.observed_at, None, "no provider observation time");
        assert_eq!(o.received_at, NOW);
        assert_eq!(o.windows.len(), 1);
        let w = o.window(&WindowKind::Weekly).unwrap();
        assert!((w.used_percent - 32.11).abs() < 1e-9);
        assert_eq!(
            w.resets_at,
            UtcMillis::parse_rfc3339("2026-12-24T12:00:00Z")
        );
        assert_eq!(
            w.semantics,
            CycleSemantics::Unknown,
            "no marker before qualification"
        );
        assert!(
            o.window(&WindowKind::FiveHour).is_none(),
            "outer track stays missing"
        );
        assert!(r.unavailable.is_empty());
    }

    #[test]
    fn five_hour_and_other_groups_never_fill_the_wrong_arc() {
        let json = with(
            r#"[{"name":"Other Models","buckets":[{"id":"other-weekly","window":"weekly","remaining_fraction":0.1}]},
                {"name":"Gemini Models","buckets":[
                  {"id":"gemini-weekly","window":"weekly","remaining_fraction":1,"reset_time":"2026-12-24T12:00:00Z"},
                  {"id":"gemini-5h","window":"five_hour","remaining_fraction":0},
                  {"id":"gemini-weekly-2","name":"Extra","window":"weekly","remaining_fraction":0.5}]}]"#,
        );
        let o = parse(json.as_bytes(), NOW).unwrap().observation;
        // Group order does not matter; the Gemini group fills the ring.
        assert_eq!(o.window(&WindowKind::Weekly).unwrap().used_percent, 0.0);
        assert_eq!(o.window(&WindowKind::FiveHour).unwrap().used_percent, 100.0);
        let others: Vec<&str> = o
            .windows
            .iter()
            .filter_map(|w| match &w.kind {
                WindowKind::Other(n) => Some(n.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(others, ["Other Models · weekly", "Gemini · weekly"]);
    }

    #[test]
    fn invalid_or_missing_fractions_are_unavailable_not_zero() {
        let json = with(
            r#"[{"name":"Gemini Models","buckets":[
                {"id":"gemini-weekly","window":"weekly"},
                {"id":"gemini-5h","window":"5h","remaining_fraction":1.2},
                {"id":"gemini-x","name":"Count","window":"daily","remaining_fraction":"half"}]}]"#,
        );
        let r = parse(json.as_bytes(), NOW).unwrap();
        assert!(r.observation.windows.is_empty());
        assert_eq!(r.unavailable, ["Weekly", "Five hours", "Gemini · Count"]);
        // No groups at all: a valid, empty reading.
        let r = parse(with("[]").as_bytes(), NOW).unwrap();
        assert!(r.observation.windows.is_empty() && r.unavailable.is_empty());
    }

    #[test]
    fn spending_or_missing_counters_are_unsafe() {
        let turn = WEEKLY_ONLY.replace(r#""num_turns":0"#, r#""num_turns":1"#);
        assert!(matches!(
            parse(turn.as_bytes(), NOW),
            Err(UsageError::Unsafe(_))
        ));
        let tokens = WEEKLY_ONLY.replace(r#""total_tokens":0"#, r#""total_tokens":12"#);
        assert!(matches!(
            parse(tokens.as_bytes(), NOW),
            Err(UsageError::Unsafe(_))
        ));
        let thinking = WEEKLY_ONLY.replace(r#""thinking_tokens":0"#, r#""thinking_tokens":3"#);
        assert!(matches!(
            parse(thinking.as_bytes(), NOW),
            Err(UsageError::Unsafe(_))
        ));
        let no_turns = WEEKLY_ONLY.replace(r#""num_turns":0,"#, "");
        assert!(matches!(
            parse(no_turns.as_bytes(), NOW),
            Err(UsageError::Unsafe(_))
        ));
        let no_usage = r#"{"status":"SUCCESS","num_turns":0,"command":{"name":"usage"}}"#;
        assert!(matches!(
            parse(no_usage.as_bytes(), NOW),
            Err(UsageError::Unsafe(_))
        ));
        let other_cmd = WEEKLY_ONLY.replace(r#""name":"usage""#, r#""name":"chat""#);
        assert!(matches!(
            parse(other_cmd.as_bytes(), NOW),
            Err(UsageError::Unsafe(_))
        ));
    }

    #[test]
    fn failures_are_classified_and_malformed_is_rejected() {
        let f = |text: &str| {
            let j = format!(r#"{{"status":"ERROR","num_turns":0,"response":"{text}"}}"#);
            parse(j.as_bytes(), NOW)
        };
        assert_eq!(
            f("Please sign in to continue"),
            Err(UsageError::Failed(FailKind::SignIn))
        );
        assert_eq!(
            f("Not authenticated"),
            Err(UsageError::Failed(FailKind::SignIn))
        );
        assert_eq!(
            f("usage is not available with an API key"),
            Err(UsageError::Failed(FailKind::ApiKey))
        );
        assert_eq!(
            f("backend unavailable"),
            Err(UsageError::Failed(FailKind::Other))
        );
        let spent_fail = r#"{"status":"ERROR","num_turns":2}"#;
        assert!(matches!(
            parse(spent_fail.as_bytes(), NOW),
            Err(UsageError::Unsafe(_))
        ));
        assert_eq!(parse(b"not json", NOW), Err(UsageError::Malformed));
        assert_eq!(parse(b"{}", NOW), Err(UsageError::Malformed));
        let big = vec![b' '; MAX_OUTPUT_BYTES + 1];
        assert_eq!(parse(&big, NOW), Err(UsageError::TooLarge));
    }

    #[test]
    fn cycles_qualify_only_on_a_repeated_reset() {
        let first = parse(WEEKLY_ONLY.as_bytes(), NOW).unwrap().observation;
        let mut second = first.clone();
        qualify_cycles(None, &mut second);
        assert_eq!(second.windows[0].semantics, CycleSemantics::Unknown);
        qualify_cycles(Some(&first), &mut second);
        let w = &second.windows[0];
        assert_eq!(w.semantics, CycleSemantics::FixedDerived);
        // Seven days for the weekly window: start = reset - 7 d.
        assert_eq!(
            w.cycle_start(),
            w.resets_at
                .map(|r| r.minus(aum_domain::Millis(7 * 86_400_000)))
        );
        // A moved reset starts over.
        let mut moved = second.clone();
        moved.windows[0].resets_at = moved.windows[0]
            .resets_at
            .map(|r| r.plus(aum_domain::Millis(3_600_000)));
        qualify_cycles(Some(&second), &mut moved);
        assert_eq!(moved.windows[0].semantics, CycleSemantics::Unknown);
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("1.6.0\n"), Some([1, 6, 0]));
        assert_eq!(parse_version("agy v1.5.22"), Some([1, 5, 22]));
        assert_eq!(parse_version("garbage"), None);
        assert!(supports_usage([1, 5, 22]) && !supports_usage([1, 5, 21]));
        assert!(qualified([1, 6, 3]) && !qualified([1, 7, 0]) && !qualified([1, 5, 22]));
    }
}
