//! `aum-qualify`: qualification diagnostics for I-001..I-003 and I-000b.
//!
//! Not the product. Prints sanitized readings only: no account identifiers, emails,
//! paths from provider payloads, or raw JSON. Reads `~/.claude.json` (never the
//! credential file) and performs read-only Codex app-server requests.
//!
//! Usage:
//!   aum-qualify status          one Claude cache reading and one Codex read
//!   aum-qualify claude          Claude cache only
//!   aum-qualify codex           Codex read only
//!   aum-qualify watch-claude    log every Claude cache refresh until Ctrl+C (I-000b)

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aum_domain::{
    Clock, LimitWindow, Observation, PlanEvidence, ResetState, SystemClock, WindowKind,
};
use aum_providers::codex::{client, discovery, process};
use aum_providers::{claude_cache, watch};

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "status".into());
    let clock = SystemClock::new();
    let code = match cmd.as_str() {
        "status" => {
            let a = claude(&clock);
            println!();
            let b = codex(&clock);
            a.max(b)
        }
        "claude" => claude(&clock),
        "codex" => codex(&clock),
        "watch-claude" => watch_claude(&clock),
        _ => {
            println!("usage: aum-qualify [status|claude|codex|watch-claude]");
            2
        }
    };
    std::process::exit(code);
}

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

// ---------------- Claude ----------------

fn claude(clock: &SystemClock) -> i32 {
    println!("== Claude · source: Claude app cache (unofficial, read-only)");
    let Some(path) = home().map(|h| h.join(".claude.json")) else {
        println!("   USERPROFILE not set");
        return 1;
    };
    match read_cache(&path, clock) {
        Ok(r) => {
            print_observation(&r.observation, clock.now_utc());
            if !r.rejected_windows.is_empty() {
                println!("   rejected windows (malformed): {:?}", r.rejected_windows);
            }
            0
        }
        Err(e) => {
            println!("   unavailable: {e}");
            1
        }
    }
}

fn read_cache(
    path: &std::path::Path,
    clock: &SystemClock,
) -> Result<claude_cache::CacheReading, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("cannot read cache file ({})", e.kind()))?;
    claude_cache::parse(&bytes, clock.now_utc()).map_err(|e| format!("{e:?}"))
}

fn watch_claude(clock: &SystemClock) -> i32 {
    let Some(dir) = home() else { return 1 };
    let file = dir.join(".claude.json");
    let mut w = match watch::DirWatcher::open(&dir) {
        Ok(w) => w,
        Err(e) => {
            println!("cannot watch {}: {e}", dir.display());
            return 1;
        }
    };
    println!("I-000b watcher · event-driven, no polling · Ctrl+C to stop");
    println!(
        "columns: local-received(UTC) | fetchedAt(UTC) | age-at-receipt | 5h used / resets | 7d used / resets | account"
    );
    let mut last_fetch = None;
    let mut last_account: Option<aum_domain::AccountRef> = None;
    let mut file_events = 0u64;
    let report = |clock: &SystemClock,
                  reason: &str,
                  last_fetch: &mut Option<aum_domain::UtcMillis>,
                  last_account: &mut Option<aum_domain::AccountRef>| {
        match read_cache(&file, clock) {
            Ok(r) => {
                let acct = match (&*last_account, &r.observation.account_ref) {
                    (None, _) => "initial",
                    (Some(a), Some(b)) if a == b => "same",
                    _ => "CHANGED",
                };
                if *last_fetch != Some(r.fetched_at) || acct == "CHANGED" || reason != "change" {
                    let now = clock.now_utc();
                    println!(
                        "{} | {} | {} | {} | {} | {} ({reason})",
                        hhmmss(now),
                        hhmmss(r.fetched_at),
                        now.since(r.fetched_at),
                        brief(r.observation.window(&WindowKind::FiveHour), now),
                        brief(r.observation.window(&WindowKind::Weekly), now),
                        acct
                    );
                    *last_fetch = Some(r.fetched_at);
                    *last_account = r.observation.account_ref.clone();
                }
            }
            Err(e) => println!("{} | read skipped: {e} ({reason})", hhmmss(clock.now_utc())),
        }
    };
    report(clock, "start", &mut last_fetch, &mut last_account);
    loop {
        match w.wait() {
            Ok(watch::DirEvent::Changed(names)) => {
                if watch::touches(&names, ".claude.json") {
                    file_events += 1;
                    // Coalesce bursts of writes (debounce).
                    std::thread::sleep(Duration::from_secs(2));
                    report(clock, "change", &mut last_fetch, &mut last_account);
                }
            }
            Ok(watch::DirEvent::Overflow) => {
                report(clock, "overflow-reread", &mut last_fetch, &mut last_account)
            }
            Err(e) => {
                println!("watch ended: {e} after {file_events} file events");
                return 1;
            }
        }
    }
}

