//! Local preview settings (I-004m): refresh intervals, edge snap, warning style,
//! motion mode and Low Resource Mode. Stored as `key=value` lines under
//! `%LOCALAPPDATA%\AI Usage Monitor\settings.txt`. Never contains credentials.

use crate::motion::MotionMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interval {
    Minutes(u32),
    Manual,
}

/// Preset buttons; "Custom" (typed minutes) and "Manual" follow them in the menu.
pub const PRESETS: [u32; 4] = [1, 5, 10, 15];
/// Typed minutes are clamped to 1 min .. 24 h.
pub const MAX_MINUTES: u32 = 1440;
/// Claude intervals below this get a red rate-limit warning.
pub const CLAUDE_WARN_BELOW: u32 = 5;

pub fn clamp_minutes(m: u32) -> u32 {
    m.clamp(1, MAX_MINUTES)
}

impl Interval {
    pub fn ms(self) -> Option<u32> {
        match self {
            Interval::Minutes(m) => Some(m * 60_000),
            Interval::Manual => None,
        }
    }
    /// A typed value that is not one of the preset buttons.
    pub fn is_custom(self) -> bool {
        matches!(self, Interval::Minutes(m) if !PRESETS.contains(&m))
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
        (1..=MAX_MINUTES)
            .contains(&m)
            .then_some(Interval::Minutes(m))
    }
}

/// Short Claude intervals run Claude Code's /usage often. It shares a rate limit
/// with the owner's own /usage, so the menu shows a red warning below 5 minutes.
pub fn claude_interval_warning(i: Interval) -> Option<[&'static str; 2]> {
    match i {
        Interval::Minutes(m) if m < CLAUDE_WARN_BELOW => Some([
            "⚠ Under 5 min runs /usage very often. It shares",
            "Claude's rate limit and checks may fail.",
        ]),
        _ => None,
    }
}

