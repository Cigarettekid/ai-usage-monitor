//! Local preview settings (I-004m): refresh intervals, edge snap, warning style,
//! motion mode and Low Resource Mode. Stored as `key=value` lines under
//! `%LOCALAPPDATA%\AI Usage Monitor\settings.txt`. Never contains credentials.

use crate::motion::MotionMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interval {
    Minutes(u32),
    Manual,
}

pub const INTERVALS: [Interval; 4] = [
    Interval::Minutes(5),
    Interval::Minutes(10),
    Interval::Minutes(15),
    Interval::Manual,
];

impl Interval {
    pub fn ms(self) -> Option<u32> {
        match self {
            Interval::Minutes(m) => Some(m * 60_000),
            Interval::Manual => None,
        }
    }
    pub fn label(self) -> String {
        match self {
            Interval::Minutes(m) => format!("{m} min"),
            Interval::Manual => "Manual".into(),
        }
    }
    fn key(self) -> String {
        match self {
            Interval::Minutes(m) => m.to_string(),
            Interval::Manual => "manual".into(),
        }
    }
    fn parse(s: &str) -> Option<Interval> {
        if s == "manual" {
            return Some(Interval::Manual);
        }
        let m = s.parse::<u32>().ok()?;
        INTERVALS.into_iter().find(|i| *i == Interval::Minutes(m))
    }
}

/// Short Claude intervals run Claude Code's /usage often. It shares a rate limit
/// with the owner's own /usage, so the menu warns below 15 minutes.
pub fn claude_interval_warning(i: Interval) -> Option<[&'static str; 2]> {
    match i {
        Interval::Minutes(m) if m < 15 => Some([
            "⚠ Frequent /usage shares Claude's rate",
            "limit and can fail. 15 min is gentler.",
        ]),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarnStyle {
    EndCap,
    FullArc,
    Off,
}

impl WarnStyle {
    pub const ALL: [WarnStyle; 3] = [WarnStyle::EndCap, WarnStyle::FullArc, WarnStyle::Off];
    pub fn label(self) -> &'static str {
        match self {
            WarnStyle::EndCap => "End cap",
            WarnStyle::FullArc => "Full arc",
            WarnStyle::Off => "Off",
        }
    }
    fn key(self) -> &'static str {
        match self {
            WarnStyle::EndCap => "endcap",
            WarnStyle::FullArc => "fullarc",
            WarnStyle::Off => "off",
        }
    }
    fn parse(s: &str) -> Option<WarnStyle> {
        WarnStyle::ALL.into_iter().find(|w| w.key() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub claude_interval: Interval,
    pub codex_interval: Interval,
    pub edge_snap: bool,
    pub warn_style: WarnStyle,
    /// Consumed percentage at or above which the warning treatment shows.
    pub warn_at: f64,
    pub motion: MotionMode,
    pub low_resource: bool,
    /// Follow Windows "Animation effects". Off = this widget animates per its
    /// own Motion setting; Windows and other apps are never changed.
    pub follow_windows: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            claude_interval: Interval::Minutes(5),
            codex_interval: Interval::Minutes(5),
            edge_snap: true,
            warn_style: WarnStyle::EndCap,
            warn_at: 90.0,
            motion: MotionMode::Full,
            low_resource: false,
            follow_windows: true,
        }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "claude_interval" => {
                    s.claude_interval = Interval::parse(v).unwrap_or(s.claude_interval)
                }
                "codex_interval" => {
                    s.codex_interval = Interval::parse(v).unwrap_or(s.codex_interval)
                }
                "edge_snap" => s.edge_snap = v != "0",
                "warning_style" => s.warn_style = WarnStyle::parse(v).unwrap_or(s.warn_style),
                "warning_at" => {
                    if let Ok(p) = v.parse::<f64>()
                        && (50.0..=100.0).contains(&p)
                    {
                        s.warn_at = p;
                    }
                }
                "motion" => s.motion = MotionMode::from_key(v).unwrap_or(s.motion),
                "low_resource" => s.low_resource = v == "1",
                "follow_windows" => s.follow_windows = v != "0",
                _ => {}
            }
        }
        s
    }

    pub fn serialize(&self) -> String {
        format!(
            "claude_interval={}\ncodex_interval={}\nedge_snap={}\nwarning_style={}\nwarning_at={}\nmotion={}\nlow_resource={}\nfollow_windows={}\n",
            self.claude_interval.key(),
            self.codex_interval.key(),
            self.edge_snap as u8,
            self.warn_style.key(),
            self.warn_at,
            self.motion.key(),
            self.low_resource as u8,
            self.follow_windows as u8,
        )
    }

    fn path() -> Option<std::path::PathBuf> {
        Some(
            std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("AI Usage Monitor")
                .join("settings.txt"),
        )
    }

    pub fn load() -> Settings {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| Settings::parse(&t))
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(p) = Self::path()
            && let Some(dir) = p.parent()
            && std::fs::create_dir_all(dir).is_ok()
        {
            let _ = std::fs::write(p, self.serialize());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_owner_decisions() {
        let s = Settings::default();
        assert_eq!(s.claude_interval, Interval::Minutes(5));
        assert_eq!(s.codex_interval, Interval::Minutes(5));
        assert!(s.edge_snap);
        assert_eq!(s.motion, MotionMode::Full);
        assert_eq!(s.warn_style, WarnStyle::EndCap);
        assert_eq!(s.warn_at, 90.0);
        assert!(!s.low_resource);
        assert!(s.follow_windows);
    }

    #[test]
    fn round_trips_and_ignores_bad_values() {
        let s = Settings {
            claude_interval: Interval::Manual,
            codex_interval: Interval::Minutes(15),
            edge_snap: false,
            warn_style: WarnStyle::FullArc,
            warn_at: 85.0,
            motion: MotionMode::Reduced,
            low_resource: true,
            follow_windows: false,
        };
        assert_eq!(Settings::parse(&s.serialize()), s);
        let bad = Settings::parse("claude_interval=7\nmotion=wild\nwarning_at=5\ngarbage\n");
        assert_eq!(bad, Settings::default());
    }

    #[test]
    fn short_claude_intervals_warn() {
        assert!(claude_interval_warning(Interval::Minutes(5)).is_some());
        assert!(claude_interval_warning(Interval::Minutes(10)).is_some());
        assert!(claude_interval_warning(Interval::Minutes(15)).is_none());
        assert!(claude_interval_warning(Interval::Manual).is_none());
        assert_eq!(Interval::Minutes(10).ms(), Some(600_000));
        assert_eq!(Interval::Manual.ms(), None);
    }
}