// ---------------- Codex ----------------

fn codex(clock: &SystemClock) -> i32 {
    println!("== Codex · source: Codex app server (documented, read-only)");
    let installs = discovery::find_installs(&discovery::default_roots());
    let Some(inst) = installs.first() else {
        println!("   no Codex installation found in VS Code extensions");
        return 1;
    };
    let ver = inst
        .version
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(".");
    println!(
        "   client: VS Code extension {ver} ({} install(s) found)",
        installs.len()
    );
    let t0 = Instant::now();
    let mut t = match process::ProcessTransport::spawn(&inst.exe, &process::default_workdir()) {
        Ok(t) => t,
        Err(e) => {
            println!("   launch failed: {}", e.kind());
            return 1;
        }
    };
    let result = client::read_once(&mut t, Duration::from_secs(10), || clock.now_utc());
    let data_ms = t0.elapsed().as_millis();
    let clean = t.shutdown(Duration::from_secs(3));
    println!(
        "   read {data_ms} ms · total {} ms · server exit {}",
        t0.elapsed().as_millis(),
        if clean { "clean" } else { "forced" }
    );
    match result {
        Ok(out) => {
            print_observation(&out.limits.observation, clock.now_utc());
            if !out.limits.rejected.is_empty() {
                println!("   rejected windows (malformed): {:?}", out.limits.rejected);
            }
            println!(
                "   user id present: {} · notifications: {:?} · server requests refused: {}",
                out.account.user_ref.is_some(),
                out.notifications,
                out.server_requests_refused
            );
            0
        }
        Err(e) => {
            println!("   read failed: {e:?}");
            1
        }
    }
}

// ---------------- printing (sanitized) ----------------

fn print_observation(o: &Observation, now: aum_domain::UtcMillis) {
    let plan = match &o.plan {
        PlanEvidence::Detected(p) => format!("{p} (detected)"),
        PlanEvidence::Unofficial(p) => format!("{p} (unofficial)"),
        PlanEvidence::Manual(p) => format!("{p} (manual)"),
        PlanEvidence::Unknown => "Unknown plan".into(),
    };
    let when = o.observed_at.unwrap_or(o.received_at);
    println!(
        "   plan: {plan} · account id present: {}",
        o.account_ref.is_some()
    );
    println!(
        "   data as of {} ({} ago)",
        when.to_utc_string(),
        now.since(when)
    );
    if o.windows.is_empty() {
        println!("   no limit windows reported");
    }
    for w in &o.windows {
        print_window(w, now);
    }
}

fn print_window(w: &LimitWindow, now: aum_domain::UtcMillis) {
    let bar = bar(w.used_percent, w.elapsed_percent(now));
    println!(
        "   {:<22} {bar} {:>5.1}% used · {:>5.1}% left",
        w.kind.label(),
        w.used_percent,
        100.0 - w.used_percent
    );
    let elapsed = match (w.cycle_start(), w.elapsed_percent(now)) {
        (Some(s), Some(p)) => format!(
            "{} elapsed ({p:.0}%, {:?})",
            now.since(s).min(w.duration.unwrap_or(now.since(s))),
            w.semantics
        ),
        _ => format!("no elapsed marker ({:?})", w.semantics),
    };
    let reset = match w.reset_state(now) {
        ResetState::In(d) => format!(
            "resets in {d} at {}",
            w.resets_at.map(|r| r.to_utc_string()).unwrap_or_default()
        ),
        ResetState::AwaitingConfirmation => "reset time passed · awaiting a fresh reading".into(),
        ResetState::Unknown => "reset time unknown".into(),
    };
    println!("   {:<22} {elapsed} · {reset}", "");
}

/// 30-cell text bar: `#` used, `.` remaining, `|` elapsed marker.
fn bar(used: f64, elapsed: Option<f64>) -> String {
    let cells = 30usize;
    let filled = ((used / 100.0) * cells as f64).round() as usize;
    let mut s: Vec<char> = (0..cells)
        .map(|i| if i < filled { '#' } else { '.' })
        .collect();
    if let Some(e) = elapsed {
        let at = (((e / 100.0) * cells as f64).round() as usize).min(cells - 1);
        s[at] = '|';
    }
    format!("[{}]", s.into_iter().collect::<String>())
}

fn brief(w: Option<&LimitWindow>, now: aum_domain::UtcMillis) -> String {
    match w {
        None => "—".into(),
        Some(w) => match w.reset_state(now) {
            ResetState::In(d) => format!("{:.1}% / in {d}", w.used_percent),
            ResetState::AwaitingConfirmation => format!("{:.1}% / passed", w.used_percent),
            ResetState::Unknown => format!("{:.1}% / not started", w.used_percent),
        },
    }
}

fn hhmmss(t: aum_domain::UtcMillis) -> String {
    t.to_utc_string()[11..19].to_owned()
}
