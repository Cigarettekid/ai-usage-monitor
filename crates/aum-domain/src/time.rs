//! UTC instants with millisecond precision, plus a dependency-free RFC 3339 parser.
//!
//! Instants are stored as milliseconds since the Unix epoch. Localization happens
//! only at display time (see ARCHITECTURE.md "Reconciliation and time").

use std::fmt;

/// A UTC instant in milliseconds since the Unix epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcMillis(pub i64);

/// A span of time in milliseconds. Negative spans are representable so that
/// callers can detect "in the past" without underflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Millis(pub i64);

pub const SECOND: Millis = Millis(1_000);
pub const MINUTE: Millis = Millis(60_000);
pub const HOUR: Millis = Millis(3_600_000);
pub const DAY: Millis = Millis(86_400_000);

impl Millis {
    pub const fn from_minutes(m: i64) -> Self {
        Millis(m * 60_000)
    }
    pub const fn from_secs(s: i64) -> Self {
        Millis(s * 1_000)
    }
}

impl UtcMillis {
    /// Converts Unix seconds, rejecting values outside a sane range
    /// (years 2000..=2200) so that unit mistakes are caught.
    pub fn from_unix_secs(secs: i64) -> Option<Self> {
        let ms = secs.checked_mul(1_000)?;
        Self::checked(ms)
    }

    /// Converts Unix milliseconds with the same range check.
    pub fn from_unix_millis(ms: i64) -> Option<Self> {
        Self::checked(ms)
    }

    fn checked(ms: i64) -> Option<Self> {
        const MIN: i64 = 946_684_800_000; // 2000-01-01T00:00:00Z
        const MAX: i64 = 7_258_118_400_000; // 2200-01-01T00:00:00Z
        (MIN..MAX).contains(&ms).then_some(UtcMillis(ms))
    }

    pub fn plus(self, d: Millis) -> Self {
        UtcMillis(self.0.saturating_add(d.0))
    }

    pub fn minus(self, d: Millis) -> Self {
        UtcMillis(self.0.saturating_sub(d.0))
    }

    /// `self - earlier` as a span (negative if `earlier` is later).
    pub fn since(self, earlier: UtcMillis) -> Millis {
        Millis(self.0.saturating_sub(earlier.0))
    }

    /// Parses RFC 3339 / ISO 8601 timestamps such as
    /// `2026-12-12T22:20:00.168197+00:00` or `2026-12-15T05:00:00Z`.
    /// Fractions beyond milliseconds are truncated.
    pub fn parse_rfc3339(s: &str) -> Option<Self> {
        let b = s.as_bytes();
        if b.len() < 20 {
            return None;
        }
        let num = |range: std::ops::Range<usize>| -> Option<i64> {
            let part = s.get(range)?;
            if !part.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            part.parse().ok()
        };
        let year = num(0..4)?;
        let month = num(5..7)?;
        let day = num(8..10)?;
        let hour = num(11..13)?;
        let min = num(14..16)?;
        let sec = num(17..19)?;
        if b[4] != b'-'
            || b[7] != b'-'
            || !matches!(b[10], b'T' | b't' | b' ')
            || b[13] != b':'
            || b[16] != b':'
        {
            return None;
        }
        if !(1..=12).contains(&month)
            || day < 1
            || day > days_in_month(year, month)
            || hour > 23
            || min > 59
            || sec > 60
        {
            return None;
        }
        let mut i = 19;
        let mut frac_ms = 0i64;
        if b.get(i) == Some(&b'.') {
            i += 1;
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let digits = &s[start..i];
            if digits.is_empty() {
                return None;
            }
            let mut ms_digits: String = digits.chars().take(3).collect();
            while ms_digits.len() < 3 {
                ms_digits.push('0');
            }
            frac_ms = ms_digits.parse().ok()?;
        }
        let offset_ms = match b.get(i)? {
            b'Z' | b'z' if i + 1 == b.len() => 0,
            sign @ (b'+' | b'-') if i + 6 == b.len() && b[i + 3] == b':' => {
                let oh = num(i + 1..i + 3)?;
                let om = num(i + 4..i + 6)?;
                if oh > 23 || om > 59 {
                    return None;
                }
                let v = (oh * 60 + om) * 60_000;
                if *sign == b'+' { v } else { -v }
            }
            _ => return None,
        };
        let days = days_from_civil(year, month, day);
        let ms =
            ((days * 24 + hour) * 60 + min) * 60_000 + sec.min(59) * 1_000 + frac_ms - offset_ms;
        Self::checked(ms)
    }

