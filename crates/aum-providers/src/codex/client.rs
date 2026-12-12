//! One bounded, read-only Codex app-server exchange over an abstract transport.
//!
//! Sequence: initialize → initialized → account/read(refreshToken=false) →
//! account/rateLimits/read, then the caller closes the transport. Server requests
//! (approvals and the like) are never answered positively. Notifications seen during
//! the exchange are counted by method name only.

use std::time::Duration;

use aum_domain::UtcMillis;

use super::protocol::{
    self, AccountInfo, ClientMessage, FrameError, RateLimitsReading, ServerMessage,
};

/// Line-oriented duplex channel to an app-server.
pub trait Transport {
    /// Sends one line. Implementations must refuse non-allowlisted methods.
    fn send_line(&mut self, line: &str) -> std::io::Result<()>;
    /// Receives one line, or `Ok(None)` on timeout. `Err` on EOF or I/O failure.
    fn recv_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>>;
}

#[derive(Debug)]
pub enum ReadError {
    /// The overall deadline passed.
    Timeout { stage: &'static str },
    /// The server closed the stream or the transport failed.
    Io {
        stage: &'static str,
        kind: std::io::ErrorKind,
    },
    /// JSON-RPC error response (message withheld; it may contain account details).
    Rpc { stage: &'static str, code: i64 },
    Frame {
        stage: &'static str,
        error: FrameError,
    },
    /// Signed out, or not a ChatGPT sign-in (API key, Bedrock, ...): unsupported.
    NotChatGpt { account_type: Option<String> },
}

#[derive(Debug)]
pub struct ReadOutcome {
    pub account: AccountInfo,
    pub limits: RateLimitsReading,
    pub notifications: Vec<String>,
    pub server_requests_refused: usize,
    pub frames_discarded: usize,
}

/// Performs the exchange within `deadline`, using `now` to stamp the observation.
pub fn read_once<T: Transport>(
    t: &mut T,
    deadline: Duration,
    now: impl Fn() -> UtcMillis,
) -> Result<ReadOutcome, ReadError> {
    let started = std::time::Instant::now();
    let mut ctx = Ctx {
        notifications: Vec::new(),
        refused: 0,
        discarded: 0,
    };

    send(t, ClientMessage::Initialize { id: 1 }, "initialize")?;
    ctx.await_result(t, 1, "initialize", started, deadline)?;
    send(t, ClientMessage::Initialized, "initialized")?;

    send(t, ClientMessage::AccountRead { id: 2 }, "account/read")?;
    let acc = ctx.await_result(t, 2, "account/read", started, deadline)?;
    let account = protocol::parse_account(&acc).map_err(|error| ReadError::Frame {
        stage: "account/read",
        error,
    })?;
    if !account.signed_in_with_chatgpt {
        return Err(ReadError::NotChatGpt {
            account_type: account.account_type,
        });
    }

    send(
        t,
        ClientMessage::RateLimitsRead { id: 3 },
        "rateLimits/read",
    )?;
    let rl = ctx.await_result(t, 3, "rateLimits/read", started, deadline)?;
    let limits = protocol::parse_rate_limits(&rl, now()).map_err(|error| ReadError::Frame {
        stage: "rateLimits/read",
        error,
    })?;

    Ok(ReadOutcome {
        account,
        limits,
        notifications: ctx.notifications,
        server_requests_refused: ctx.refused,
        frames_discarded: ctx.discarded,
    })
}

fn send<T: Transport>(t: &mut T, m: ClientMessage, stage: &'static str) -> Result<(), ReadError> {
    t.send_line(&m.to_line()).map_err(|e| ReadError::Io {
        stage,
        kind: e.kind(),
    })
}

struct Ctx {
    notifications: Vec<String>,
    refused: usize,
    discarded: usize,
}

impl Ctx {
    fn await_result<T: Transport>(
        &mut self,
        t: &mut T,
        id: u64,
        stage: &'static str,
        started: std::time::Instant,
        deadline: Duration,
    ) -> Result<serde_json::Value, ReadError> {
        loop {
            let left = deadline
                .checked_sub(started.elapsed())
                .ok_or(ReadError::Timeout { stage })?;
            let line = match t.recv_line(left) {
                Ok(Some(l)) => l,
                Ok(None) => return Err(ReadError::Timeout { stage }),
                Err(e) => {
                    return Err(ReadError::Io {
                        stage,
                        kind: e.kind(),
                    });
                }
            };
            match protocol::classify(&line) {
                Ok(ServerMessage::Response { id: rid, result }) if rid == id => return Ok(result),
                Ok(ServerMessage::Error {
                    id: Some(rid),
                    code,
                    ..
                }) if rid == id => return Err(ReadError::Rpc { stage, code }),
                Ok(ServerMessage::Notification { method, .. }) => {
                    if self.notifications.len() < 64 {
                        self.notifications.push(method);
                    }
                }
                Ok(ServerMessage::Request { .. }) => self.refused += 1,
                Ok(_) | Err(FrameError::Malformed) => self.discarded += 1,
                Err(error @ FrameError::TooLarge) => return Err(ReadError::Frame { stage, error }),
            }
        }
    }
}

/// Scripted in-memory transport for tests (no process, no network).
#[derive(Debug, Default)]
pub struct FakeTransport {
    pub sent: Vec<String>,
    /// Replies queued per request: lines released after the matching send.
    script: Vec<(String, Vec<String>)>,
    pending: std::collections::VecDeque<String>,
    pub fail_on_send: Option<String>,
}

impl FakeTransport {
    /// After a request whose method is `method`, deliver `lines`.
    pub fn on(mut self, method: &str, lines: &[&str]) -> Self {
        self.script.push((
            method.to_owned(),
            lines.iter().map(|s| (*s).to_owned()).collect(),
        ));
        self
    }
}

impl Transport for FakeTransport {
    fn send_line(&mut self, line: &str) -> std::io::Result<()> {
        let v: serde_json::Value =
            serde_json::from_str(line).map_err(|_| std::io::ErrorKind::InvalidData)?;
        let method = v["method"].as_str().unwrap_or_default().to_owned();
        if !protocol::is_allowed_outbound(&method) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "method not allowlisted",
            ));
        }
        if self.fail_on_send.as_deref() == Some(method.as_str()) {
            return Err(std::io::ErrorKind::BrokenPipe.into());
        }
        self.sent.push(method.clone());
        if let Some(pos) = self.script.iter().position(|(m, _)| *m == method) {
            let (_, lines) = self.script.remove(pos);
            self.pending.extend(lines);
        }
        Ok(())
    }

    fn recv_line(&mut self, _timeout: Duration) -> std::io::Result<Option<String>> {
        Ok(self.pending.pop_front())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: UtcMillis = UtcMillis(1_797_102_583_000);

    fn fixture(name: &str) -> String {
        let v: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(format!(
                "{}/tests/fixtures/{name}",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap(),
        )
        .unwrap();
        v.to_string()
    }

    fn happy() -> FakeTransport {
        FakeTransport::default()
            .on(
                "initialize",
                &[r#"{"id":1,"result":{"userAgent":"x","platformOs":"windows"}}"#],
            )
            .on(
                "account/read",
                &[
                    r#"{"method":"account/updated","params":{}}"#,
                    &fixture("codex_account.json"),
                ],
            )
            .on(
                "account/rateLimits/read",
                &[
                    r#"{"id":77,"method":"item/commandExecution/requestApproval","params":{}}"#,
                    "garbage",
                    &fixture("codex_rate_limits.json"),
                ],
            )
    }

    #[test]
    fn a02_happy_path_sends_only_allowlisted_methods_in_order() {
        let mut t = happy();
        let out = read_once(&mut t, Duration::from_secs(10), || NOW).unwrap();
        assert_eq!(
            t.sent,
            [
                "initialize",
                "initialized",
                "account/read",
                "account/rateLimits/read"
            ]
        );
        assert_eq!(out.limits.observation.windows.len(), 3);
        assert_eq!(out.notifications, ["account/updated"]);
        assert_eq!((out.server_requests_refused, out.frames_discarded), (1, 1));
    }

    #[test]
    fn signed_out_or_api_key_is_unsupported_and_stops_before_limits() {
        let mut t = FakeTransport::default()
            .on("initialize", &[r#"{"id":1,"result":{}}"#])
            .on(
                "account/read",
                &[r#"{"id":2,"result":{"account":{"type":"apiKey"},"requiresOpenaiAuth":false}}"#],
            );
        assert!(matches!(
            read_once(&mut t, Duration::from_secs(5), || NOW),
            Err(ReadError::NotChatGpt { .. })
        ));
        assert!(!t.sent.iter().any(|m| m == "account/rateLimits/read"));
    }

    #[test]
    fn rpc_error_and_timeout_and_broken_pipe() {
        let mut t = FakeTransport::default()
            .on("initialize", &[r#"{"id":1,"result":{}}"#])
            .on(
                "account/read",
                &[r#"{"id":2,"error":{"code":-32600,"message":"CANARY"}}"#],
            );
        match read_once(&mut t, Duration::from_secs(5), || NOW) {
            Err(e @ ReadError::Rpc { code: -32600, .. }) => {
                assert!(!format!("{e:?}").contains("CANARY"))
            }
            other => panic!("{other:?}"),
        }
        let mut silent = FakeTransport::default();
        assert!(matches!(
            read_once(&mut silent, Duration::from_secs(5), || NOW),
            Err(ReadError::Timeout {
                stage: "initialize"
            })
        ));
        let mut broken = FakeTransport {
            fail_on_send: Some("initialize".into()),
            ..FakeTransport::default()
        };
        assert!(matches!(
            read_once(&mut broken, Duration::from_secs(5), || NOW),
            Err(ReadError::Io { .. })
        ));
    }

    #[test]
    fn transport_refuses_forbidden_methods() {
        let mut t = FakeTransport::default();
        let err = t
            .send_line(r#"{"id":9,"method":"account/rateLimitResetCredit/consume"}"#)
            .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(t.sent.is_empty());
    }
}