/// Each Gemini check starts the Antigravity CLI (about 190 MB for 2–3 s), so the
/// menu warns below 5 minutes. The default is 15 minutes (owner decision 2).
pub fn gemini_interval_warning(i: Interval) -> Option<[&'static str; 2]> {
    match i {
        Interval::Minutes(m) if m < CLAUDE_WARN_BELOW => Some([
            "⚠ Under 5 min starts the Antigravity CLI",
            "very often (about 190 MB for 2–3 s each).",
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

/// Elapsed-time marker drawn on each ring (owner request, I-004e).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerStyle {
    /// A thin radial line crossing the ring.
    Tick,
    /// A small dot on the ring.
    Dot,
    /// A contrasting notch in the ring with a thin centre line.
    Cutout,
}

impl MarkerStyle {
    pub const ALL: [MarkerStyle; 3] = [MarkerStyle::Tick, MarkerStyle::Dot, MarkerStyle::Cutout];
    pub fn label(self) -> &'static str {
        match self {
            MarkerStyle::Tick => "Radial tick",
            MarkerStyle::Dot => "Small dot",
            MarkerStyle::Cutout => "Cutout",
        }
    }
    fn key(self) -> &'static str {
        match self {
            MarkerStyle::Tick => "tick",
            MarkerStyle::Dot => "dot",
            MarkerStyle::Cutout => "cutout",
        }
    }
    fn parse(s: &str) -> Option<MarkerStyle> {
        MarkerStyle::ALL.into_iter().find(|m| m.key() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub claude_interval: Interval,
    pub codex_interval: Interval,
    pub gemini_interval: Interval,
    /// Last typed minutes, used when "Custom" is selected.
    pub claude_custom: u32,
    pub codex_custom: u32,
    pub gemini_custom: u32,
    pub edge_snap: bool,
    pub warn_style: WarnStyle,
    /// Consumed percentage at or above which the warning treatment shows.
    pub warn_at: f64,
    pub motion: MotionMode,
    pub low_resource: bool,
    /// Follow Windows "Animation effects". Off = this widget animates per its
    /// own Motion setting; Windows and other apps are never changed.
    pub follow_windows: bool,
    /// Elapsed-time markers on the rings.
    pub show_markers: bool,
    pub marker_style: MarkerStyle,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            claude_interval: Interval::Minutes(5),
            codex_interval: Interval::Minutes(5),
            gemini_interval: Interval::Minutes(15),
            claude_custom: 30,
            codex_custom: 30,
            gemini_custom: 30,
            edge_snap: true,
            warn_style: WarnStyle::EndCap,
            warn_at: 90.0,
            motion: MotionMode::Full,
            low_resource: false,
            follow_windows: true,
            show_markers: true,
            marker_style: MarkerStyle::Tick,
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
                "claude_custom" => {
                    if let Ok(m) = v.parse::<u32>() {
                        s.claude_custom = clamp_minutes(m);
                    }
                }
                "gemini_interval" => {
                    s.gemini_interval = Interval::parse(v).unwrap_or(s.gemini_interval)
                }
                "gemini_custom" => {
                    if let Ok(m) = v.parse::<u32>() {
                        s.gemini_custom = clamp_minutes(m);
                    }
                }
                "codex_custom" => {
                    if let Ok(m) = v.parse::<u32>() {
                        s.codex_custom = clamp_minutes(m);
                    }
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
                "elapsed_markers" => s.show_markers = v != "0",
                "marker_style" => s.marker_style = MarkerStyle::parse(v).unwrap_or(s.marker_style),
                _ => {}
            }
        }
        s
    }

    pub fn serialize(&self) -> String {
        format!(
            "claude_interval={}\ncodex_interval={}\nclaude_custom={}\ncodex_custom={}\nedge_snap={}\nwarning_style={}\nwarning_at={}\nmotion={}\nlow_resource={}\nfollow_windows={}\nelapsed_markers={}\nmarker_style={}\ngemini_interval={}\ngemini_custom={}\n",
            self.claude_interval.key(),
            self.codex_interval.key(),
            self.claude_custom,
            self.codex_custom,
            self.edge_snap as u8,
            self.warn_style.key(),
            self.warn_at,
            self.motion.key(),
            self.low_resource as u8,
            self.follow_windows as u8,
            self.show_markers as u8,
            self.marker_style.key(),
            self.gemini_interval.key(),
            self.gemini_custom,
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
        assert_eq!(s.gemini_interval, Interval::Minutes(15));
        assert!(s.edge_snap);
        assert_eq!(s.motion, MotionMode::Full);
        assert_eq!(s.warn_style, WarnStyle::EndCap);
        assert_eq!(s.warn_at, 90.0);
        assert!(!s.low_resource);
        assert!(s.follow_windows);
        assert!(s.show_markers);
        assert_eq!(s.marker_style, MarkerStyle::Tick);
    }

    #[test]
    fn round_trips_and_ignores_bad_values() {
        let s = Settings {
            claude_interval: Interval::Manual,
            codex_interval: Interval::Minutes(7),
            gemini_interval: Interval::Manual,
            claude_custom: 45,
            codex_custom: 7,
            gemini_custom: 60,
            edge_snap: false,
            warn_style: WarnStyle::FullArc,
            warn_at: 85.0,
            motion: MotionMode::Reduced,
            low_resource: true,
            follow_windows: false,
            show_markers: false,
            marker_style: MarkerStyle::Cutout,
        };
        assert_eq!(Settings::parse(&s.serialize()), s);
        let bad = Settings::parse(
            "claude_interval=0\ncodex_interval=9999\nmotion=wild\nwarning_at=5\ngarbage\n",
        );
        assert_eq!(bad, Settings::default());
        for m in MarkerStyle::ALL {
            let s = Settings {
                marker_style: m,
                ..Settings::default()
            };
            assert_eq!(Settings::parse(&s.serialize()).marker_style, m);
        }
        assert_eq!(
            Settings::parse("marker_style=spiral\n").marker_style,
            MarkerStyle::Tick
        );
    }

    #[test]
    fn short_gemini_intervals_warn() {
        assert!(gemini_interval_warning(Interval::Minutes(4)).is_some());
        assert!(gemini_interval_warning(Interval::Minutes(5)).is_none());
        assert!(gemini_interval_warning(Interval::Manual).is_none());
        // Existing settings files without Gemini keys get the 15 min default.
        assert_eq!(
            Settings::parse("claude_interval=5\n").gemini_interval,
            Interval::Minutes(15)
        );
    }

    #[test]
    fn short_claude_intervals_warn() {
        assert!(claude_interval_warning(Interval::Minutes(1)).is_some());
        assert!(claude_interval_warning(Interval::Minutes(4)).is_some());
        assert!(claude_interval_warning(Interval::Minutes(5)).is_none());
        assert!(claude_interval_warning(Interval::Minutes(10)).is_none());
        assert!(Interval::Minutes(7).is_custom());
        assert!(!Interval::Minutes(10).is_custom());
        assert!(!Interval::Manual.is_custom());
        assert_eq!(clamp_minutes(0), 1);
        assert_eq!(clamp_minutes(5000), MAX_MINUTES);
        assert!(claude_interval_warning(Interval::Manual).is_none());
        assert_eq!(Interval::Minutes(10).ms(), Some(600_000));
        assert_eq!(Interval::Manual.ms(), None);
    }
}