    /// Formats as `YYYY-MM-DD HH:MM:SS UTC` (display/diagnostics only).
    pub fn to_utc_string(self) -> String {
        let secs = self.0.div_euclid(1_000);
        let days = secs.div_euclid(86_400);
        let rem = secs.rem_euclid(86_400);
        let (y, m, d) = civil_from_days(days);
        format!(
            "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC",
            rem / 3_600,
            (rem / 60) % 60,
            rem % 60
        )
    }
}

impl fmt::Display for Millis {
    /// Compact human span: `2 d 3 h`, `1 h 26 min`, `45 s`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let neg = self.0 < 0;
        let total_s = self.0.unsigned_abs() / 1_000;
        let (d, h, m, s) = (
            total_s / 86_400,
            (total_s / 3_600) % 24,
            (total_s / 60) % 60,
            total_s % 60,
        );
        let sign = if neg { "-" } else { "" };
        if d > 0 {
            write!(f, "{sign}{d} d {h} h")
        } else if h > 0 {
            write!(f, "{sign}{h} h {m} min")
        } else if m > 0 {
            write!(f, "{sign}{m} min")
        } else {
            write!(f, "{sign}{s} s")
        }
    }
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_observed_claude_cache_format() {
        let t = UtcMillis::parse_rfc3339("2026-12-12T22:20:00.168197+00:00").unwrap();
        assert_eq!(t.to_utc_string(), "2026-12-12 22:20:00 UTC");
        assert_eq!(t.0 % 1_000, 168);
    }

    #[test]
    fn parses_zulu_and_offsets_consistently() {
        let z = UtcMillis::parse_rfc3339("2026-12-15T05:00:00Z").unwrap();
        let plus = UtcMillis::parse_rfc3339("2026-12-15T13:00:00+08:00").unwrap();
        let minus = UtcMillis::parse_rfc3339("2026-12-14T21:00:00-08:00").unwrap();
        assert_eq!(z, plus);
        assert_eq!(z, minus);
    }

    #[test]
    fn matches_unix_seconds_seen_in_codex_reads() {
        // 1797117467 was an observed Codex resetsAt (I-000).
        let t = UtcMillis::from_unix_secs(1_797_117_467).unwrap();
        assert_eq!(t.to_utc_string(), "2026-12-12 23:17:47 UTC");
    }

    #[test]
    fn rejects_malformed_and_out_of_range() {
        for bad in [
            "",
            "2026-13-01T00:00:00Z",
            "2026-02-30T00:00:00Z",
            "2026-12-12 22:20",
            "2026-12-12T22:20:00",
            "2026-12-12T22:20:00+0000",
            "2026-12-12T22:20:00.Z",
            "2026-12-12T25:00:00Z",
            "１９９９-01-01T00:00:00Z",
            "1999-01-01T00:00:00Z",
        ] {
            assert!(UtcMillis::parse_rfc3339(bad).is_none(), "accepted {bad:?}");
        }
        assert!(
            UtcMillis::from_unix_secs(1_797_117_467_000).is_none(),
            "ms passed as secs must be rejected"
        );
        assert!(UtcMillis::from_unix_secs(i64::MAX).is_none());
    }

    #[test]
    fn leap_day_round_trip() {
        let t = UtcMillis::parse_rfc3339("2028-02-29T12:00:00Z").unwrap();
        assert_eq!(t.to_utc_string(), "2028-02-29 12:00:00 UTC");
    }

    #[test]
    fn span_display() {
        assert_eq!(Millis(0).to_string(), "0 s");
        assert_eq!(Millis(45_000).to_string(), "45 s");
        assert_eq!((Millis(86 * 60_000)).to_string(), "1 h 26 min");
        assert_eq!(
            Millis(2 * 86_400_000 + 3 * 3_600_000).to_string(),
            "2 d 3 h"
        );
        assert_eq!(Millis(-90_000).to_string(), "-1 min");
    }
}
