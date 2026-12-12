//! Codex app-server JSON-RPC messages (stdio, newline-delimited JSON).
//!
//! Field names were verified against `codex app-server generate-json-schema` for
//! codex-cli 0.177.3 (I-000). Only read methods are representable: the outbound
//! allowlist is enforced by construction ([`ClientMessage`] has no other variants)
//! and again at the transport boundary ([`is_allowed_outbound`]).

use std::collections::BTreeMap;

use aum_domain::{
    AccountRef, CycleSemantics, LimitWindow, Millis, Observation, PlanEvidence, ProviderId,
    SourceKind, UtcMillis, WindowKind,
};
use serde::Deserialize;
use serde_json::{Value, json};

/// Methods this client may ever send. Everything else (turns, threads, login,
/// logout, `account/rateLimitResetCredit/consume`, ...) is rejected.
pub const OUTBOUND_ALLOWLIST: [&str; 4] = [
    "initialize",
    "initialized",
    "account/read",
    "account/rateLimits/read",
];

/// Server notification carrying updated limits.
pub const RATE_LIMITS_UPDATED: &str = "account/rateLimits/updated";

/// Maximum accepted line from the server (SECURITY.md).
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;

pub fn is_allowed_outbound(method: &str) -> bool {
    OUTBOUND_ALLOWLIST.contains(&method)
}

/// The only messages the client can construct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientMessage {
    Initialize { id: u64 },
    Initialized,
    AccountRead { id: u64 },
    RateLimitsRead { id: u64 },
}

impl ClientMessage {
    pub fn method(self) -> &'static str {
        match self {
            ClientMessage::Initialize { .. } => "initialize",
            ClientMessage::Initialized => "initialized",
            ClientMessage::AccountRead { .. } => "account/read",
            ClientMessage::RateLimitsRead { .. } => "account/rateLimits/read",
        }
    }

    /// Serializes to one JSON line (without the trailing newline).
    pub fn to_line(self) -> String {
        let v = match self {
            ClientMessage::Initialize { id } => json!({
                "id": id, "method": "initialize",
                "params": { "clientInfo": { "name": "ai_usage_monitor", "title": "AI Usage Monitor", "version": env!("CARGO_PKG_VERSION") } }
            }),
            ClientMessage::Initialized => json!({ "method": "initialized" }),
            // refreshToken false: never ask the client to refresh credentials (SECURITY.md).
            ClientMessage::AccountRead { id } => {
                json!({ "id": id, "method": "account/read", "params": { "refreshToken": false } })
            }
            ClientMessage::RateLimitsRead { id } => {
                json!({ "id": id, "method": "account/rateLimits/read" })
            }
        };
        debug_assert!(is_allowed_outbound(self.method()));
        v.to_string()
    }
}

/// A classified inbound line.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerMessage {
    Response {
        id: u64,
        result: Value,
    },
    Error {
        id: Option<u64>,
        code: i64,
        message_len: usize,
    },
    Notification {
        method: String,
        params: Value,
    },
    /// Server-to-client request (approvals etc.). Never answered positively.
    Request {
        method: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum FrameError {
    TooLarge,
    Malformed,
}

pub fn classify(line: &str) -> Result<ServerMessage, FrameError> {
    if line.len() > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge);
    }
    let v: Value = serde_json::from_str(line).map_err(|_| FrameError::Malformed)?;
    let obj = v.as_object().ok_or(FrameError::Malformed)?;
    let id = obj.get("id").and_then(Value::as_u64);
    let method = obj.get("method").and_then(Value::as_str);
    match (id, method) {
        (Some(_), Some(m)) => Ok(ServerMessage::Request {
            method: m.to_owned(),
        }),
        (None, Some(m)) => Ok(ServerMessage::Notification {
            method: m.to_owned(),
            params: obj.get("params").cloned().unwrap_or(Value::Null),
        }),
        (id, None) => {
            if let Some(err) = obj.get("error") {
                // Error messages may echo account details; keep only code and length.
                Ok(ServerMessage::Error {
                    id,
                    code: err.get("code").and_then(Value::as_i64).unwrap_or(0),
                    message_len: err
                        .get("message")
                        .and_then(Value::as_str)
                        .map_or(0, str::len),
                })
            } else if let (Some(id), Some(result)) = (id, obj.get("result")) {
                Ok(ServerMessage::Response {
                    id,
                    result: result.clone(),
                })
            } else {
                Err(FrameError::Malformed)
            }
        }
    }
}

