//! Read-only provider sources for AI Usage Monitor.
//!
//! - [`claude_cache`]: official Claude client usage cache (primary Claude source, Q7).
//! - [`statusline`]: Claude Code status-line payload (additional source).
//! - [`codex`]: Codex app-server reads.
//! - [`watch`]: event-driven directory monitoring.
//!
//! Nothing here reads credentials, sends model requests or writes provider files.

pub mod claude_cache;
pub mod codex;
pub mod statusline;
pub mod watch;
