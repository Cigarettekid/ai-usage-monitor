AI Usage Monitor 0.4.0 (Windows x64)
====================================

A small always-on-top widget that shows how much of your Claude Code, Codex
and Gemini (Antigravity) subscription limits you have used. It uses the
tools already installed on this PC. It never reads your sign-in credentials
and makes no paid AI requests.

This is a pre-1.0 release (0.x), not V1.0. It is unsigned, so Windows SmartScreen
may warn the first time: choose "More info" -> "Run anyway".

Requirements
------------
- Windows 10 or 11, 64-bit. Nothing else to install: the exe is
  self-contained (no Visual C++ Redistributable needed).
- Claude: the signed-in Claude Code extension for VS Code (Windows x64).
- Codex: the signed-in OpenAI Codex extension for VS Code (Windows x64).
- Gemini (optional): the signed-in Antigravity extension for VS Code. Its
  ring appears only if Antigravity is installed when the widget starts.
If Claude or Codex is not available it shows as unavailable; the others still
work.

Start
-----
1. Unzip anywhere, for example to Documents\AI Usage Monitor.
2. Double-click "AI Usage Monitor.exe".
The widget appears at the top right of the screen. Its gauge icon goes into
the notification area (under the ^ "Show hidden icons" arrow at first; you
can drag it onto the taskbar).

Use
---
- Rings show USED quota: orange = Claude, green = Codex, blue = Gemini; outer
  arc = five hours, inner arc = week. Gemini may report only a weekly limit.
- The small mark on each ring is the elapsed-time marker: how far
  the current five-hour or weekly period has gone. If the arc is past
  the mark, you are using quota faster than time is passing. It is hidden
  when the timing of the period is not known.
- Hover a ring: it grows and, after a short pause, shows details.
- Left-click a ring: pin or unpin its details. Escape closes them after
  you click inside the details.
- Right-click a ring: a small menu to refresh just that provider.
- Drag a ring: move the widget. It snaps to screen edges (can be turned off).
- Tray icon left-click: hide or show the widget.
- Tray icon right-click: Refresh, Settings and Quit.

Settings (tray icon right-click -> Settings)
--------------------------------------------
- Refresh every 1, 5, 10 or 15 minutes, a typed number of minutes, or
  Manual. Default 5 minutes. Claude under 5 minutes shows a red warning:
  its /usage check shares Claude's rate limit and may fail. Gemini has the
  same choices; its default is 15 minutes.
- Widget size, theme (Light, Dark, Glass), motion (Full, Reduced, None),
  warning style, edge snap, Low Resource Mode.
- Elapsed-time markers: on or off, and the style (Radial tick, Small dot,
  Cutout) with a preview.
- Follow Windows animations: on by default. Turn it off to animate only this
  widget when Windows animation effects are off. Other apps are unaffected.

Where it keeps data
-------------------
%LOCALAPPDATA%\AI Usage Monitor\  (settings.txt, ring-size.txt)
%LOCALAPPDATA%\AIUsageMonitor\    (an empty working folder for Codex checks)
No usage history, prompts or credentials are stored.

Uninstall
---------
Double-click "Remove AI Usage Monitor.cmd" in this folder and type Y. It
closes the widget and deletes the program, its settings and itself. Other
files you put in the folder are kept. Windows may ask you to confirm because
the file is unsigned.

By hand: quit from the tray icon, then delete the folder you unzipped and
the two folders listed above.

Known limits of this preview
----------------------------
- Claude figures come from Claude Code's own cache, refreshed by running its
  built-in /usage command in the background; it may reuse a recent reading.
- Gemini shows when the widget last checked, not when Google measured. If you
  switch Antigravity accounts, the ring changes at the next check.
- If another program closes the widget, Windows may log an application error.
  Your settings are not affected.
- No automatic start with Windows and no installer yet.
- Not yet checked on 60 Hz monitors or at 150% / 200% display scaling.