// ----- account/read -----

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AccountResponse {
    account: Option<Account>,
    #[serde(default)]
    requires_openai_auth: bool,
    user_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    #[serde(rename = "type")]
    kind: String,
    plan_type: Option<String>,
}

/// What the widget needs from `account/read`. The email is never deserialized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInfo {
    pub signed_in_with_chatgpt: bool,
    /// `"chatgpt"`, `"apiKey"`, `"amazonBedrock"`, `"gcp"`, or `None` when signed out.
    pub account_type: Option<String>,
    pub plan: PlanEvidence,
    pub user_ref: Option<AccountRef>,
    pub requires_openai_auth: bool,
}

pub fn parse_account(result: &Value) -> Result<AccountInfo, FrameError> {
    let r: AccountResponse =
        serde_json::from_value(result.clone()).map_err(|_| FrameError::Malformed)?;
    let kind = r.account.as_ref().map(|a| a.kind.clone());
    let plan = match r.account.as_ref().and_then(|a| a.plan_type.clone()) {
        Some(p) if p != "unknown" && !p.is_empty() => PlanEvidence::Detected(p),
        _ => PlanEvidence::Unknown,
    };
    Ok(AccountInfo {
        signed_in_with_chatgpt: kind.as_deref() == Some("chatgpt"),
        account_type: kind,
        plan,
        user_ref: r.user_id.and_then(AccountRef::new),
        requires_openai_auth: r.requires_openai_auth,
    })
}

// ----- account/rateLimits/read and account/rateLimits/updated -----

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RateLimitsResponse {
    account_id: Option<String>,
    rate_limits: Option<Snapshot>,
    rate_limits_by_limit_id: Option<BTreeMap<String, Option<Snapshot>>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    limit_id: Option<String>,
    limit_name: Option<String>,
    plan_type: Option<String>,
    primary: Option<RawWindow>,
    secondary: Option<RawWindow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawWindow {
    used_percent: f64,
    window_duration_mins: Option<i64>,
    resets_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RateLimitsReading {
    pub observation: Observation,
    /// Windows present but rejected as malformed, as `limitId/slot`.
    pub rejected: Vec<String>,
}

/// Parses an `account/rateLimits/read` result. Prefers `rateLimitsByLimitId`; the
/// legacy single snapshot is used only when the map is absent (PROVIDER_CAPABILITIES.md).
pub fn parse_rate_limits(
    result: &Value,
    received_at: UtcMillis,
) -> Result<RateLimitsReading, FrameError> {
    let r: RateLimitsResponse =
        serde_json::from_value(result.clone()).map_err(|_| FrameError::Malformed)?;
    let snapshots: Vec<(String, Snapshot)> = match r.rate_limits_by_limit_id {
        Some(map) => map
            .into_iter()
            .filter_map(|(k, s)| s.map(|s| (k, s)))
            .collect(),
        None => r
            .rate_limits
            .into_iter()
            .map(|s| (s.limit_id.clone().unwrap_or_else(|| "codex".into()), s))
            .collect(),
    };
    let mut windows = Vec::new();
    let mut rejected = Vec::new();
    let mut plan = PlanEvidence::Unknown;
    for (limit_id, snap) in snapshots {
        if let Some(p) = snap
            .plan_type
            .as_deref()
            .filter(|p| *p != "unknown" && !p.is_empty())
        {
            plan = PlanEvidence::Detected(p.to_owned());
        }
        let general = limit_id == "codex";
        for (slot, raw) in [("primary", snap.primary), ("secondary", snap.secondary)] {
            let Some(raw) = raw else { continue };
            match convert(raw, general, &limit_id, snap.limit_name.as_deref()) {
                Some(w) => windows.push(w),
                None => rejected.push(format!("{limit_id}/{slot}")),
            }
        }
    }
    Ok(RateLimitsReading {
        observation: Observation {
            provider: ProviderId::Codex,
            source: SourceKind::CodexAppServer,
            observed_at: Some(received_at),
            received_at,
            account_ref: r.account_id.and_then(AccountRef::new),
            plan,
            windows,
        },
        rejected,
    })
}

fn convert(
    raw: RawWindow,
    general: bool,
    limit_id: &str,
    limit_name: Option<&str>,
) -> Option<LimitWindow> {
    let used = aum_domain::validate_used_percent(raw.used_percent).ok()?;
    let duration = match raw.window_duration_mins {
        Some(m) if m > 0 && m <= 366 * 24 * 60 => Some(Millis::from_minutes(m)),
        Some(_) => return None,
        None => None,
    };
    let resets_at = match raw.resets_at {
        Some(s) => Some(UtcMillis::from_unix_secs(s)?),
        None => None,
    };
    let kind = match (general, duration.map(|d| d.0)) {
        (true, Some(d)) if d == WindowKind::FiveHour.nominal_duration()?.0 => WindowKind::FiveHour,
        (true, Some(d)) if d == WindowKind::Weekly.nominal_duration()?.0 => WindowKind::Weekly,
        _ => {
            let name = limit_name.unwrap_or(limit_id);
            WindowKind::Other(match duration {
                Some(d) => format!("{name} · {}", d),
                None => name.to_owned(),
            })
        }
    };
    // Codex windows start with first use after a reset; the start is derived from the
    // reported duration and re-validated by observing a stable resetsAt (I-002).
    let semantics = if duration.is_some() && resets_at.is_some() {
        CycleSemantics::FixedDerived
    } else {
        CycleSemantics::Unknown
    };
    Some(LimitWindow {
        kind,
        used_percent: used,
        resets_at,
        duration,
        started_at: None,
        semantics,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECV: UtcMillis = UtcMillis(1_797_102_583_000);

    fn fixture(name: &str) -> Value {
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
    }

    #[test]
    fn client_messages_are_allowlisted_and_never_refresh() {
        for m in [
            ClientMessage::Initialize { id: 1 },
            ClientMessage::Initialized,
            ClientMessage::AccountRead { id: 2 },
            ClientMessage::RateLimitsRead { id: 3 },
        ] {
            let v: Value = serde_json::from_str(&m.to_line()).unwrap();
            assert!(is_allowed_outbound(v["method"].as_str().unwrap()));
        }
        let acc: Value =
            serde_json::from_str(&ClientMessage::AccountRead { id: 2 }.to_line()).unwrap();
        assert_eq!(acc["params"]["refreshToken"], json!(false));
        for forbidden in [
            "account/rateLimitResetCredit/consume",
            "account/logout",
            "account/login/start",
            "thread/start",
            "turn/start",
            "account/sendAddCreditsNudgeEmail",
        ] {
            assert!(!is_allowed_outbound(forbidden), "{forbidden}");
        }
    }

    #[test]
    fn parses_observed_rate_limit_shape() {
        let r = parse_rate_limits(&fixture("codex_rate_limits.json")["result"], RECV).unwrap();
        let o = &r.observation;
        assert_eq!(o.plan, PlanEvidence::Detected("plus".into()));
        assert_eq!(
            o.account_ref.as_ref().map(AccountRef::expose),
            Some("acct-synthetic-1")
        );
        assert!(!format!("{o:?}").contains("acct-synthetic"));
        let fh = o.window(&WindowKind::FiveHour).unwrap();
        assert_eq!(
            (fh.used_percent, fh.semantics),
            (22.0, CycleSemantics::FixedDerived)
        );
        assert_eq!(
            fh.resets_at.unwrap().to_utc_string(),
            "2026-12-12 23:17:47 UTC"
        );
        assert!(fh.elapsed_percent(RECV).is_some());
        assert_eq!(o.window(&WindowKind::Weekly).unwrap().used_percent, 7.0);
        // Model-specific bucket rendered as an extra row, never as a ring.
        assert!(
            o.windows
                .iter()
                .any(|w| matches!(&w.kind, WindowKind::Other(n) if n.starts_with("Spark")))
        );
        assert!(r.rejected.is_empty());
    }

    #[test]
    fn legacy_snapshot_used_only_without_map() {
        let mut v = fixture("codex_rate_limits.json")["result"].clone();
        v.as_object_mut().unwrap().remove("rateLimitsByLimitId");
        let r = parse_rate_limits(&v, RECV).unwrap();
        assert_eq!(r.observation.windows.len(), 2);
    }

    #[test]
    fn empty_map_and_malformed_windows() {
        let r = parse_rate_limits(
            &json!({"rateLimits": null, "rateLimitsByLimitId": {}}),
            RECV,
        )
        .unwrap();
        assert!(r.observation.windows.is_empty());
        let bad = json!({"rateLimitsByLimitId": {"codex": {"primary": {"usedPercent": 140, "windowDurationMins": 300, "resetsAt": 1797117467},
                                                         "secondary": {"usedPercent": 5, "windowDurationMins": -1, "resetsAt": 1797117467}}}});
        let r = parse_rate_limits(&bad, RECV).unwrap();
        assert_eq!(r.rejected, vec!["codex/primary", "codex/secondary"]);
        assert!(parse_rate_limits(&json!("nope"), RECV).is_err());
    }

    #[test]
    fn account_parsing_skips_email() {
        let a = parse_account(&fixture("codex_account.json")["result"]).unwrap();
        assert!(a.signed_in_with_chatgpt);
        assert_eq!(a.plan, PlanEvidence::Detected("plus".into()));
        assert_eq!(
            a.user_ref.as_ref().map(AccountRef::expose),
            Some("user-synthetic-1")
        );
        assert!(!format!("{a:?}").contains("user-synthetic"));
        assert!(!format!("{a:?}").contains("CANARY"));
        let signed_out =
            parse_account(&json!({"account": null, "requiresOpenaiAuth": true})).unwrap();
        assert!(!signed_out.signed_in_with_chatgpt && signed_out.requires_openai_auth);
        assert_eq!(
            parse_account(&json!({"account": {"type": "apiKey"}, "requiresOpenaiAuth": false}))
                .unwrap()
                .plan,
            PlanEvidence::Unknown
        );
    }

    #[test]
    fn classifies_frames() {
        assert!(matches!(
            classify(r#"{"id":1,"result":{}}"#),
            Ok(ServerMessage::Response { id: 1, .. })
        ));
        assert!(matches!(
            classify(r#"{"method":"account/rateLimits/updated","params":{}}"#),
            Ok(ServerMessage::Notification { .. })
        ));
        assert!(matches!(
            classify(r#"{"id":9,"method":"item/commandExecution/requestApproval"}"#),
            Ok(ServerMessage::Request { .. })
        ));
        match classify(
            r#"{"id":2,"error":{"code":-32600,"message":"CANARY user@example.invalid"}}"#,
        )
        .unwrap()
        {
            ServerMessage::Error {
                id,
                code,
                message_len,
            } => assert_eq!((id, code, message_len > 0), (Some(2), -32600, true)),
            other => panic!("{other:?}"),
        }
        assert_eq!(classify("{"), Err(FrameError::Malformed));
        assert_eq!(classify("[1,2]"), Err(FrameError::Malformed));
        assert_eq!(
            classify(&"x".repeat(MAX_FRAME_BYTES + 1)),
            Err(FrameError::TooLarge)
        );
    }
}
