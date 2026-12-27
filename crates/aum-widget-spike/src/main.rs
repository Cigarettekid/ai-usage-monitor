//! I-004 disposable native widget spike (not production code), with the I-004m
//! motion system (docs/MOTION_DESIGN.md).
//!
//! Win32 + DirectComposition + Direct2D/DirectWrite. Three top-level windows: the
//! ring stack and the detail popup never activate on hover; the context menu
//! activates only while open (so an outside click or Escape closes it).
//! Event-driven: the message loop blocks in `GetMessageW`; a display-paced frame
//! pump runs only while an app-drawn animation is in flight.
//!
//! Usage: aum-widget-spike [--demo | --motion-demo] [--theme light|dark|glass]
//!                         [--open N [--pin]] [--menu] [--gpu] [--bench FILE]
//!   default: live data via the read-only I-001 readers, WARP (software) renderer
//!   --motion-demo: simulated data with owner review scenarios (right-click menu);
//!                  no provider reads, no network, no Claude or Codex processes.
//!   --scenario N:  with --motion-demo, run demo scenario N (0-9) at startup.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod claude_refresh;
mod gemini_refresh;
mod gfx;
mod localtime;
mod logo;
mod menu;
mod model;
mod motion;
mod paint;
mod settings;
mod tray;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aum_domain::{Clock, Millis, ProviderId, SystemClock, UtcMillis, WindowKind};
use aum_providers::watch;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::DirectComposition::{
    DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR, IDCompositionDevice, IDCompositionEffectGroup,
    IDCompositionScaleTransform, IDCompositionSurface, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dwm::{
    DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DwmExtendFrameIntoClientArea,
    DwmFlush, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, GetDpiForWindow,
    MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_BACK, VK_DOWN,
    VK_ESCAPE, VK_RETURN, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

use crate::gfx::Gfx;
use crate::logo::Logos;
use crate::menu::{Action, Page, Row, Scenario, Target};
use crate::model::{Feed, ProviderView};
use crate::motion::{
    DRAG_LIFT_SCALE, EASE_IN, EASE_IN_OUT, EASE_OUT, LAUNCH_RISE_DIP, MotionMode, POPUP_SCALE_FROM,
    POPUP_SHIFT_DIP, RING_HOVER_SCALE, Tween, progress_duration, t,
};
use crate::paint::{
    ArcSpec, MarkLook, Painter, PopupSpec, RING_BLEED, RING_GAP, RING_LAYER, RING_SIZE, StaticSpec,
    Theme, ThemeKind, Track,
};
use crate::settings::{Interval, MarkerStyle, PRESETS, Settings, WarnStyle, clamp_minutes};

const WM_APP_DATA: u32 = WM_APP + 1;
const WM_APP_FRAME: u32 = WM_APP + 2;
const WM_CLAUDE_OK: u32 = WM_APP + 3;
const WM_CLAUDE_FAILED: u32 = WM_APP + 4;
const WM_CLAUDE_UNCHANGED: u32 = WM_APP + 5;
const WM_APP_TRAY: u32 = WM_APP + 6;

/// Explorer's broadcast after a restart: tray icons must be added again.
static TASKBAR_CREATED: std::sync::OnceLock<u32> = std::sync::OnceLock::new();

const T_DISMISS: usize = 2;
const T_HIDE_DONE: usize = 3;
const T_INTENT: usize = 4;
const T_MINUTE: usize = 5;
const T_EXPIRY: usize = 6;
const T_CLAUDE: usize = 7;
const T_CODEX: usize = 8;
const T_LAYOUT_DONE: usize = 9;
const T_GHOSTS: usize = 10;
const T_DEMO: usize = 11;
const T_GEMINI: usize = 12;

const GRACE_MS: u32 = 300;
const INSET: f32 = 16.0;
/// Transparent room around the stack so a hovered ring and its halo can grow
/// without reaching the window edge (window bounds clip everything).
const STACK_PAD: f32 = 6.0;
/// A released stack closer than this to a work-area edge snaps to the inset.
const SNAP_DIP: f32 = 32.0;

type Mailbox = Arc<Mutex<Vec<(ProviderId, Feed)>>>;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum PopState {
    Hidden,
    Shown,
    Hiding,
}

struct Comp {
    _target: IDCompositionTarget,
    root: IDCompositionVisual,
}

#[derive(Clone, Copy, PartialEq)]
struct StatKey {
    spec: StaticSpec,
    kind: ThemeKind,
    dark: bool,
    px: u32,
}

#[derive(Clone, Copy, PartialEq)]
struct ArcKey {
    spec: ArcSpec,
    kind: ThemeKind,
    dark: bool,
    px: u32,
}

/// One provider's ring: a holder (layout offset, hover scale, opacity) with a
/// cached static layer and an arc layer that alone is redrawn while arcs move.
struct RingVis {
    holder: IDCompositionVisual,
    scale: IDCompositionScaleTransform,
    effect: IDCompositionEffectGroup,
    stat: IDCompositionVisual,
    arc: IDCompositionVisual,
    /// Soft selection halo below the disc, faded by the compositor.
    halo: IDCompositionVisual,
    halo_effect: IDCompositionEffectGroup,
    halo_surface: Option<IDCompositionSurface>,
    halo_key: Option<(ProviderId, ThemeKind, bool, u32)>,
    /// Halo opacity, retargeted from its current value (rapid re-hover safe).
    halo_fade: Tween,
    stat_surface: Option<IDCompositionSurface>,
    arc_surface: Option<IDCompositionSurface>,
    stat_key: Option<StatKey>,
    arc_key: Option<ArcKey>,
    /// Displayed consumed fractions (outer = five hours, inner = weekly).
    arcs: [Tween; 2],
    /// Displayed elapsed-cycle fractions of the markers, in step with `arcs`.
    marks: [Tween; 2],
    /// End of the current zero-to-target sweep; a repeated manual refresh
    /// before then lets the running sweep continue instead of restarting it.
    sweep_end: Instant,
    hover: Tween,
    /// The launch sweep ran for this provider (once per process or addition).
    revealed: bool,
    y_px: f32,
}

struct Popup {
    hwnd: HWND,
    comp: Comp,
    effect: IDCompositionEffectGroup,
    scale: IDCompositionScaleTransform,
    shell: IDCompositionVisual,
    cap: IDCompositionVisual,
    content: IDCompositionVisual,
    content_effect: IDCompositionEffectGroup,
    shell_surface: Option<IDCompositionSurface>,
    shell_key: Option<(i32, i32, ThemeKind, bool)>,
    content_surface: Option<(IDCompositionSurface, i32, i32)>,
    /// Current window rectangle (moves per frame during a provider glide).
    rect: RECT,
    target: RECT,
    glide: Option<(RECT, Tween)>,
    provider: Option<usize>,
    state: PopState,
    opacity: Tween,
    zoom: Tween,
    shift: Tween,
    /// Bars are being drawn from animated ring values.
    bars_live: bool,
    glass_ok: bool,
}

struct MenuWin {
    hwnd: HWND,
    comp: Comp,
    effect: IDCompositionEffectGroup,
    scale: IDCompositionScaleTransform,
    rows: Vec<Row>,
    hover: Option<Target>,
    visible: bool,
    page: Page,
    anchor: POINT,
    size_px: (i32, i32),
}

struct Drag {
    index: Option<usize>,
    start: POINT,
    origin: POINT,
    active: bool,
    /// The press closed an open menu: a click then only dismisses (no pin),
    /// while a drag still moves the stack.
    dismissed: bool,
}

struct Snap {
    from: POINT,
    to: POINT,
    t: Tween,
}

#[derive(Clone, Copy, Debug)]
enum DemoStep {
    Bump(ProviderId, f64),
    Restore,
    Refresh(ProviderId),
}

#[derive(Default)]
struct Demo {
    /// Review only: show motion even when Windows animation effects are off, so
    /// the owner can judge the feel. The live widget always follows Windows.
    override_system: bool,
    last: Option<Scenario>,
    queue: VecDeque<(Instant, DemoStep)>,
    removed: Option<ProviderView>,
}

struct App {
    gfx: Gfx,
    logos: Logos,
    clock: SystemClock,
    theme: Theme,
    settings: Settings,
    persist: bool,
    providers: Vec<ProviderView>,
    rings: Vec<RingVis>,
    /// Visuals fading out after a provider removal, dropped at T_LAYOUT_DONE.
    dying: Vec<IDCompositionVisual>,
    /// Theme crossfade copies: (parent, ghost), dropped at T_GHOSTS.
    ghosts: Vec<(IDCompositionVisual, IDCompositionVisual)>,
    ring_hwnd: HWND,
    stack: Comp,
    stack_scale: IDCompositionScaleTransform,
    stack_effect: IDCompositionEffectGroup,
    popup: Popup,
    menu: MenuWin,
    hover: Option<usize>,
    over_popup: bool,
    ring_size: f32,
    pin_pressed: Option<usize>,
    /// A right press closed the menu; its release must not reopen one.
    r_dismissed: bool,
    pinned: Option<usize>,
    drag: Option<Drag>,
    snap: Option<Snap>,
    hidden_fullscreen: bool,
    /// Hidden from the tray icon or menu; monitoring continues.
    manual_hidden: bool,
    tray: tray::Tray,
    /// Minutes being typed into a menu field: (provider, digits).
    menu_edit: Option<(ProviderId, String)>,
    live: bool,
    demo: Option<Demo>,
    mailbox: Mailbox,
    codex_busy: Arc<AtomicBool>,
    gemini_busy: Arc<AtomicBool>,
    /// Antigravity CLI checks and verdicts, shared with the worker thread.
    gemini: Arc<Mutex<gemini_refresh::Launcher>>,
    claude_busy: bool,
    claude_note: String,
    pump_running: Arc<AtomicBool>,
    frame_pending: Arc<AtomicBool>,
    started: Instant,
    /// Marker style crossfade: the outgoing look (`None` = markers off) fades
    /// out while the current one fades in as `marker_mix` runs 0 → 1.
    marker_prev: Option<MarkerStyle>,
    marker_mix: Tween,
    /// Measurement aid (`--log-frames FILE`): frames and duration per pump run.
    frame_log: Option<(std::path::PathBuf, Instant, u32)>,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let motion_demo = args.iter().any(|a| a == "--motion-demo");
    let demo = motion_demo || args.iter().any(|a| a == "--demo");
    let arg = |name: &str| args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone());
    // SAFETY: process-wide setting before any window exists.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let gfx = match Gfx::new(!args.iter().any(|a| a == "--gpu")) {
        Ok(g) => g,
        Err(e) => {
            fatal(&format!("Graphics initialization failed: {e}"));
            return;
        }
    };
    let system_dark = system_dark();
    let kind = match arg("--theme").as_deref() {
        Some("light") => ThemeKind::Light,
        Some("dark") => ThemeKind::Dark,
        Some("glass") => ThemeKind::Glass,
        _ if system_dark => ThemeKind::Dark,
        _ => ThemeKind::Light,
    };
    let now = SystemClock::new().now_utc();
    let providers = if demo {
        model::demo(now)
    } else {
        let mut v = vec![
            ProviderView::new(ProviderId::Claude, Feed::Loading),
            ProviderView::new(ProviderId::Codex, Feed::Loading),
        ];
        // Gemini is hidden when Antigravity is not installed (owner decision 4).
        if gemini_refresh::installed() {
            v.push(ProviderView::new(ProviderId::Gemini, Feed::Loading));
        }
        v
    };
    let mode = Mode {
        live: !demo,
        motion_demo,
    };
    if let Err(e) = create_app(gfx, Theme::new(kind, system_dark), providers, mode) {
        fatal(&format!("Window creation failed: {e}"));
        return;
    }
    if !demo {
        start_live_feeds();
        with_app(|a| {
            if a.settings.claude_interval != Interval::Manual && !a.refresh_paused() {
                a.refresh_claude();
            }
            // Manual means no Gemini reads until the owner asks for one.
            if a.settings.gemini_interval != Interval::Manual && !a.refresh_paused() {
                a.refresh_gemini_now();
            }
            a.schedule_refresh();
        });
    }
    if let Some(path) = arg("--bench") {
        let report = with_app(bench).unwrap_or_default();
        let _ = std::fs::write(path, report);
        return;
    }
    // Review aid: show the context menu at the cursor without pointer input
    // (`--menu-page settings|demo` opens that page).
    if args.iter().any(|a| a == "--menu") {
        let page = match arg("--menu-page").as_deref() {
            Some("settings") => Page::Settings,
            Some("demo") => Page::Demo,
            Some("claude") => Page::Ring(ProviderId::Claude),
            Some("codex") => Page::Ring(ProviderId::Codex),
            Some("gemini") => Page::Ring(ProviderId::Gemini),
            _ => Page::Main,
        };
        with_app(|a| a.open_menu(page));
    }
    // Review aid: open (and optionally pin) details at startup without pointer input.
    if let Some(i) = arg("--open").and_then(|v| v.parse::<usize>().ok()) {
        let pin = args.iter().any(|a| a == "--pin");
        with_app(|a| {
            if i < a.providers.len() {
                if pin {
                    a.pinned = Some(i);
                }
                a.show_popup(i);
            }
        });
    }
    // Review aid: marker style for this run only (`--marker tick|dot|cutout|off`),
    // never saved.
    if let Some(m) = arg("--marker") {
        with_app(|a| {
            a.settings.show_markers = m != "off";
            if let Some(st) = MarkerStyle::ALL
                .into_iter()
                .find(|s| s.label().to_lowercase().contains(m.as_str()))
            {
                a.settings.marker_style = st;
            }
            a.render_rings();
        });
    }
    if let Some(path) = arg("--log-frames") {
        with_app(|a| a.frame_log = Some((path.into(), Instant::now(), 0)));
    }
    // Review aid (motion demo only): run scenario N of the demo menu at startup.
    if let Some(n) = arg("--scenario").and_then(|v| v.parse::<usize>().ok())
        && let Some(sc) = Scenario::ALL.get(n).copied()
    {
        with_app(|a| a.run_scenario(sc));
    }
    // SAFETY: standard message loop on the UI thread.
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[derive(Clone, Copy)]
struct Mode {
    live: bool,
    motion_demo: bool,
}

/// Measurement aid: time popup layout + draw + commit (40 runs per provider).
fn bench(a: &mut App) -> String {
    let mut out = String::new();
    for i in 0..a.providers.len() {
        let mut samples = Vec::new();
        for _ in 0..40 {
            a.finish_hide();
            let t0 = Instant::now();
            a.show_popup(i);
            // SAFETY: include compositor acceptance in the measurement.
            unsafe {
                let _ = a.gfx.dcomp.WaitForCommitCompletion();
            }
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(|x, y| x.partial_cmp(y).unwrap());
        out += &format!(
            "provider {i}: popup show median {:.2} ms, p95 {:.2} ms, max {:.2} ms (40 runs)\n",
            samples[20], samples[37], samples[39]
        );
    }
    let mut arcs = Vec::new();
    let mut statics = Vec::new();
    for _ in 0..40 {
        for r in a.rings.iter_mut() {
            r.arc_key = None;
        }
        let t0 = Instant::now();
        for i in 0..a.rings.len() {
            a.render_ring(i);
        }
        arcs.push(t0.elapsed().as_secs_f64() * 1000.0);
        for r in a.rings.iter_mut() {
            r.stat_key = None;
        }
        let t1 = Instant::now();
        for i in 0..a.rings.len() {
            a.render_ring(i);
        }
        statics.push(t1.elapsed().as_secs_f64() * 1000.0);
    }
    arcs.sort_by(|x, y| x.partial_cmp(y).unwrap());
    statics.sort_by(|x, y| x.partial_cmp(y).unwrap());
    out += &format!(
        "arc-layer frame (all rings) median {:.2} ms, p95 {:.2} ms\n",
        arcs[20], arcs[37]
    );
    out += &format!(
        "static-layer redraw (all rings) median {:.2} ms, p95 {:.2} ms\n",
        statics[20], statics[37]
    );
    out += &a.memory_line();
    out
}

fn fatal(msg: &str) {
    let wide: Vec<u16> = msg.encode_utf16().chain(Some(0)).collect();
    // SAFETY: null-terminated buffer.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(wide.as_ptr()),
            w!("AI Usage Monitor spike"),
            MB_ICONERROR,
        );
    }
}

fn system_dark() -> bool {
    let mut v: u32 = 1;
    let mut size = 4u32;
    // SAFETY: reads one DWORD into a local.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    r.is_ok() && v == 0
}

fn system_animations_enabled() -> bool {
    let mut on = BOOL(1);
    // SAFETY: SPI query into a local BOOL.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut on as *mut BOOL as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    on.as_bool()
}

fn every_label(i: Interval) -> String {
    match i {
        Interval::Minutes(m) => format!("every {m} min"),
        Interval::Manual => "manual only".into(),
    }
}

// ---------------- window creation ----------------

fn register(class: PCWSTR, proc_: WNDPROC) -> windows::core::Result<()> {
    // SAFETY: class registration with static strings.
    unsafe {
        let hinst = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: proc_,
            hInstance: hinst.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        Ok(())
    }
}

fn create_window(
    class: PCWSTR,
    title: PCWSTR,
    activates: bool,
    r: RECT,
) -> windows::core::Result<HWND> {
    let mut ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
    if !activates {
        ex |= WS_EX_NOACTIVATE;
    }
    // SAFETY: window creation with a registered class.
    unsafe {
        CreateWindowExW(
            ex,
            class,
            title,
            WS_POPUP,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )
    }
}

fn comp_for(gfx: &Gfx, hwnd: HWND) -> windows::core::Result<Comp> {
    // SAFETY: DComp objects bound to a window we own.
    unsafe {
        let target = gfx.dcomp.CreateTargetForHwnd(hwnd, true)?;
        let root = gfx.dcomp.CreateVisual()?;
        // Smooth (not nearest-neighbor) sampling when cached bitmaps are scaled.
        root.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
        target.SetRoot(&root)?;
        Ok(Comp {
            _target: target,
            root,
        })
    }
}

fn new_ring_vis(dev: &IDCompositionDevice, parent: &IDCompositionVisual) -> Option<RingVis> {
    // SAFETY: visual tree construction.
    unsafe {
        let holder = dev.CreateVisual().ok()?;
        let scale = dev.CreateScaleTransform().ok()?;
        holder.SetTransform(&scale).ok()?;
        let effect = dev.CreateEffectGroup().ok()?;
        holder.SetEffect(&effect).ok()?;
        let stat = dev.CreateVisual().ok()?;
        let arc = dev.CreateVisual().ok()?;
        let halo = dev.CreateVisual().ok()?;
        let halo_effect = dev.CreateEffectGroup().ok()?;
        halo.SetEffect(&halo_effect).ok()?;
        halo_effect.SetOpacity2(0.0).ok()?;
        holder.AddVisual(&stat, false, None).ok()?;
        holder.AddVisual(&arc, true, &stat).ok()?;
        holder.AddVisual(&halo, false, &stat).ok()?;
        parent.AddVisual(&holder, true, None).ok()?;
        Some(RingVis {
            holder,
            scale,
            effect,
            stat,
            arc,
            halo,
            halo_effect,
            halo_surface: None,
            halo_key: None,
            halo_fade: Tween::settled(0.0),
            stat_surface: None,
            arc_surface: None,
            stat_key: None,
            arc_key: None,
            arcs: [Tween::settled(0.0), Tween::settled(0.0)],
            marks: [Tween::settled(0.0), Tween::settled(0.0)],
            sweep_end: Instant::now(),
            hover: Tween::settled(1.0),
            revealed: false,
            y_px: 0.0,
        })
    }
}

const SIZES: [u32; 5] = [36, 44, 52, 60, 72];

fn size_path() -> Option<std::path::PathBuf> {
    Some(
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("AI Usage Monitor")
            .join("ring-size.txt"),
    )
}

fn saved_size() -> f32 {
    size_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|n| SIZES.contains(n))
        .map_or(RING_SIZE, |n| n as f32)
}

fn stack_height(n: usize, size: f32) -> f32 {
    n as f32 * size + (n.saturating_sub(1)) as f32 * RING_GAP
}

/// Ring origin inside the stack window, in DIPs.
fn ring_origin(i: usize, size: f32) -> (f32, f32) {
    (STACK_PAD, STACK_PAD + i as f32 * (size + RING_GAP))
}

fn create_app(
    gfx: Gfx,
    theme: Theme,
    providers: Vec<ProviderView>,
    mode: Mode,
) -> windows::core::Result<()> {
    register(w!("AumSpikeRings"), Some(ring_proc))?;
    // SAFETY: registers (or looks up) a system-wide message name.
    TASKBAR_CREATED.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    register(w!("AumSpikePopup"), Some(popup_proc))?;
    register(w!("AumSpikeMenu"), Some(menu_proc))?;
    let persist = mode.live || mode.motion_demo;
    let ring_size = if mode.live { saved_size() } else { RING_SIZE };
    let settings = if persist {
        Settings::load()
    } else {
        Settings::default()
    };
    // Top right of the primary work area with a 16 DIP inset.
    // SAFETY: monitor queries.
    let stack = unsafe {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let s = dx as f32 / 96.0;
        let w = ((ring_size + 2.0 * STACK_PAD) * s).round() as i32;
        let h = ((stack_height(providers.len(), ring_size) + 2.0 * STACK_PAD) * s).round() as i32;
        let x = mi.rcWork.right - ((INSET - STACK_PAD) * s).round() as i32 - w;
        let y = mi.rcWork.top + ((INSET - STACK_PAD) * s).round() as i32;
        RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    };
    let tiny = RECT {
        left: stack.left,
        top: stack.top,
        right: stack.left + 10,
        bottom: stack.top + 10,
    };
    let ring_hwnd = create_window(w!("AumSpikeRings"), w!("AI Usage Monitor"), false, stack)?;
    let popup_hwnd = create_window(w!("AumSpikePopup"), w!("AI Usage details"), false, tiny)?;
    let menu_hwnd = create_window(w!("AumSpikeMenu"), w!("AI Usage options"), true, tiny)?;
    let stack_comp = comp_for(&gfx, ring_hwnd)?;
    let dev = gfx.dcomp.clone();
    // SAFETY: visual tree construction.
    let (rings, popup, menu, stack_scale, stack_effect) = unsafe {
        let stack_scale = dev.CreateScaleTransform()?;
        stack_comp.root.SetTransform(&stack_scale)?;
        let stack_effect = dev.CreateEffectGroup()?;
        stack_comp.root.SetEffect(&stack_effect)?;
        let mut rings = Vec::new();
        for _ in 0..providers.len() {
            rings.push(
                new_ring_vis(&dev, &stack_comp.root)
                    .ok_or_else(windows::core::Error::from_thread)?,
            );
        }
        let pc = comp_for(&gfx, popup_hwnd)?;
        let effect = dev.CreateEffectGroup()?;
        pc.root.SetEffect(&effect)?;
        let scale = dev.CreateScaleTransform()?;
        pc.root.SetTransform(&scale)?;
        let shell = dev.CreateVisual()?;
        let cap = dev.CreateVisual()?;
        let content = dev.CreateVisual()?;
        let content_effect = dev.CreateEffectGroup()?;
        content.SetEffect(&content_effect)?;
        pc.root.AddVisual(&shell, false, None)?;
        pc.root.AddVisual(&cap, true, &shell)?;
        pc.root.AddVisual(&content, true, &cap)?;
        let popup = Popup {
            hwnd: popup_hwnd,
            comp: pc,
            effect,
            scale,
            shell,
            cap,
            content,
            content_effect,
            shell_surface: None,
            shell_key: None,
            content_surface: None,
            rect: RECT::default(),
            target: RECT::default(),
            glide: None,
            provider: None,
            state: PopState::Hidden,
            opacity: Tween::settled(0.0),
            zoom: Tween::settled(1.0),
            shift: Tween::settled(0.0),
            bars_live: false,
            glass_ok: false,
        };
        let mc = comp_for(&gfx, menu_hwnd)?;
        let meffect = dev.CreateEffectGroup()?;
        mc.root.SetEffect(&meffect)?;
        let mscale = dev.CreateScaleTransform()?;
        mc.root.SetTransform(&mscale)?;
        let menu = MenuWin {
            hwnd: menu_hwnd,
            comp: mc,
            effect: meffect,
            scale: mscale,
            rows: Vec::new(),
            hover: None,
            visible: false,
            page: Page::Main,
            anchor: POINT::default(),
            size_px: (0, 0),
        };
        (rings, popup, menu, stack_scale, stack_effect)
    };
    let logos = logo::load(&gfx.dc);
    let claude_note = format!("Claude · /usage {}", every_label(settings.claude_interval));
    let app = App {
        gfx,
        logos,
        clock: SystemClock::new(),
        theme,
        settings,
        persist,
        providers,
        rings,
        dying: Vec::new(),
        ghosts: Vec::new(),
        ring_hwnd,
        stack: stack_comp,
        stack_scale,
        stack_effect,
        popup,
        menu,
        hover: None,
        over_popup: false,
        ring_size,
        pin_pressed: None,
        r_dismissed: false,
        pinned: None,
        drag: None,
        snap: None,
        hidden_fullscreen: false,
        manual_hidden: false,
        tray: tray::Tray::new(ring_hwnd, WM_APP_TRAY),
        menu_edit: None,
        live: mode.live,
        demo: mode.motion_demo.then(|| Demo {
            override_system: !system_animations_enabled(),
            ..Demo::default()
        }),
        mailbox: Arc::new(Mutex::new(Vec::new())),
        codex_busy: Arc::new(AtomicBool::new(false)),
        gemini_busy: Arc::new(AtomicBool::new(false)),
        gemini: Arc::new(Mutex::new(gemini_refresh::Launcher::default())),
        claude_busy: false,
        claude_note,
        pump_running: Arc::new(AtomicBool::new(false)),
        frame_pending: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
        marker_prev: None,
        marker_mix: Tween::settled(1.0),
        frame_log: None,
    };
    APP.with(|a| *a.borrow_mut() = Some(app));
    with_app(|app| {
        app.layout_rings();
        app.apply_glass();
        app.launch_all();
        app.render_rings();
        app.schedule_expiry();
        app.schedule_minute();
        app.update_tray();
    });
    // SAFETY: show without activation.
    unsafe {
        let _ = ShowWindow(ring_hwnd, SW_SHOWNOACTIVATE);
    }
    Ok(())
}

/// Runs `f` with the app if it is not already borrowed (reentrant messages fall
/// through to default handling instead of panicking).
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| match a.try_borrow_mut() {
        Ok(mut g) => g.as_mut().map(f),
        Err(_) => None,
    })
}

// ---------------- live feeds ----------------

fn post(hwnd: isize, msg: u32) {
    // SAFETY: posting to our own window; the handle is only used as a message target.
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
    }
}

fn start_live_feeds() {
    let Some((hwnd, mailbox, busy)) = with_app(|a| {
        (
            a.ring_hwnd.0 as isize,
            a.mailbox.clone(),
            a.codex_busy.clone(),
        )
    }) else {
        return;
    };
    // Claude: initial read, then event-driven rereads of the official client cache.
    let mb = mailbox.clone();
    std::thread::spawn(move || {
        let clock = SystemClock::new();
        mb.lock()
            .unwrap()
            .push((ProviderId::Claude, model::read_claude(clock.now_utc())));
        post(hwnd, WM_APP_DATA);
        let Some(dir) = model::claude_cache_dir() else {
            return;
        };
        let Ok(mut w) = watch::DirWatcher::open(&dir) else {
            return;
        };
        loop {
            match w.wait() {
                Ok(watch::DirEvent::Changed(names)) if !watch::touches(&names, ".claude.json") => {
                    continue;
                }
                Ok(_) => {
                    std::thread::sleep(Duration::from_secs(2)); // coalesce write bursts
                    mb.lock()
                        .unwrap()
                        .push((ProviderId::Claude, model::read_claude(clock.now_utc())));
                    post(hwnd, WM_APP_DATA);
                }
                Err(_) => return,
            }
        }
    });
    refresh_codex(hwnd, mailbox, busy);
}

/// Tray tooltip text within the 127 UTF-16 units Windows keeps: provider lines
/// that do not fit whole are dropped rather than cut mid-number.
fn tray_tip(live: bool, lines: &[String]) -> String {
    const MAX: usize = 127;
    let mut tip = format!("AI Usage Monitor{}", if live { "" } else { " (demo)" });
    for l in lines {
        if tip.encode_utf16().count() + 1 + l.encode_utf16().count() > MAX {
            break;
        }
        tip.push('\n');
        tip.push_str(l);
    }
    tip
}

fn refresh_codex(hwnd: isize, mailbox: Mailbox, busy: Arc<AtomicBool>) {
    if busy.swap(true, Ordering::SeqCst) {
        return; // single flight
    }
    std::thread::spawn(move || {
        let clock = SystemClock::new();
        let feed = model::read_codex(|| clock.now_utc());
        mailbox.lock().unwrap().push((ProviderId::Codex, feed));
        busy.store(false, Ordering::SeqCst);
        post(hwnd, WM_APP_DATA);
    });
}

fn refresh_gemini(
    hwnd: isize,
    mailbox: Mailbox,
    busy: Arc<AtomicBool>,
    launcher: Arc<Mutex<gemini_refresh::Launcher>>,
) {
    if busy.swap(true, Ordering::SeqCst) {
        return; // single flight
    }
    std::thread::spawn(move || {
        let clock = SystemClock::new();
        let feed = launcher.lock().unwrap().read(|| clock.now_utc());
        mailbox.lock().unwrap().push((ProviderId::Gemini, feed));
        busy.store(false, Ordering::SeqCst);
        post(hwnd, WM_APP_DATA);
    });
}

/// Keeps only the last feed per provider from one batch (bursts coalesce).
fn coalesce(items: Vec<(ProviderId, Feed)>) -> Vec<(ProviderId, Feed)> {
    let mut out: Vec<(ProviderId, Feed)> = Vec::new();
    for (p, f) in items {
        if let Some(slot) = out.iter_mut().find(|(q, _)| *q == p) {
            slot.1 = f;
        } else {
            out.push((p, f));
        }
    }
    out
}

/// A fresh reading in a new cycle with lower usage: the reset is confirmed.
fn confirmed_reset(
    old: Option<&aum_domain::Observation>,
    new: Option<&aum_domain::Observation>,
    kind: &WindowKind,
) -> bool {
    let (Some(o), Some(n)) = (
        old.and_then(|o| o.window(kind)),
        new.and_then(|n| n.window(kind)),
    ) else {
        return false;
    };
    match (o.resets_at, n.resets_at) {
        (Some(a), Some(b)) => b.0 > a.0 + 60_000 && n.used_percent < o.used_percent,
        _ => false,
    }
}

/// Trusted elapsed-cycle fraction for one window at `now`, or `None` when the
/// marker must be hidden: no such window, no fixed cycle (rolling or unknown),
/// or the expected reset has passed without a fresh reading.
fn mark_target(
    o: Option<&aum_domain::Observation>,
    kind: &WindowKind,
    now: UtcMillis,
) -> Option<f32> {
    let w = o?.window(kind)?;
    if matches!(
        w.reset_state(now),
        aum_domain::ResetState::AwaitingConfirmation
    ) {
        return None;
    }
    w.elapsed_percent(now)
        .map(|e| (e / 100.0).clamp(0.0, 1.0) as f32)
}

/// A zero-to-`to` sweep on `base`'s clock (start, delay, duration, curve), or
/// the end state at once when motion is off.
fn swept(base: Tween, to: f32, animate: bool) -> Tween {
    if animate {
        Tween {
            from: 0.0,
            to,
            ..base
        }
    } else {
        Tween::settled(to)
    }
}

/// Marker moves smaller than this (fraction of a turn, about 0.7°) are not
/// redrawn on the minute tick: below a pixel at every supported size.
const MARK_STEP: f32 = 0.002;
/// Minute-tick moves smaller than this (about 1.8°, roughly half a DIP on the
/// outer ring) are applied in one redraw; larger ones, such as after sleep or
/// a hidden period, glide from where the marker is.
const MARK_GLIDE: f32 = 0.005;

// ---------------- app behavior ----------------

impl App {
    fn refresh_paused(&self) -> bool {
        self.settings.low_resource || self.hidden_fullscreen
    }

    /// Scheduled refreshes per the owner's interval settings. Paused while hidden
    /// for fullscreen or in Low Resource Mode; Manual means no timer at all.
    fn schedule_refresh(&self) {
        if !self.live {
            return;
        }
        for (id, every) in [
            (T_CLAUDE, self.settings.claude_interval),
            (T_CODEX, self.settings.codex_interval),
            (T_GEMINI, self.gemini_every()),
        ] {
            // SAFETY: timers on our stack window.
            unsafe {
                match every.ms() {
                    Some(ms) if !self.refresh_paused() => {
                        SetTimer(Some(self.ring_hwnd), id, ms, None);
                    }
                    _ => {
                        let _ = KillTimer(Some(self.ring_hwnd), id);
                    }
                }
            }
        }
    }

    fn refresh_claude(&mut self) {
        if !self.live || self.claude_busy {
            return;
        }
        self.claude_busy = true;
        self.claude_note = "Checking Claude Code /usage…".into();
        self.refresh_menu();
        // A run restarts the countdown to the next scheduled check.
        if let Some(ms) = self.settings.claude_interval.ms()
            && !self.refresh_paused()
        {
            // SAFETY: timer on our stack window.
            unsafe {
                SetTimer(Some(self.ring_hwnd), T_CLAUDE, ms, None);
            }
        }
        let hwnd = self.ring_hwnd.0 as isize;
        let mailbox = self.mailbox.clone();
        let previous = self
            .index(ProviderId::Claude)
            .and_then(|i| self.providers[i].observation())
            .and_then(|o| o.observed_at);
        std::thread::spawn(move || {
            let success = claude_refresh::run().unwrap_or(false);
            let feed = model::read_claude(SystemClock::new().now_utc());
            let mut result = WM_CLAUDE_FAILED;
            if let Feed::Ready(ref observation) = feed {
                if success {
                    result = if observation.observed_at > previous {
                        WM_CLAUDE_OK
                    } else {
                        WM_CLAUDE_UNCHANGED
                    };
                }
                mailbox.lock().unwrap().push((ProviderId::Claude, feed));
                post(hwnd, WM_APP_DATA);
            }
            post(hwnd, result);
        });
    }

    fn refresh_codex_now(&self) {
        if self.live {
            refresh_codex(
                self.ring_hwnd.0 as isize,
                self.mailbox.clone(),
                self.codex_busy.clone(),
            );
        }
    }

    /// Gemini's schedule; Manual (no timer) when its ring is hidden.
    fn gemini_every(&self) -> Interval {
        if self.index(ProviderId::Gemini).is_some() {
            self.settings.gemini_interval
        } else {
            Interval::Manual
        }
    }

    fn refresh_gemini_now(&mut self) {
        if !self.live || self.index(ProviderId::Gemini).is_none() {
            return;
        }
        // A run restarts the countdown to the next scheduled check.
        if let Some(ms) = self.settings.gemini_interval.ms()
            && !self.refresh_paused()
            && !self.gemini_busy.load(Ordering::SeqCst)
        {
            // SAFETY: timer on our stack window.
            unsafe {
                SetTimer(Some(self.ring_hwnd), T_GEMINI, ms, None);
            }
        }
        refresh_gemini(
            self.ring_hwnd.0 as isize,
            self.mailbox.clone(),
            self.gemini_busy.clone(),
            self.gemini.clone(),
        );
        self.refresh_menu();
    }

    fn now(&self) -> UtcMillis {
        self.clock.now_utc()
    }

    fn dpi(&self) -> f32 {
        // SAFETY: our window.
        (unsafe { GetDpiForWindow(self.ring_hwnd) }.max(96)) as f32
    }

    fn mode(&self) -> MotionMode {
        let review = self.demo.as_ref().is_some_and(|d| d.override_system);
        MotionMode::effective(
            self.settings.motion,
            review || !self.settings.follow_windows || system_animations_enabled(),
            self.settings.low_resource,
        )
    }

    fn index(&self, p: ProviderId) -> Option<usize> {
        self.providers.iter().position(|v| v.provider == p)
    }

    /// Consumed fractions (outer = five hours, inner = weekly).
    fn targets(&self, i: usize) -> [Option<f32>; 2] {
        let Some(o) = self.providers[i].observation() else {
            return [None, None];
        };
        let f = |k: &WindowKind| o.window(k).map(|w| (w.used_percent / 100.0) as f32);
        [f(&WindowKind::FiveHour), f(&WindowKind::Weekly)]
    }

    /// Elapsed-cycle fractions (outer = five hours, inner = weekly).
    fn mark_targets(&self, i: usize) -> [Option<f32>; 2] {
        let o = self.providers[i].observation();
        let now = self.now();
        [WindowKind::FiveHour, WindowKind::Weekly].map(|k| mark_target(o, &k, now))
    }

    fn save_settings(&self) {
        if self.persist {
            self.settings.save();
        }
    }

    // ---------- rings ----------

    fn resize_stack(&mut self, size: u32) {
        let s = self.dpi() / 96.0;
        let work = self.work_area();
        let old = self.ring_rect();
        self.ring_size = size as f32;
        let w = ((self.ring_size + 2.0 * STACK_PAD) * s).round() as i32;
        let h =
            ((stack_height(self.rings.len(), self.ring_size) + 2.0 * STACK_PAD) * s).round() as i32;
        let x = (old.right - w).clamp(work.left, (work.right - w).max(work.left));
        let y = old.top.clamp(work.top, (work.bottom - h).max(work.top));
        // SAFETY: resize the stack on its owning UI thread.
        unsafe {
            let _ = SetWindowPos(
                self.ring_hwnd,
                None,
                x,
                y,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        self.set_hover(None);
        self.layout_rings();
        self.render_rings();
        if let (PopState::Shown, Some(i)) = (self.popup.state, self.popup.provider) {
            self.show_popup(i);
        }
        if self.live
            && let Some(path) = size_path()
            && let Some(dir) = path.parent()
            && std::fs::create_dir_all(dir).is_ok()
        {
            let _ = std::fs::write(path, size.to_string());
        }
    }

    /// Final positions, immediately (also re-centers the hover scale).
    fn layout_rings(&mut self) {
        let s = self.dpi() / 96.0;
        let size = self.ring_size;
        for (i, r) in self.rings.iter_mut().enumerate() {
            let (x, y) = ring_origin(i, size);
            r.y_px = (y * s).round();
            // SAFETY: visual properties.
            unsafe {
                let _ = r.holder.SetOffsetX2((x * s).round());
                let _ = r.holder.SetOffsetY2(r.y_px);
                let _ = r.scale.SetCenterX2(size * s / 2.0);
                let _ = r.scale.SetCenterY2(size * s / 2.0);
            }
        }
        for r in &self.rings {
            self.place_layers(r);
        }
    }

    /// Launch reveal for every ring: fade and rise with an 80 ms stagger.
    fn launch_all(&mut self) {
        let mode = self.mode();
        for i in 0..self.rings.len() {
            let delay = if mode.spatial() {
                t::STAGGER * i as u32
            } else {
                Duration::ZERO
            };
            self.launch(i, delay);
        }
    }

    /// Fade and rise one ring, then sweep its arcs 0→consumed once a valid reading
    /// exists. Runs at launch and when a provider is added, never on hover.
    fn launch(&mut self, i: usize, delay: Duration) {
        let mode = self.mode();
        let s = self.dpi() / 96.0;
        let dev = self.gfx.dcomp.clone();
        let r = &mut self.rings[i];
        r.revealed = false;
        r.arcs = [Tween::settled(0.0), Tween::settled(0.0)];
        r.marks = [Tween::settled(0.0), Tween::settled(0.0)];
        // SAFETY: compositor animations on our visuals.
        unsafe {
            if mode.any() {
                let fade = Tween::with(0.0, 1.0, mode.dur(t::NORMAL), EASE_OUT).delayed(delay);
                if let Ok(a) = fade.to_dcomp(&dev) {
                    let _ = r.effect.SetOpacity(&a);
                }
            } else {
                let _ = r.effect.SetOpacity2(1.0);
            }
            if mode.spatial() {
                let rise = Tween::with(r.y_px + LAUNCH_RISE_DIP * s, r.y_px, t::NORMAL, EASE_OUT)
                    .delayed(delay);
                if let Ok(a) = rise.to_dcomp(&dev) {
                    let _ = r.holder.SetOffsetY(&a);
                }
            } else {
                let _ = r.holder.SetOffsetY2(r.y_px);
            }
            let _ = dev.Commit();
        }
        self.sweep_launch(i, delay + t::INSTANT);
    }

    fn sweep_launch(&mut self, i: usize, delay: Duration) {
        let target = self.targets(i);
        if target.iter().all(Option::is_none) {
            return; // no reading yet: tracks only, never a fake 0%
        }
        let marks = self.mark_targets(i);
        let mode = self.mode();
        let r = &mut self.rings[i];
        r.revealed = true;
        // One clock for all four elements: both arcs sweep from zero and both
        // markers from 12 o'clock with the same start, delay, duration and curve,
        // so they arrive together however different their targets are.
        let base = Tween::with(0.0, 0.0, mode.dur(t::LAUNCH), EASE_OUT).delayed(delay);
        for k in 0..2 {
            r.arcs[k] = swept(base, target[k].unwrap_or(0.0), mode.any());
            r.marks[k] = swept(base, marks[k].unwrap_or(0.0), mode.any());
        }
        r.sweep_end = if mode.any() {
            base.start + base.delay + base.dur
        } else {
            base.start // settled at once: nothing to wait for
        };
        if mode.any() {
            self.ensure_pump();
        }
    }

    fn set_grow(&mut self, i: usize, to: f32) {
        let mode = self.mode();
        let dev = self.gfx.dcomp.clone();
        let r = &mut self.rings[i];
        let to = if mode.spatial() { to } else { 1.0 };
        r.hover.retarget(to, t::FAST, EASE_OUT);
        // SAFETY: compositor animations on our visuals.
        unsafe {
            if mode.spatial() {
                if let (Ok(ax), Ok(ay)) = (r.hover.to_dcomp(&dev), r.hover.to_dcomp(&dev)) {
                    let _ = r.scale.SetScaleX(&ax);
                    let _ = r.scale.SetScaleY(&ay);
                }
            } else {
                r.hover = Tween::settled(1.0);
                let _ = r.scale.SetScaleX2(1.0);
                let _ = r.scale.SetScaleY2(1.0);
            }
            let _ = dev.Commit();
        }
    }

    /// Hover grows the ring (compositor only) and arms the reveal intent. Hover
    /// never restarts the arcs and never triggers a provider refresh.
    fn set_hover(&mut self, idx: Option<usize>) {
        if idx == self.hover {
            return;
        }
        if let Some(old) = self.hover
            && old < self.rings.len()
        {
            self.set_grow(old, 1.0);
        }
        self.hover = idx;
        kill(self.ring_hwnd, T_INTENT);
        if let Some(new) = idx {
            self.set_grow(new, RING_HOVER_SCALE);
            let already = self.popup.state == PopState::Shown && self.popup.provider == Some(new);
            if !already {
                // SAFETY: timer on our window.
                unsafe {
                    SetTimer(
                        Some(self.ring_hwnd),
                        T_INTENT,
                        t::HOVER_INTENT.as_millis() as u32,
                        None,
                    );
                }
            }
        }
    }

    /// The pointer dwelt on a ring for the hover intent: reveal its details.
    fn on_intent(&mut self) {
        kill(self.ring_hwnd, T_INTENT);
        if let Some(i) = self.hover
            && self.drag.is_none()
            && !self.menu.visible
            && !self.hidden_fullscreen
        {
            self.cancel_grace();
            self.show_popup(i);
        }
    }

    /// Left-click on a ring pins or unpins its details (C3).
    fn toggle_pin(&mut self, i: usize) {
        kill(self.ring_hwnd, T_INTENT);
        self.cancel_grace();
        if self.pinned == Some(i) {
            self.pinned = None;
            if self.popup.state == PopState::Shown && self.popup.provider == Some(i) {
                self.show_popup(i); // redraw the pin state in place
            }
        } else {
            self.pinned = Some(i);
            self.show_popup(i);
        }
    }

    /// Right-click on a ring: close any open or pinned details, then show that
    /// ring's quick menu at the pointer.
    fn ring_menu(&mut self, i: usize) {
        let Some(p) = self.providers.get(i).map(|v| v.provider) else {
            return;
        };
        self.pinned = None;
        if self.popup.state != PopState::Hidden {
            self.hide_popup(true);
        }
        self.open_menu(Page::Ring(p));
    }

    /// Refresh one provider and replay its launch reveal; other rings stay still.
    /// New data then retargets the arcs from wherever the sweep is.
    fn refresh_ring(&mut self, p: ProviderId) {
        match p {
            ProviderId::Claude => self.refresh_claude(),
            ProviderId::Codex => self.refresh_codex_now(),
            ProviderId::Gemini => self.refresh_gemini_now(),
        }
        // A repeated refresh while this ring is still sweeping lets that sweep
        // finish (new data retargets it); nothing restarts or queues.
        if let Some(i) = self.index(p)
            && !self.hidden_fullscreen
            && Instant::now() >= self.rings[i].sweep_end
        {
            self.launch(i, Duration::ZERO);
        }
    }

    /// Escape: unpin and dismiss immediately, bypassing the grace period.
    fn escape(&mut self) {
        self.pinned = None;
        self.hide_popup(true);
    }

    /// New data: only changed arcs animate, from their current value.
    fn accept(&mut self, p: ProviderId, feed: Feed) {
        let Some(i) = self.index(p) else { return };
        let view = &mut self.providers[i];
        let feed = match feed {
            Feed::Checked {
                observation: mut o,
                unavailable,
                untested,
            } => {
                // Elapsed markers only once two checks agree on the reset time.
                aum_providers::antigravity::qualify_cycles(view.observation(), &mut o);
                view.unavailable = unavailable;
                view.untested = untested;
                view.note = None;
                Feed::Ready(o)
            }
            // A failed check keeps the last good reading, labeled, and its age.
            Feed::Failed(why) if view.observation().is_some() => {
                view.note = Some(why);
                self.after_feed_change(i);
                return;
            }
            Feed::Failed(why) => Feed::Unavailable(why),
            f => f,
        };
        if matches!(feed, Feed::Unavailable(_)) {
            // Signed out, not installed or paused: nothing of the old reading stays.
            let view = &mut self.providers[i];
            view.unavailable.clear();
            view.note = None;
        }
        if let (Feed::Ready(old), Feed::Ready(new)) = (&self.providers[i].feed, &feed)
            && p == ProviderId::Claude
            && old.account_ref == new.account_ref
            && old.observed_at >= new.observed_at
        {
            return;
        }
        let old = self.providers[i].observation().cloned();
        self.providers[i].feed = feed;
        self.animate_to_targets(i, old.as_ref());
        self.after_feed_change(i);
    }

    fn after_feed_change(&mut self, i: usize) {
        self.render_rings();
        if self.popup.state == PopState::Shown && self.popup.provider == Some(i) {
            self.show_popup(i);
        }
        self.schedule_expiry();
        self.schedule_minute();
        self.update_tray();
        if self.providers[i].provider == ProviderId::Gemini {
            self.refresh_menu(); // "Refreshing Gemini…" ends
        }
    }

    fn animate_to_targets(&mut self, i: usize, old: Option<&aum_domain::Observation>) {
        let mode = self.mode();
        if !self.rings[i].revealed {
            let delay = if self.started.elapsed() < Duration::from_millis(1500) && mode.spatial() {
                t::STAGGER * i as u32
            } else {
                Duration::ZERO
            };
            self.sweep_launch(i, delay);
            return;
        }
        let target = self.targets(i);
        let marks = self.mark_targets(i);
        let new = self.providers[i].observation().cloned();
        let kinds = [WindowKind::FiveHour, WindowKind::Weekly];
        let now = self.now();
        // One instant for every retarget below, so a reset's arc and marker
        // share their start as well as their duration and curve.
        let at = Instant::now();
        let mut moving = false;
        for k in 0..2 {
            let reset = confirmed_reset(old, new.as_ref(), &kinds[k]);
            let a = &mut self.rings[i].arcs[k];
            match target[k] {
                None => *a = Tween::settled(0.0),
                Some(v) if (a.to - v).abs() > 1e-4 => {
                    let (d, c) = if reset {
                        (t::RESET, EASE_IN_OUT)
                    } else {
                        (progress_duration((v - a.value_at(at)) * 100.0), EASE_OUT)
                    };
                    a.retarget_at(at, v, mode.dur(d), c);
                    moving |= mode.any();
                }
                Some(_) => {}
            }
            // Markers move to a new cycle position only on a confirmed reset (in
            // step with the arc) or as time passes within the same cycle. One that
            // reappears without a confirmed reset is placed, never swept.
            let was_shown = mark_target(old, &kinds[k], now).is_some();
            let m = &mut self.rings[i].marks[k];
            match marks[k] {
                None => {}
                Some(v) if reset => {
                    m.retarget_at(at, v, mode.dur(t::RESET), EASE_IN_OUT);
                    moving |= mode.any();
                }
                Some(v) if !was_shown => *m = Tween::settled(v),
                Some(v) if (m.to - v).abs() >= MARK_STEP => {
                    let d = progress_duration((v - m.value_at(at)) * 100.0);
                    m.retarget_at(at, v, mode.dur(d), EASE_OUT);
                    moving |= mode.any();
                }
                Some(_) => {}
            }
        }
        if moving {
            self.ensure_pump();
        }
    }

    fn static_spec(&self, i: usize) -> StaticSpec {
        let v = &self.providers[i];
        let target = self.targets(i);
        let track = |t: Option<f32>| {
            if t.is_some() {
                Track::Present
            } else {
                Track::Missing
            }
        };
        // Gemini reports no five-hour limit: its outer track stays broken (A23).
        StaticSpec {
            provider: v.provider,
            tracks: [track(target[0]), track(target[1])],
            loading: matches!(v.feed, Feed::Loading),
            unavailable: matches!(v.feed, Feed::Unavailable(_)),
        }
    }

    fn awaiting(&self, i: usize, k: &WindowKind, now: UtcMillis) -> bool {
        self.providers[i]
            .observation()
            .and_then(|o| o.window(k))
            .map(|w| {
                matches!(
                    w.reset_state(now),
                    aum_domain::ResetState::AwaitingConfirmation
                )
            })
            .unwrap_or(false)
    }

    fn arc_spec(&self, i: usize, at: Instant) -> ArcSpec {
        let now = self.now();
        let v = &self.providers[i];
        let target = self.targets(i);
        let stale = model::freshness(v, now) == model::Freshness::Stale;
        let shown = &self.rings[i].arcs;
        let marks = self.mark_targets(i);
        let shown_marks = &self.rings[i].marks;
        let kinds = [WindowKind::FiveHour, WindowKind::Weekly];
        let mix = self.marker_mix.value_at(at).clamp(0.0, 1.0);
        let cur = self
            .settings
            .show_markers
            .then_some(self.settings.marker_style);
        let look = |style: Option<MarkerStyle>, alpha: f32| {
            style
                .filter(|_| alpha > 0.001)
                .map(|style| MarkLook { style, alpha })
        };
        ArcSpec {
            provider: v.provider,
            values: [0, 1].map(|k| target[k].map(|_| shown[k].value_at(at))),
            muted: [0, 1].map(|k| stale || self.awaiting(i, &kinds[k], now)),
            warn: [0, 1].map(|k| {
                target[k].is_some_and(|f| f as f64 * 100.0 >= self.settings.warn_at - 1e-9)
                    && self.settings.warn_style != WarnStyle::Off
            }),
            style: self.settings.warn_style,
            badge_clock: stale || kinds.iter().any(|k| self.awaiting(i, k, now)),
            pinned: self.pinned == Some(i),
            marks: [0, 1].map(|k| {
                marks[k]
                    .filter(|_| target[k].is_some())
                    .map(|_| shown_marks[k].value_at(at))
            }),
            looks: [look(self.marker_prev, 1.0 - mix), look(cur, mix)],
        }
    }

    /// Drawing DPI for the ring size, and the layer side in pixels (with bleed).
    fn ring_px(&self) -> (f32, u32) {
        let dpi = self.dpi() * self.ring_size / RING_SIZE;
        (dpi, (RING_LAYER * dpi / 96.0).round() as u32)
    }

    /// Layers sit `RING_BLEED` up and left of the ring square.
    fn place_layers(&self, r: &RingVis) {
        let (dpi, _) = self.ring_px();
        let b = -(RING_BLEED * dpi / 96.0).round();
        // SAFETY: visual properties.
        unsafe {
            for v in [&r.stat, &r.arc, &r.halo] {
                let _ = v.SetOffsetX2(b);
                let _ = v.SetOffsetY2(b);
            }
        }
    }

    /// The selected ring's halo fades in or out (compositor only, no redraw).
    fn render_halo(&mut self, i: usize) {
        let (dpi, px) = self.ring_px();
        let theme = self.theme;
        let provider = self.providers[i].provider;
        let key = (provider, theme.kind, theme.dark, px);
        if self.rings[i].halo_key != Some(key)
            && let Ok(surf) = self.gfx.surface(px, px)
        {
            let gfx = &self.gfx;
            let _ = gfx.draw(&surf, dpi, |dc| {
                paint::draw_ring_halo(&Painter { dc, gfx }, &theme, provider)
            });
            // SAFETY: visual content update.
            unsafe {
                let _ = self.rings[i].halo.SetContent(&surf);
            }
            self.rings[i].halo_surface = Some(surf);
            self.rings[i].halo_key = Some(key);
        }
        let on = self.popup.state == PopState::Shown && self.popup.provider == Some(i);
        let target = if on { 1.0 } else { 0.0 };
        if self.rings[i].halo_fade.to == target {
            return;
        }
        let mode = self.mode();
        let r = &mut self.rings[i];
        r.halo_fade.retarget(target, mode.dur(t::FAST), EASE_OUT);
        let dev = &self.gfx.dcomp;
        // SAFETY: compositor animation on our visual.
        unsafe {
            if mode.any() {
                if let Ok(a) = r.halo_fade.to_dcomp(dev) {
                    let _ = r.halo_effect.SetOpacity(&a);
                }
            } else {
                let _ = r.halo_effect.SetOpacity2(target);
            }
        }
    }

    /// Redraws a ring's layers only when their inputs changed: the static layer
    /// (logo included) is cached across hover, scaling and arc animation.
    fn render_ring(&mut self, i: usize) {
        self.render_halo(i);
        let (dpi, px) = self.ring_px();
        let theme = self.theme;
        let at = Instant::now();
        let sk = StatKey {
            spec: self.static_spec(i),
            kind: theme.kind,
            dark: theme.dark,
            px,
        };
        if self.rings[i].stat_key != Some(sk) {
            let reuse = self.rings[i].stat_key.is_some_and(|k| k.px == px);
            let surf = match self.rings[i].stat_surface.clone().filter(|_| reuse) {
                Some(s) => Some(s),
                None => self.gfx.surface(px, px).ok(),
            };
            if let Some(surf) = surf {
                let (gfx, logos) = (&self.gfx, &self.logos);
                let _ = gfx.draw(&surf, dpi, |dc| {
                    paint::draw_ring_static(&Painter { dc, gfx }, &theme, logos, &sk.spec)
                });
                // SAFETY: visual content update.
                unsafe {
                    let _ = self.rings[i].stat.SetContent(&surf);
                }
                self.rings[i].stat_surface = Some(surf);
                self.rings[i].stat_key = Some(sk);
            }
        }
        let ak = ArcKey {
            spec: self.arc_spec(i, at),
            kind: theme.kind,
            dark: theme.dark,
            px,
        };
        if self.rings[i].arc_key != Some(ak) {
            let reuse = self.rings[i].arc_key.is_some_and(|k| k.px == px);
            let surf = match self.rings[i].arc_surface.clone().filter(|_| reuse) {
                Some(s) => Some(s),
                None => self.gfx.surface(px, px).ok(),
            };
            if let Some(surf) = surf {
                let gfx = &self.gfx;
                let _ = gfx.draw(&surf, dpi, |dc| {
                    paint::draw_ring_arcs(&Painter { dc, gfx }, &theme, &ak.spec)
                });
                // SAFETY: visual content update.
                unsafe {
                    let _ = self.rings[i].arc.SetContent(&surf);
                }
                self.rings[i].arc_surface = Some(surf);
                self.rings[i].arc_key = Some(ak);
            }
        }
    }

    fn render_rings(&mut self) {
        for i in 0..self.rings.len() {
            self.render_ring(i);
        }
        // SAFETY: commit the batch.
        unsafe {
            let _ = self.gfx.dcomp.Commit();
        }
    }

    /// Display-paced frames (DwmFlush) only while app-drawn motion is in flight.
    fn ensure_pump(&mut self) {
        if self.pump_running.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(log) = self.frame_log.as_mut() {
            log.1 = Instant::now();
            log.2 = 0;
        }
        let hwnd = self.ring_hwnd.0 as isize;
        let running = self.pump_running.clone();
        let pending = self.frame_pending.clone();
        std::thread::spawn(move || {
            while running.load(Ordering::SeqCst) {
                // SAFETY: blocks until the next composition pass.
                if unsafe { DwmFlush() }.is_err() {
                    std::thread::sleep(Duration::from_millis(16));
                }
                // One frame message at a time: never a backlog.
                if !pending.swap(true, Ordering::SeqCst) {
                    post(hwnd, WM_APP_FRAME);
                }
            }
        });
    }

    fn animating(&self, at: Instant) -> bool {
        self.rings
            .iter()
            .any(|r| r.arcs.iter().chain(&r.marks).any(|t| t.running_at(at)))
            || self.marker_mix.running_at(at)
            || self.popup.glide.is_some()
            || self.snap.is_some()
    }

    fn on_frame(&mut self) {
        self.frame_pending.store(false, Ordering::SeqCst);
        let at = Instant::now();
        // Arc layers (each redraws only if its displayed values changed).
        for i in 0..self.rings.len() {
            self.render_ring(i);
        }
        // Popup bars follow their ring with the same curve and start time.
        if let (PopState::Shown, Some(i)) = (self.popup.state, self.popup.provider)
            && i < self.rings.len()
        {
            let r = &self.rings[i];
            let moving = r.arcs.iter().chain(&r.marks).any(|t| t.running_at(at));
            if moving || self.popup.bars_live {
                self.popup.bars_live = moving;
                self.render_popup_content(i);
            }
        }
        // Provider glide: the window itself moves, so hit-testing matches the view.
        if let Some((from, tw)) = self.popup.glide {
            let p = tw.value_at(at);
            let to = self.popup.target;
            let lerp = |a: i32, b: i32| a + ((b - a) as f32 * p).round() as i32;
            self.popup.rect = RECT {
                left: lerp(from.left, to.left),
                top: lerp(from.top, to.top),
                right: lerp(from.right, to.right),
                bottom: lerp(from.bottom, to.bottom),
            };
            if !tw.running_at(at) {
                self.popup.rect = to;
                self.popup.glide = None;
            }
            self.place_popup_window();
        }
        if let Some(sn) = &self.snap {
            let p = sn.t.value_at(at);
            let x = sn.from.x + ((sn.to.x - sn.from.x) as f32 * p).round() as i32;
            let y = sn.from.y + ((sn.to.y - sn.from.y) as f32 * p).round() as i32;
            let done = !sn.t.running_at(at);
            self.move_stack(x, y);
            if done {
                self.snap = None;
                self.after_stack_moved();
            }
        }
        // SAFETY: one commit per frame.
        unsafe {
            let _ = self.gfx.dcomp.Commit();
        }
        if let Some(log) = self.frame_log.as_mut() {
            log.2 += 1;
        }
        if !self.animating(at)
            && !self.popup.bars_live
            && self.pump_running.swap(false, Ordering::SeqCst)
            && let Some((path, t0, n)) = &self.frame_log
        {
            use std::io::Write;
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = writeln!(
                    f,
                    "pump run: {n} frames over {ms:.0} ms ({:.0} fps)",
                    *n as f64 / ms * 1000.0
                );
            }
        }
    }

    /// Explicit stop: every animation jumps to its end state and frames cease.
    fn stop_all_motion(&mut self) {
        for r in self.rings.iter_mut() {
            for a in r.arcs.iter_mut().chain(r.marks.iter_mut()) {
                a.finish();
            }
        }
        self.marker_mix.finish();
        if self.popup.glide.take().is_some() {
            self.popup.rect = self.popup.target;
            self.place_popup_window();
        }
        if let Some(sn) = self.snap.take() {
            self.move_stack(sn.to.x, sn.to.y);
        }
        self.pump_running.store(false, Ordering::SeqCst);
        self.render_rings();
        if let (PopState::Shown, Some(i)) = (self.popup.state, self.popup.provider) {
            self.popup.bars_live = false;
            self.render_popup_content(i);
        }
    }

    // ---------- geometry ----------

    fn ring_rect(&self) -> RECT {
        let mut r = RECT::default();
        // SAFETY: our window.
        unsafe {
            let _ = GetWindowRect(self.ring_hwnd, &mut r);
        }
        r
    }

    fn move_stack(&self, x: i32, y: i32) {
        // SAFETY: our window.
        unsafe {
            let _ = SetWindowPos(
                self.ring_hwnd,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    fn work_area(&self) -> RECT {
        // SAFETY: monitor query for our window.
        unsafe {
            let mon = MonitorFromWindow(self.ring_hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(mon, &mut mi);
            mi.rcWork
        }
    }

    /// Hit test on the unscaled ring squares (hover growth stays in the padding).
    fn hit(&self, pt: POINT) -> Option<usize> {
        let s = self.dpi() / 96.0;
        let (x, y) = (pt.x as f32 / s, pt.y as f32 / s);
        (0..self.providers.len()).find(|&i| {
            let (ox, oy) = ring_origin(i, self.ring_size);
            x >= ox && x < ox + self.ring_size && y >= oy && y < oy + self.ring_size
        })
    }

    fn apply_glass(&mut self) {
        let hwnd = self.popup.hwnd;
        let glass = self.theme.kind == ThemeKind::Glass;
        // SAFETY: DWM attributes on our popup window.
        unsafe {
            let dark = BOOL(self.theme.dark as i32);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as _,
                4,
            );
            let corner = if glass {
                DWMWCP_ROUND
            } else {
                DWMWCP_DONOTROUND
            };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as _,
                4,
            );
            let m = if glass { -1 } else { 0 };
            let _ = DwmExtendFrameIntoClientArea(
                hwnd,
                &MARGINS {
                    cxLeftWidth: m,
                    cxRightWidth: m,
                    cyTopHeight: m,
                    cyBottomHeight: m,
                },
            );
            let kind = if glass {
                DWMSBT_TRANSIENTWINDOW
            } else {
                DWMSBT_NONE
            };
            self.popup.glass_ok =
                DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &kind as *const _ as _, 4)
                    .is_ok()
                    && glass;
        }
        self.popup.shell_key = None;
    }

    // ---------- popup ----------

    fn pin_at(&self, pt: POINT) -> Option<usize> {
        let s = self.dpi() / 96.0;
        let h = self.popup.rect.bottom - self.popup.rect.top;
        if self.popup.state == PopState::Shown
            && self.popup.glide.is_none()
            && paint::pin_hit(&self.theme, h as f32 / s, pt.x as f32 / s, pt.y as f32 / s)
        {
            self.popup.provider
        } else {
            None
        }
    }

    fn popup_every(&self, i: usize) -> String {
        if !self.live {
            return "simulated".into();
        }
        match self.providers[i].provider {
            ProviderId::Claude => every_label(self.settings.claude_interval),
            ProviderId::Codex => every_label(self.settings.codex_interval),
            ProviderId::Gemini => every_label(self.settings.gemini_interval),
        }
    }

    /// Panel height in pixels including shadow margins.
    fn popup_height_px(&self, i: usize) -> i32 {
        let s = self.dpi() / 96.0;
        let m = paint::shadow_margin(&self.theme);
        let every = self.popup_every(i);
        let h_dip = paint::popup_height(&PopupSpec {
            view: &self.providers[i],
            now: self.now(),
            pinned: self.pinned == Some(i),
            bars: [None, None],
            ticks: [None, None],
            warn_at: self.settings.warn_at,
            warn_style: self.settings.warn_style,
            every: &every,
        });
        ((h_dip + 2.0 * m) * s).round() as i32
    }

    /// Final window rectangle for provider `i`: left of the stack at the ring,
    /// flipped right when there is no room, then clamped.
    fn popup_target(&self, i: usize, h_px: i32) -> (RECT, bool) {
        let s = self.dpi() / 96.0;
        let m = paint::shadow_margin(&self.theme);
        let w_px = ((paint::POPUP_W + 2.0 * m) * s).round() as i32;
        let rr = self.ring_rect();
        let work = self.work_area();
        let (ox, oy) = ring_origin(i, self.ring_size);
        let ring_left = rr.left + (ox * s).round() as i32;
        let ring_right = ring_left + (self.ring_size * s).round() as i32;
        let ring_top = rr.top + (oy * s).round() as i32;
        let gap = (10.0 * s).round() as i32;
        let mpx = (m * s).round() as i32;
        let mut x = ring_left - gap - (w_px - mpx);
        let mut flipped = false;
        if x + mpx < work.left {
            x = ring_right + gap - mpx;
            flipped = true;
        }
        let y = (ring_top - mpx).clamp(
            work.top - mpx,
            (work.bottom - h_px + mpx).max(work.top - mpx),
        );
        (
            RECT {
                left: x,
                top: y,
                right: x + w_px,
                bottom: y + h_px,
            },
            flipped,
        )
    }

    /// The panel shell is drawn once at `full_h`; a clip plus a bottom "cap" (the
    /// same surface's bottom edge) lets the panel take any shorter height without
    /// redrawing, so height changes animate with no bitmap regeneration.
    fn ensure_shell(&mut self, w_px: i32, full_h: i32) {
        let theme = self.theme;
        if let Some((w, h, k, d)) = self.popup.shell_key
            && w == w_px
            && h >= full_h
            && k == theme.kind
            && d == theme.dark
        {
            return;
        }
        let dpi = self.dpi();
        let s = dpi / 96.0;
        if let Ok(surf) = self.gfx.surface(w_px as u32, full_h as u32) {
            let gfx = &self.gfx;
            let (wd, hd) = (w_px as f32 / s, full_h as f32 / s);
            let _ = gfx.draw(&surf, dpi, |dc| {
                paint::draw_panel(&Painter { dc, gfx }, &theme, wd, hd, 16.0)
            });
            // SAFETY: visual updates.
            unsafe {
                let _ = self.popup.shell.SetContent(&surf);
                let _ = self.popup.cap.SetContent(&surf);
            }
            self.popup.shell_surface = Some(surf);
            self.popup.shell_key = Some((w_px, full_h, theme.kind, theme.dark));
        }
    }

    /// Clip rectangles for the current window height.
    fn popup_clips(&self) -> (D2D_RECT_F, f32, D2D_RECT_F, D2D_RECT_F) {
        let s = self.dpi() / 96.0;
        let m = paint::shadow_margin(&self.theme);
        let r = self.popup.rect;
        let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        let full = self.popup.shell_key.map_or(h, |k| k.1 as f32);
        let cap = ((m + 20.0) * s).round().min(h / 2.0);
        let shell = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: w,
            bottom: h - cap,
        };
        let cap_clip = D2D_RECT_F {
            left: 0.0,
            top: full - cap,
            right: w,
            bottom: full,
        };
        let content = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: w,
            bottom: h - (m * s).round(),
        };
        (shell, h - full, cap_clip, content)
    }

    fn place_popup_window(&self) {
        let r = self.popup.rect;
        let (shell, cap_y, cap, content) = self.popup_clips();
        // SAFETY: window placement without activation + visual clips.
        unsafe {
            let _ = SetWindowPos(
                self.popup.hwnd,
                Some(HWND_TOPMOST),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = self.popup.shell.SetClip2(&shell);
            let _ = self.popup.cap.SetOffsetY2(cap_y);
            let _ = self.popup.cap.SetClip2(&cap);
            let _ = self.popup.content.SetClip2(&content);
        }
    }

    /// Draws provider `i`'s details. Text always shows the real reading; bars use
    /// the ring's animated values while that ring is moving.
    fn render_popup_content(&mut self, i: usize) {
        let dpi = self.dpi();
        let theme = self.theme;
        let h_px = self.popup_height_px(i);
        let w_px = self.popup.target.right - self.popup.target.left;
        let at = Instant::now();
        let (bars, ticks) = self.bar_values(i, at);
        let every = self.popup_every(i);
        let reuse =
            matches!(&self.popup.content_surface, Some((_, w, h)) if *w == w_px && *h == h_px);
        let surf = if reuse {
            self.popup.content_surface.as_ref().map(|c| c.0.clone())
        } else {
            self.gfx.surface(w_px as u32, h_px as u32).ok()
        };
        let Some(surf) = surf else { return };
        let spec = PopupSpec {
            view: &self.providers[i],
            now: self.now(),
            pinned: self.pinned == Some(i),
            bars,
            ticks,
            warn_at: self.settings.warn_at,
            warn_style: self.settings.warn_style,
            every: &every,
        };
        let (gfx, logos) = (&self.gfx, &self.logos);
        let _ = gfx.draw(&surf, dpi, |dc| {
            paint::draw_content(&Painter { dc, gfx }, &theme, logos, &spec)
        });
        // SAFETY: visual update.
        unsafe {
            let _ = self.popup.content.SetContent(&surf);
        }
        self.popup.content_surface = Some((surf, w_px, h_px));
    }

    /// Animated bar fractions and elapsed ticks in popup row order (five hours,
    /// then weekly), `None` where the ring is at rest.
    fn bar_values(&self, i: usize, at: Instant) -> ([Option<f32>; 2], [Option<f32>; 2]) {
        let (mut bars, mut ticks) = ([None, None], [None, None]);
        let Some(o) = self.providers[i].observation() else {
            return (bars, ticks);
        };
        let mut row = 0;
        for (k, kind) in [WindowKind::FiveHour, WindowKind::Weekly]
            .iter()
            .enumerate()
        {
            if o.window(kind).is_some() {
                let (a, m) = (&self.rings[i].arcs[k], &self.rings[i].marks[k]);
                if a.running_at(at) {
                    bars[row] = Some(a.value_at(at));
                }
                if m.running_at(at) {
                    ticks[row] = Some(m.value_at(at));
                }
                row += 1;
            }
        }
        (bars, ticks)
    }

    fn show_popup(&mut self, i: usize) {
        if i >= self.providers.len() {
            return;
        }
        let mode = self.mode();
        let s = self.dpi() / 96.0;
        let m = paint::shadow_margin(&self.theme);
        let glass = self.theme.kind == ThemeKind::Glass;
        let h_px = self.popup_height_px(i);
        let (target, flipped) = self.popup_target(i, h_px);
        let switching = self.popup.state == PopState::Shown
            && self.popup.provider.is_some_and(|p| p != i)
            && mode.any();
        let from = self.popup.rect;
        let full_h = if switching {
            h_px.max(from.bottom - from.top)
        } else {
            h_px
        };
        self.ensure_shell(target.right - target.left, full_h);
        let dev = self.gfx.dcomp.clone();

        // Content crossfade on a provider switch: the old content fades out over
        // the incoming one; the two providers' numbers are never blended.
        if switching && let Some((old, _, _)) = self.popup.content_surface.take() {
            // SAFETY: ghost visual for the outgoing content.
            unsafe {
                if let (Ok(g), Ok(fx)) = (dev.CreateVisual(), dev.CreateEffectGroup()) {
                    let _ = g.SetContent(&old);
                    let _ = g.SetEffect(&fx);
                    let (_, _, _, clip) = self.popup_clips();
                    let _ = g.SetClip2(&clip);
                    let fade = Tween::with(1.0, 0.0, mode.dur(t::FAST), EASE_OUT);
                    if let Ok(a) = fade.to_dcomp(&dev) {
                        let _ = fx.SetOpacity(&a);
                    }
                    let _ = self
                        .popup
                        .comp
                        .root
                        .AddVisual(&g, true, &self.popup.content);
                    self.ghosts.push((self.popup.comp.root.clone(), g));
                    self.arm_ghost_cleanup(mode.dur(t::LAYOUT));
                }
            }
        }
        self.popup.target = target;
        self.popup.provider = Some(i);
        self.render_popup_content(i);

        // SAFETY: compositor animations on our visuals.
        unsafe {
            let _ = KillTimer(Some(self.ring_hwnd), T_HIDE_DONE);
            // Scale grows out of the panel corner nearest the ring.
            let cx = if flipped {
                (m * s).round()
            } else {
                target.right as f32 - target.left as f32 - (m * s).round()
            };
            let _ = self.popup.scale.SetCenterX2(cx);
            let _ = self.popup.scale.SetCenterY2((m * s).round());
            match (self.popup.state, mode.any()) {
                (_, false) => {
                    self.popup.glide = None;
                    self.popup.rect = target;
                    self.popup.opacity = Tween::settled(1.0);
                    self.popup.zoom = Tween::settled(1.0);
                    self.popup.shift = Tween::settled(0.0);
                    let _ = self.popup.effect.SetOpacity2(1.0);
                    let _ = self.popup.scale.SetScaleX2(1.0);
                    let _ = self.popup.scale.SetScaleY2(1.0);
                    let _ = self.popup.comp.root.SetOffsetX2(0.0);
                    let _ = self.popup.content_effect.SetOpacity2(1.0);
                }
                (PopState::Shown, true) => {
                    if switching {
                        if mode.spatial() {
                            self.popup.glide =
                                Some((from, Tween::with(0.0, 1.0, t::LAYOUT, EASE_IN_OUT)));
                            self.ensure_pump();
                        } else {
                            self.popup.rect = target;
                        }
                        let fade_in = Tween::with(0.0, 1.0, mode.dur(t::FAST), EASE_OUT)
                            .delayed(mode.dur(t::INSTANT) / 2);
                        if let Ok(a) = fade_in.to_dcomp(&dev) {
                            let _ = self.popup.content_effect.SetOpacity(&a);
                        }
                    } else if self.popup.glide.is_none() {
                        self.popup.rect = target;
                    }
                }
                (PopState::Hidden | PopState::Hiding, true) => {
                    // Reverse mid-close from the current visual state.
                    let fresh = self.popup.state == PopState::Hidden;
                    let spatial = mode.spatial() && !glass;
                    let toward = if flipped { -1.0 } else { 1.0 } * POPUP_SHIFT_DIP * s;
                    let (o0, z0, s0) = if fresh {
                        (
                            0.0,
                            if spatial { POPUP_SCALE_FROM } else { 1.0 },
                            if spatial { toward } else { 0.0 },
                        )
                    } else {
                        (
                            self.popup.opacity.value(),
                            self.popup.zoom.value(),
                            self.popup.shift.value(),
                        )
                    };
                    let dur = mode.dur(t::NORMAL);
                    self.popup.glide = None;
                    self.popup.rect = target;
                    self.popup.opacity = Tween::with(o0, 1.0, dur, EASE_OUT);
                    self.popup.zoom = Tween::with(z0, 1.0, dur, EASE_OUT);
                    self.popup.shift = Tween::with(s0, 0.0, dur, EASE_OUT);
                    let _ = self.popup.content_effect.SetOpacity2(1.0);
                    self.apply_popup_anim();
                }
            }
        }
        self.popup.state = PopState::Shown;
        self.place_popup_window();
        self.render_rings();
        self.schedule_minute();
    }

    fn apply_popup_anim(&self) {
        let dev = &self.gfx.dcomp;
        // SAFETY: compositor animations on our visuals.
        unsafe {
            if let Ok(a) = self.popup.opacity.to_dcomp(dev) {
                let _ = self.popup.effect.SetOpacity(&a);
            }
            if let (Ok(ax), Ok(ay)) = (self.popup.zoom.to_dcomp(dev), self.popup.zoom.to_dcomp(dev))
            {
                let _ = self.popup.scale.SetScaleX(&ax);
                let _ = self.popup.scale.SetScaleY(&ay);
            }
            if let Ok(a) = self.popup.shift.to_dcomp(dev) {
                let _ = self.popup.comp.root.SetOffsetX(&a);
            }
        }
    }

    fn hide_popup(&mut self, animate: bool) {
        if self.popup.state == PopState::Hidden {
            return;
        }
        kill(self.ring_hwnd, T_MINUTE);
        let mode = self.mode();
        if animate && mode.any() && self.popup.state == PopState::Shown {
            let s = self.dpi() / 96.0;
            let spatial = mode.spatial() && self.theme.kind != ThemeKind::Glass;
            let toward = if self.popup.rect.left > self.ring_rect().left {
                -1.0
            } else {
                1.0
            } * POPUP_SHIFT_DIP
                * s;
            let dur = mode.dur(t::CLOSE);
            self.popup.glide = None;
            self.popup.opacity.retarget(0.0, dur, EASE_IN);
            self.popup
                .zoom
                .retarget(if spatial { POPUP_SCALE_FROM } else { 1.0 }, dur, EASE_IN);
            self.popup
                .shift
                .retarget(if spatial { toward } else { 0.0 }, dur, EASE_IN);
            self.apply_popup_anim();
            // SAFETY: commit + one-shot completion timer.
            unsafe {
                let _ = self.gfx.dcomp.Commit();
                SetTimer(
                    Some(self.ring_hwnd),
                    T_HIDE_DONE,
                    dur.as_millis() as u32 + 20,
                    None,
                );
            }
            self.popup.state = PopState::Hiding;
            self.render_rings();
        } else {
            self.finish_hide();
        }
    }

    fn finish_hide(&mut self) {
        // A true hide: no zero-opacity layer left for the compositor (UI_DESIGN).
        // SAFETY: our windows.
        unsafe {
            let _ = KillTimer(Some(self.ring_hwnd), T_HIDE_DONE);
            let _ = KillTimer(Some(self.ring_hwnd), T_MINUTE);
            let _ = ShowWindow(self.popup.hwnd, SW_HIDE);
            let _ = self.popup.effect.SetOpacity2(0.0);
            let _ = self.gfx.dcomp.Commit();
        }
        self.popup.opacity = Tween::settled(0.0);
        self.popup.zoom = Tween::settled(POPUP_SCALE_FROM);
        self.popup.shift = Tween::settled(0.0);
        self.popup.glide = None;
        self.popup.bars_live = false;
        self.popup.state = PopState::Hidden;
        self.popup.provider = None;
        self.over_popup = false;
        self.pin_pressed = None;
        self.render_rings();
    }

    /// Pointer left both surfaces long enough: restore the pin or dismiss.
    fn on_grace_expired(&mut self) {
        if self.hover.is_some() || self.over_popup || self.menu.visible || self.drag.is_some() {
            return;
        }
        match self.pinned {
            Some(p) if self.popup.provider != Some(p) => self.show_popup(p),
            Some(_) => {}
            None => self.hide_popup(true),
        }
    }

    fn arm_grace(&self) {
        // SAFETY: timer on our window.
        unsafe {
            SetTimer(Some(self.ring_hwnd), T_DISMISS, GRACE_MS, None);
        }
    }

    fn cancel_grace(&self) {
        kill(self.ring_hwnd, T_DISMISS);
    }

    fn arm_ghost_cleanup(&self, after: Duration) {
        // SAFETY: timer on our window.
        unsafe {
            SetTimer(
                Some(self.ring_hwnd),
                T_GHOSTS,
                after.as_millis() as u32 + 40,
                None,
            );
        }
    }

    fn cleanup_ghosts(&mut self) {
        kill(self.ring_hwnd, T_GHOSTS);
        for (parent, g) in self.ghosts.drain(..) {
            // SAFETY: removing our own child visual.
            unsafe {
                let _ = parent.RemoveVisual(&g);
            }
        }
        // SAFETY: commit.
        unsafe {
            let _ = self.gfx.dcomp.Commit();
        }
    }

    /// The one minute-boundary wake: it updates visible minute labels while
    /// details are open and moves elapsed markers while any is on screen. No
    /// timer runs when neither applies (hidden widget, markers off or none shown).
    fn schedule_minute(&self) {
        // SAFETY: timer on our window.
        unsafe {
            if self.minute_needed() {
                let ms = 60_000 - (self.now().0.rem_euclid(60_000)) as u32 + 50;
                SetTimer(Some(self.ring_hwnd), T_MINUTE, ms, None);
            } else {
                let _ = KillTimer(Some(self.ring_hwnd), T_MINUTE);
            }
        }
    }

    fn popup_open(&self) -> Option<usize> {
        match (self.popup.state, self.popup.provider) {
            (PopState::Shown, Some(i)) => Some(i),
            _ => None,
        }
    }

    fn widget_shown(&self) -> bool {
        !self.hidden_fullscreen && !self.manual_hidden
    }

    fn markers_shown(&self) -> bool {
        self.settings.show_markers
            && self.widget_shown()
            && (0..self.rings.len()).any(|i| self.mark_targets(i).iter().any(Option::is_some))
    }

    fn minute_needed(&self) -> bool {
        self.popup_open().is_some() || self.markers_shown()
    }

    fn on_minute(&mut self) {
        if self.widget_shown() {
            self.tick_marks();
        }
        if let Some(i) = self.popup_open() {
            self.show_popup(i);
        }
        self.schedule_minute();
    }

    /// Moves markers to where time has carried them. Only markers whose drawn
    /// position changes are touched; a marker never rotates continuously.
    /// `glide` false places them (fullscreen exit, showing the widget again).
    fn tick_marks_with(&mut self, glide: bool) {
        let mode = self.mode();
        let at = Instant::now();
        let mut moving = false;
        for i in 0..self.rings.len() {
            let marks = self.mark_targets(i);
            for (k, m) in self.rings[i].marks.iter_mut().enumerate() {
                let Some(v) = marks[k] else { continue };
                if m.running_at(at) || (m.to - v).abs() < MARK_STEP {
                    continue; // a sweep in flight already ends at the right place
                }
                if glide && mode.any() && (m.to - v).abs() >= MARK_GLIDE {
                    let d = progress_duration((v - m.value_at(at)) * 100.0);
                    m.retarget_at(at, v, mode.dur(d), EASE_OUT);
                    moving = true;
                } else {
                    *m = Tween::settled(v);
                }
            }
        }
        if moving {
            self.ensure_pump();
        }
        self.render_rings();
    }

    fn tick_marks(&mut self) {
        self.tick_marks_with(true);
    }

    /// Marker style or visibility change: a short crossfade between the two
    /// looks in the arc layer. Positions and arcs are untouched.
    fn set_markers(&mut self, show: bool, style: MarkerStyle) {
        let mode = self.mode();
        let old = self
            .settings
            .show_markers
            .then_some(self.settings.marker_style);
        let new = show.then_some(style);
        if old == new {
            return;
        }
        self.settings.show_markers = show;
        self.settings.marker_style = style;
        self.save_settings();
        self.marker_prev = old;
        self.marker_mix = Tween::with(0.0, 1.0, mode.dur(t::NORMAL), EASE_IN_OUT);
        if new.is_some() {
            // Returning markers start where time has put them, not where they
            // were when hidden.
            self.tick_marks_with(false);
        }
        if mode.any() {
            self.ensure_pump();
        } else {
            self.marker_mix.finish();
        }
        self.render_rings();
        self.schedule_minute();
    }

    /// One wake at the earliest upcoming reset so rings switch to "awaiting".
    fn schedule_expiry(&self) {
        let now = self.now();
        let next = self
            .providers
            .iter()
            .filter_map(|v| v.observation())
            .flat_map(|o| o.windows.iter())
            .filter_map(|w| w.resets_at)
            .filter(|t| *t > now)
            .min();
        // SAFETY: timer on our window.
        unsafe {
            match next {
                Some(t) => {
                    let ms = (t.0 - now.0 + 500).clamp(1_000, i32::MAX as i64) as u32;
                    SetTimer(Some(self.ring_hwnd), T_EXPIRY, ms, None);
                }
                None => {
                    let _ = KillTimer(Some(self.ring_hwnd), T_EXPIRY);
                }
            }
        }
    }

    /// Theme change: new surfaces are drawn once and crossfade over the old ones.
    /// Values, arcs and positions are preserved; nothing re-sweeps.
    fn set_theme(&mut self, kind: ThemeKind) {
        let mode = self.mode();
        let dev = self.gfx.dcomp.clone();
        if mode.any() {
            let fade = Tween::with(1.0, 0.0, mode.dur(t::THEME), EASE_IN_OUT);
            // SAFETY: ghost visuals holding the outgoing surfaces.
            unsafe {
                let ghost = |parent: &IDCompositionVisual,
                             parts: &[(Option<IDCompositionSurface>, Option<D2D_RECT_F>, f32)],
                             ghosts: &mut Vec<(IDCompositionVisual, IDCompositionVisual)>| {
                    let (Ok(g), Ok(fx)) = (dev.CreateVisual(), dev.CreateEffectGroup()) else {
                        return;
                    };
                    let _ = g.SetEffect(&fx);
                    if let Ok(a) = fade.to_dcomp(&dev) {
                        let _ = fx.SetOpacity(&a);
                    }
                    for (surf, clip, dy) in parts {
                        if let (Some(surf), Ok(v)) = (surf, dev.CreateVisual()) {
                            let _ = v.SetContent(surf);
                            if let Some(c) = clip {
                                let _ = v.SetClip2(c);
                            }
                            let _ = v.SetOffsetY2(*dy);
                            let _ = g.AddVisual(&v, true, None);
                        }
                    }
                    let _ = parent.AddVisual(&g, true, None);
                    ghosts.push((parent.clone(), g));
                };
                for r in self.rings.iter() {
                    ghost(
                        &r.holder,
                        &[
                            (r.stat_surface.clone(), None, 0.0),
                            (r.arc_surface.clone(), None, 0.0),
                        ],
                        &mut self.ghosts,
                    );
                }
                if self.popup.state == PopState::Shown {
                    let (shell, cap_y, cap, content) = self.popup_clips();
                    let shell_surf = self.popup.shell_surface.clone();
                    let content_surf = self.popup.content_surface.as_ref().map(|c| c.0.clone());
                    ghost(
                        &self.popup.comp.root,
                        &[
                            (shell_surf.clone(), Some(shell), 0.0),
                            (shell_surf, Some(cap), cap_y),
                            (content_surf, Some(content), 0.0),
                        ],
                        &mut self.ghosts,
                    );
                }
            }
            self.arm_ghost_cleanup(mode.dur(t::THEME));
        }
        // Fresh surfaces so the ghosts keep the old pixels.
        for r in self.rings.iter_mut() {
            r.stat_surface = None;
            r.arc_surface = None;
            r.stat_key = None;
            r.arc_key = None;
        }
        self.popup.shell_surface = None;
        self.popup.shell_key = None;
        self.popup.content_surface = None;
        self.theme = Theme::new(kind, system_dark());
        self.apply_glass();
        self.render_rings();
        if let (PopState::Shown, Some(i)) = (self.popup.state, self.popup.provider) {
            self.show_popup(i);
        }
    }

    // ---------- drag and snap ----------

    fn set_lift(&self, to: f32) {
        let mode = self.mode();
        let s = self.dpi() / 96.0;
        let r = self.ring_rect();
        let dev = &self.gfx.dcomp;
        // SAFETY: compositor animation on the stack root.
        unsafe {
            let _ = self
                .stack_scale
                .SetCenterX2((r.right - r.left) as f32 / 2.0);
            let _ = self
                .stack_scale
                .SetCenterY2((r.bottom - r.top) as f32 / 2.0 + 0.0 * s);
            if mode.spatial() {
                let from = if to > 1.0 { 1.0 } else { DRAG_LIFT_SCALE };
                let tw = Tween::with(from, to, t::FAST, EASE_OUT);
                if let (Ok(ax), Ok(ay)) = (tw.to_dcomp(dev), tw.to_dcomp(dev)) {
                    let _ = self.stack_scale.SetScaleX(&ax);
                    let _ = self.stack_scale.SetScaleY(&ay);
                }
            } else {
                let _ = self.stack_scale.SetScaleX2(1.0);
                let _ = self.stack_scale.SetScaleY2(1.0);
            }
            let _ = dev.Commit();
        }
    }

    /// Release: clamp to the work area, then glide to a nearby edge when edge
    /// snapping is on (default).
    fn release_drag(&mut self) {
        self.set_lift(1.0);
        let s = self.dpi() / 96.0;
        let r = self.ring_rect();
        let work = self.work_area();
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let mut x = r.left.clamp(work.left, work.right - w);
        let mut y = r.top.clamp(work.top, work.bottom - h);
        if self.settings.edge_snap {
            let near = (SNAP_DIP * s).round() as i32;
            let inset = ((INSET - STACK_PAD) * s).round() as i32;
            if x - work.left < near {
                x = work.left + inset;
            } else if work.right - (x + w) < near {
                x = work.right - inset - w;
            }
            if y - work.top < near {
                y = work.top + inset;
            } else if work.bottom - (y + h) < near {
                y = work.bottom - inset - h;
            }
        }
        let from = POINT {
            x: r.left,
            y: r.top,
        };
        let to = POINT { x, y };
        let mode = self.mode();
        if mode.spatial() && (from.x != to.x || from.y != to.y) {
            self.snap = Some(Snap {
                from,
                to,
                t: Tween::with(0.0, 1.0, t::SNAP, EASE_OUT),
            });
            self.ensure_pump();
        } else {
            self.move_stack(x, y);
            self.after_stack_moved();
        }
    }

    fn after_stack_moved(&mut self) {
        if let Some(p) = self.pinned
            && self.drag.is_none()
        {
            self.show_popup(p);
        }
    }

    // ---------- providers added or removed ----------

    fn stack_size_px(&self, n: usize) -> (i32, i32) {
        let s = self.dpi() / 96.0;
        (
            ((self.ring_size + 2.0 * STACK_PAD) * s).round() as i32,
            ((stack_height(n, self.ring_size) + 2.0 * STACK_PAD) * s).round() as i32,
        )
    }

    fn resize_stack_window(&self, n: usize) {
        let r = self.ring_rect();
        let (w, h) = self.stack_size_px(n);
        // SAFETY: our window.
        unsafe {
            let _ = SetWindowPos(
                self.ring_hwnd,
                None,
                r.left,
                r.top,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// Remaining rings glide to their new slots (compositor offsets).
    fn reflow(&mut self, delay: Duration) {
        let mode = self.mode();
        let s = self.dpi() / 96.0;
        let size = self.ring_size;
        let dev = self.gfx.dcomp.clone();
        for (i, r) in self.rings.iter_mut().enumerate() {
            let y = (ring_origin(i, size).1 * s).round();
            if (y - r.y_px).abs() < 0.5 {
                continue;
            }
            // SAFETY: compositor animation on our visual.
            unsafe {
                if mode.any() {
                    let tw =
                        Tween::with(r.y_px, y, mode.dur(t::LAYOUT), EASE_IN_OUT).delayed(delay);
                    if let Ok(a) = tw.to_dcomp(&dev) {
                        let _ = r.holder.SetOffsetY(&a);
                    }
                } else {
                    let _ = r.holder.SetOffsetY2(y);
                }
            }
            r.y_px = y;
        }
        // SAFETY: commit.
        unsafe {
            let _ = dev.Commit();
        }
    }

    fn remove_provider(&mut self, p: ProviderId) -> Option<ProviderView> {
        let i = self.index(p)?;
        let mode = self.mode();
        self.finish_hide();
        self.set_hover(None);
        self.pinned = match self.pinned {
            Some(q) if q == i => None,
            Some(q) if q > i => Some(q - 1),
            q => q,
        };
        let view = self.providers.remove(i);
        let ring = self.rings.remove(i);
        let dev = self.gfx.dcomp.clone();
        // SAFETY: fade the leaving ring, then drop it at T_LAYOUT_DONE.
        unsafe {
            let fade = Tween::with(1.0, 0.0, mode.dur(t::FAST), EASE_IN);
            if let Ok(a) = fade.to_dcomp(&dev) {
                let _ = ring.effect.SetOpacity(&a);
            }
        }
        self.dying.push(ring.holder);
        self.reflow(mode.dur(t::FAST) / 2);
        let total = mode.dur(t::FAST) + mode.dur(t::LAYOUT);
        // SAFETY: one-shot completion timer.
        unsafe {
            SetTimer(
                Some(self.ring_hwnd),
                T_LAYOUT_DONE,
                total.as_millis() as u32 + 30,
                None,
            );
        }
        self.schedule_expiry();
        self.update_tray();
        Some(view)
    }

    fn finish_reflow(&mut self) {
        kill(self.ring_hwnd, T_LAYOUT_DONE);
        for v in self.dying.drain(..) {
            // SAFETY: removing our own child visual.
            unsafe {
                let _ = self.stack.root.RemoveVisual(&v);
            }
        }
        self.resize_stack_window(self.rings.len());
        // SAFETY: commit.
        unsafe {
            let _ = self.gfx.dcomp.Commit();
        }
    }

    fn add_provider(&mut self, view: ProviderView, at: usize) {
        let mode = self.mode();
        self.finish_reflow();
        self.finish_hide();
        self.set_hover(None);
        let at = at.min(self.providers.len());
        // Grow first so the incoming ring has room; others glide down.
        self.resize_stack_window(self.rings.len() + 1);
        let Some(mut ring) = new_ring_vis(&self.gfx.dcomp, &self.stack.root) else {
            return;
        };
        let s = self.dpi() / 96.0;
        let (x, y) = ring_origin(at, self.ring_size);
        ring.y_px = (y * s).round();
        // SAFETY: initial placement of the new ring.
        unsafe {
            let _ = ring.holder.SetOffsetX2((x * s).round());
            let _ = ring.holder.SetOffsetY2(ring.y_px);
            let _ = ring.scale.SetCenterX2(self.ring_size * s / 2.0);
            let _ = ring.scale.SetCenterY2(self.ring_size * s / 2.0);
            let _ = ring.effect.SetOpacity2(0.0);
        }
        self.place_layers(&ring);
        self.pinned = self.pinned.map(|q| if q >= at { q + 1 } else { q });
        self.providers.insert(at, view);
        self.rings.insert(at, ring);
        self.reflow(Duration::ZERO);
        self.launch(at, mode.dur(t::LAYOUT) / 2);
        self.render_rings();
        self.schedule_expiry();
        self.update_tray();
    }

    // ---------- fullscreen ----------

    /// Fullscreen entry hides immediately and cancels all visual work; exit
    /// fades back in at the current values without replaying the launch.
    fn set_fullscreen(&mut self, on: bool) {
        if on == self.hidden_fullscreen {
            return;
        }
        self.hidden_fullscreen = on;
        if on {
            self.close_menu();
            self.set_hover(None);
            self.finish_hide();
            self.stop_all_motion();
            // SAFETY: our window.
            unsafe {
                let _ = ShowWindow(self.ring_hwnd, SW_HIDE);
            }
        } else if !self.manual_hidden {
            self.show_stack();
        }
        self.schedule_refresh();
    }

    /// Show / hide from the tray icon (left-click) or its menu.
    fn set_widget_visible(&mut self, visible: bool) {
        if visible != self.manual_hidden {
            return;
        }
        self.manual_hidden = !visible;
        if visible {
            if !self.hidden_fullscreen {
                self.show_stack();
            }
        } else {
            self.set_hover(None);
            self.finish_hide();
            // SAFETY: our window.
            unsafe {
                let _ = ShowWindow(self.ring_hwnd, SW_HIDE);
            }
        }
    }

    /// Fade the stack back in at the current values (never replays the launch).
    fn show_stack(&mut self) {
        {
            let mode = self.mode();
            let dev = &self.gfx.dcomp;
            // SAFETY: fade-in animation + show without activation.
            unsafe {
                if mode.any() {
                    let fade = Tween::with(0.0, 1.0, mode.dur(t::FAST), EASE_OUT);
                    if let Ok(a) = fade.to_dcomp(dev) {
                        let _ = self.stack_effect.SetOpacity(&a);
                    }
                } else {
                    let _ = self.stack_effect.SetOpacity2(1.0);
                }
                let _ = dev.Commit();
                let _ = ShowWindow(self.ring_hwnd, SW_SHOWNOACTIVATE);
            }
            // Markers resume at the current time without any sweep.
            self.tick_marks_with(false);
            self.schedule_minute();
            if let Some(p) = self.pinned {
                self.show_popup(p);
            }
        }
    }

    /// Tray glyph: outer = Claude five hours, inner = Codex five hours (used).
    fn update_tray(&mut self) {
        let five = |p: ProviderId| self.index(p).and_then(|i| self.targets(i)[0]);
        let mut lines: Vec<String> = Vec::new();
        for v in &self.providers {
            let p = v.provider;
            let Some(o) = v.observation() else {
                lines.push(format!("{}: no reading", p.name()));
                continue;
            };
            let pct = |k: WindowKind| o.window(&k).map(|w| model::pct(w.used_percent));
            let line = match (pct(WindowKind::FiveHour), pct(WindowKind::Weekly)) {
                // Gemini reports a weekly limit only: no "5 h –" filler.
                (None, Some(w)) if p == ProviderId::Gemini => {
                    format!("{}: week {w} used", p.name())
                }
                (f, w) => format!(
                    "{}: 5 h {} · week {} used",
                    p.name(),
                    f.unwrap_or_else(|| "–".into()),
                    w.unwrap_or_else(|| "–".into())
                ),
            };
            lines.push(line);
        }
        let tip = tray_tip(self.live, &lines);
        let (o, i) = (five(ProviderId::Claude), five(ProviderId::Codex));
        self.tray.update(o, i, &tip);
    }

    // ---------- motion demo (simulated data only) ----------

    fn demo_bump(&mut self, p: ProviderId, f: impl Fn(f64) -> f64) {
        let Some(i) = self.index(p) else { return };
        let Some(mut o) = self.providers[i].observation().cloned() else {
            return;
        };
        let now = self.now();
        for w in o.windows.iter_mut() {
            if w.kind == WindowKind::FiveHour {
                w.used_percent = f(w.used_percent).clamp(0.0, 100.0);
            }
        }
        o.observed_at = Some(now);
        o.received_at = now;
        self.accept(p, Feed::Ready(o));
    }

    fn demo_queue(&mut self, after: Duration, step: DemoStep) {
        if let Some(d) = self.demo.as_mut() {
            d.queue.push_back((Instant::now() + after, step));
        }
        self.arm_demo();
    }

    fn arm_demo(&self) {
        let Some(next) = self
            .demo
            .as_ref()
            .and_then(|d| d.queue.iter().map(|q| q.0).min())
        else {
            kill(self.ring_hwnd, T_DEMO);
            return;
        };
        let ms = next
            .saturating_duration_since(Instant::now())
            .as_millis()
            .max(10) as u32;
        // SAFETY: timer on our window.
        unsafe {
            SetTimer(Some(self.ring_hwnd), T_DEMO, ms, None);
        }
    }

    fn demo_tick(&mut self) {
        kill(self.ring_hwnd, T_DEMO);
        let now = Instant::now();
        let due: Vec<DemoStep> = match self.demo.as_mut() {
            Some(d) => {
                let (due, rest): (Vec<_>, Vec<_>) =
                    d.queue.drain(..).partition(|(at, _)| *at <= now);
                d.queue = rest.into();
                due.into_iter().map(|(_, s)| s).collect()
            }
            None => Vec::new(),
        };
        for step in due {
            match step {
                DemoStep::Bump(p, delta) => self.demo_bump(p, |u| u + delta),
                DemoStep::Restore => self.set_fullscreen(false),
                DemoStep::Refresh(p) => self.refresh_ring(p),
            }
        }
        self.arm_demo();
    }

    fn run_scenario(&mut self, sc: Scenario) {
        if self.demo.is_none() {
            return;
        }
        if let Some(d) = self.demo.as_mut() {
            d.last = Some(sc);
        }
        let now = self.now();
        match sc {
            Scenario::Launch => {
                self.finish_hide();
                self.launch_all();
                self.render_rings();
            }
            Scenario::SmallUpdate => {
                self.demo_bump(ProviderId::Codex, |u| if u > 94.0 { 20.0 } else { u + 3.0 })
            }
            Scenario::LargeUpdate => self.demo_bump(ProviderId::Codex, |u| {
                if u >= 60.0 { u - 45.0 } else { u + 35.0 }
            }),
            Scenario::Burst => {
                self.demo_bump(
                    ProviderId::Codex,
                    |u| if u > 70.0 { 30.0 } else { u + 12.0 },
                );
                self.demo_queue(
                    Duration::from_millis(120),
                    DemoStep::Bump(ProviderId::Codex, -8.0),
                );
                self.demo_queue(
                    Duration::from_millis(240),
                    DemoStep::Bump(ProviderId::Codex, 15.0),
                );
            }
            Scenario::ConfirmedReset => {
                let Some(i) = self.index(ProviderId::Claude) else {
                    return;
                };
                let Some(mut o) = self.providers[i].observation().cloned() else {
                    return;
                };
                for w in o.windows.iter_mut() {
                    if w.kind == WindowKind::FiveHour {
                        w.used_percent = 4.0;
                        w.resets_at = Some(now.plus(Millis(5 * 3_600_000)));
                    }
                }
                o.observed_at = Some(now);
                o.received_at = now;
                self.accept(ProviderId::Claude, Feed::Ready(o));
            }
            Scenario::ExpectedReset => {
                // The reset time passes with no new reading: nothing moves.
                let Some(i) = self.index(ProviderId::Claude) else {
                    return;
                };
                if let Feed::Ready(o) = &mut self.providers[i].feed {
                    for w in o.windows.iter_mut() {
                        if w.kind == WindowKind::FiveHour {
                            w.resets_at = Some(now.minus(Millis(60_000)));
                        }
                    }
                }
                self.render_rings();
                if let (PopState::Shown, Some(p)) = (self.popup.state, self.popup.provider) {
                    self.show_popup(p);
                }
            }
            Scenario::Warning => {
                let at = self.settings.warn_at;
                self.demo_bump(ProviderId::Codex, |u| if u >= at { 70.0 } else { 93.0 })
            }
            Scenario::RemoveAdd => {
                if self.index(ProviderId::Claude).is_some() {
                    let v = self.remove_provider(ProviderId::Claude);
                    if let Some(d) = self.demo.as_mut() {
                        d.removed = v;
                    }
                } else if let Some(v) = self.demo.as_mut().and_then(|d| d.removed.take()) {
                    self.add_provider(v, 0);
                }
            }
            Scenario::Theme => {
                let next = match self.theme.kind {
                    ThemeKind::Light => ThemeKind::Dark,
                    ThemeKind::Dark => ThemeKind::Glass,
                    ThemeKind::Glass => ThemeKind::Light,
                };
                self.set_theme(next);
            }
            Scenario::Fullscreen => {
                self.set_fullscreen(true);
                self.demo_queue(Duration::from_millis(1500), DemoStep::Restore);
            }
            // Arcs from zero and markers from 12 o'clock, this ring only.
            Scenario::RefreshOne => self.refresh_ring(ProviderId::Codex),
            // Clicks during a sweep let it finish; a reading mid-sweep retargets it.
            Scenario::RapidRefresh => {
                self.refresh_ring(ProviderId::Codex);
                self.demo_queue(
                    Duration::from_millis(150),
                    DemoStep::Refresh(ProviderId::Codex),
                );
                self.demo_queue(
                    Duration::from_millis(250),
                    DemoStep::Bump(ProviderId::Codex, -10.0),
                );
                self.demo_queue(
                    Duration::from_millis(320),
                    DemoStep::Refresh(ProviderId::Codex),
                );
            }
            Scenario::MarkerCycle => {
                let st = &self.settings;
                let next = if !st.show_markers {
                    st.marker_style
                } else {
                    let all = MarkerStyle::ALL;
                    let k = all.iter().position(|m| *m == st.marker_style).unwrap_or(0);
                    all[(k + 1) % all.len()]
                };
                self.set_markers(true, next);
            }
            // Simulates 40 minutes passing: every cycle started 40 min earlier.
            // Five-hour markers glide; weekly ones move about 1.4° in one redraw.
            Scenario::TimePasses => {
                for v in self.providers.iter_mut() {
                    if let Feed::Ready(o) = &mut v.feed {
                        for w in o.windows.iter_mut() {
                            w.resets_at = w.resets_at.map(|t| t.minus(Millis(40 * 60_000)));
                        }
                    }
                }
                self.tick_marks();
                self.refresh_open_popup();
                self.schedule_expiry();
            }
        }
    }

    fn demo_stop(&mut self) {
        if let Some(d) = self.demo.as_mut() {
            d.queue.clear();
        }
        kill(self.ring_hwnd, T_DEMO);
        if self.hidden_fullscreen {
            self.set_fullscreen(false);
        }
        self.finish_reflow();
        self.cleanup_ghosts();
        self.stop_all_motion();
    }

    // ---------- process info ----------

    fn memory(&self) -> (f64, f64) {
        let mut c = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        // SAFETY: query of our own process into a sized struct.
        unsafe {
            let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut _, c.cb);
        }
        (
            c.WorkingSetSize as f64 / 1_048_576.0,
            c.PrivateUsage as f64 / 1_048_576.0,
        )
    }

    fn memory_line(&self) -> String {
        let (ws, private) = self.memory();
        format!(
            "This process: {ws:.1} MB working set · {private:.1} MB private · up {}",
            model::short_span(aum_domain::Millis(self.started.elapsed().as_millis() as i64))
        )
    }

    // ---------- menu ----------

    fn item(icon: char, label: impl Into<String>, action: Action, enabled: bool) -> Row {
        Row::Item {
            icon,
            label: label.into(),
            action,
            enabled,
            toggle: None,
            danger: false,
        }
    }

    fn toggle(icon: char, label: &str, action: Action, on: bool) -> Row {
        Row::Item {
            icon,
            label: label.into(),
            action,
            enabled: true,
            toggle: Some(on),
            danger: false,
        }
    }

    fn menu_rows(&self) -> Vec<Row> {
        match self.menu.page {
            Page::Main => self.main_rows(),
            Page::Settings => self.settings_rows(),
            Page::Demo => self.demo_rows(),
            Page::Ring(p) => self.ring_rows(p),
        }
    }

    /// Right-click quick menu for one ring: refresh just that provider.
    fn ring_rows(&self, p: ProviderId) -> Vec<Row> {
        let busy = match p {
            ProviderId::Claude => self.claude_busy,
            ProviderId::Codex => self.codex_busy.load(Ordering::SeqCst),
            ProviderId::Gemini => self.gemini_busy.load(Ordering::SeqCst),
        };
        let name = p.name();
        let mut rows = vec![Self::item(
            '\u{E72C}',
            if busy {
                format!("Refreshing {name}…")
            } else {
                format!("Refresh {name}")
            },
            Action::RefreshRing(p),
            !busy,
        )];
        let (every, _) = self.interval_of(p);
        let note = if !self.live {
            "Demo data: replays the reveal only".to_string()
        } else if p == ProviderId::Claude && !self.claude_note.is_empty() {
            self.claude_note.clone()
        } else {
            format!("Auto refresh {}", every_label(every))
        };
        rows.push(Row::Note(note));
        rows
    }

    fn main_rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if self.live {
            let busy = self.codex_busy.load(Ordering::SeqCst);
            rows.push(Self::item(
                '\u{E72C}',
                if busy {
                    "Refreshing Codex…"
                } else {
                    "Refresh Codex"
                },
                Action::RefreshCodex,
                !busy,
            ));
            rows.push(Self::item(
                '\u{E72C}',
                if self.claude_busy {
                    "Refreshing Claude…"
                } else {
                    "Refresh Claude"
                },
                Action::RefreshClaude,
                !self.claude_busy,
            ));
            rows.push(Row::Note(self.claude_note.clone()));
            if self.index(ProviderId::Gemini).is_some() {
                let busy = self.gemini_busy.load(Ordering::SeqCst);
                rows.push(Self::item(
                    '\u{E72C}',
                    if busy {
                        "Refreshing Gemini…"
                    } else {
                        "Refresh Gemini"
                    },
                    Action::RefreshGemini,
                    !busy,
                ));
            }
            if self.refresh_paused() {
                rows.push(Row::Note("Scheduled refresh paused".into()));
            }
        } else if self.demo.is_none() {
            rows.push(Self::item(
                '\u{E72C}',
                "Simulate a new reading",
                Action::Simulate,
                true,
            ));
        }
        if !rows.is_empty() {
            rows.push(Row::Separator);
        }
        if self.demo.is_some() {
            rows.push(Self::item(
                '\u{E768}',
                "Motion demo  ›",
                Action::Page(Page::Demo),
                true,
            ));
        }
        rows.push(Self::item(
            if self.manual_hidden {
                '\u{E7B3}'
            } else {
                '\u{ED1A}'
            },
            if self.manual_hidden {
                "Show widget"
            } else {
                "Hide widget"
            },
            Action::ToggleWidget,
            true,
        ));
        rows.push(Self::item(
            '\u{E713}',
            "Settings  ›",
            Action::Page(Page::Settings),
            true,
        ));
        rows.push(Row::Separator);
        let (ws, private) = self.memory();
        rows.push(Row::Note(format!(
            "Memory {private:.1} MB private · {ws:.1} MB in use"
        )));
        rows.push(Row::Separator);
        rows.push(Row::Item {
            icon: '\u{E7E8}',
            label: "Quit AI Usage Monitor".into(),
            action: Action::Quit,
            enabled: true,
            toggle: None,
            danger: true,
        });
        rows
    }

    fn settings_rows(&self) -> Vec<Row> {
        let st = &self.settings;
        let mut rows = vec![
            Self::item('\u{E72B}', "Back", Action::Page(Page::Main), true),
            Row::Label("Widget size".into()),
            Row::Segmented {
                options: SIZES
                    .into_iter()
                    .map(|n| (n.to_string(), Action::Size(n), self.ring_size == n as f32))
                    .collect(),
            },
            Row::Label("Appearance".into()),
        ];
        let k = self.theme.kind;
        rows.push(Row::Segmented {
            options: [
                ("Light", ThemeKind::Light),
                ("Dark", ThemeKind::Dark),
                ("Glass", ThemeKind::Glass),
            ]
            .into_iter()
            .map(|(l, t)| (l.to_string(), Action::Theme(t), k == t))
            .collect(),
        });
        if k == ThemeKind::Glass && !self.popup.glass_ok {
            rows.push(Row::Note("Glass unavailable here · tinted fallback".into()));
        }
        rows.push(Self::toggle(
            '\u{E916}',
            "Show elapsed-time markers",
            Action::ToggleMarkers,
            st.show_markers,
        ));
        rows.push(Row::Markers {
            options: MarkerStyle::ALL
                .into_iter()
                .map(|m| (m, Action::Marker(m), st.marker_style == m))
                .collect(),
            enabled: st.show_markers,
        });
        rows.push(Row::Label("Motion".into()));
        rows.push(Row::Segmented {
            options: [
                ("Full", MotionMode::Full),
                ("Reduced", MotionMode::Reduced),
                ("None", MotionMode::None),
            ]
            .into_iter()
            .map(|(l, m)| (l.to_string(), Action::Motion(m), st.motion == m))
            .collect(),
        });
        rows.push(Self::toggle(
            '\u{E7F4}',
            "Follow Windows animations",
            Action::ToggleFollowWindows,
            st.follow_windows,
        ));
        if st.low_resource {
            rows.push(Row::Note("Low Resource Mode · motion off".into()));
        } else if self.settings.follow_windows && !system_animations_enabled() {
            rows.push(Row::Note(
                if self.demo.as_ref().is_some_and(|d| d.override_system) {
                    "Windows animations off · demo overrides"
                } else {
                    "Windows animations are off · motion off"
                }
                .into(),
            ));
        }
        rows.push(Row::Label(format!(
            "Usage warning at {}% used",
            st.warn_at as u32
        )));
        rows.push(Row::Segmented {
            options: WarnStyle::ALL
                .into_iter()
                .map(|w| (w.label().to_string(), Action::Warn(w), st.warn_style == w))
                .collect(),
        });
        rows.extend(self.interval_rows(ProviderId::Claude));
        rows.extend(self.interval_rows(ProviderId::Codex));
        if self.index(ProviderId::Gemini).is_some() {
            rows.extend(self.interval_rows(ProviderId::Gemini));
        }
        rows.push(Row::Separator);
        rows.push(Self::toggle(
            '\u{E8A7}',
            "Snap to screen edges",
            Action::ToggleSnap,
            st.edge_snap,
        ));
        rows.push(Self::toggle(
            '\u{EC48}',
            "Low Resource Mode",
            Action::ToggleLowResource,
            st.low_resource,
        ));
        rows
    }

    /// "1 | 5 | 10 | 15 | Custom | Manual" (minutes), a typed-minutes field when
    /// Custom is selected, and a red warning for Claude below 5 minutes.
    fn interval_rows(&self, p: ProviderId) -> Vec<Row> {
        let (current, custom) = self.interval_of(p);
        let every = |i: Interval| match p {
            ProviderId::Claude => Action::ClaudeEvery(i),
            ProviderId::Codex => Action::CodexEvery(i),
            ProviderId::Gemini => Action::GeminiEvery(i),
        };
        let mut options: Vec<(String, Action, bool)> = PRESETS
            .into_iter()
            .map(|m| {
                let i = Interval::Minutes(m);
                (m.to_string(), every(i), current == i)
            })
            .collect();
        options.push(("Custom".into(), Action::Custom(p), current.is_custom()));
        options.push((
            "Manual".into(),
            every(Interval::Manual),
            current == Interval::Manual,
        ));
        let title = match p {
            ProviderId::Claude => "Claude refresh, minutes (/usage)",
            ProviderId::Codex => "Codex refresh, minutes",
            ProviderId::Gemini => "Gemini refresh, minutes",
        };
        let mut rows = vec![Row::Label(title.into()), Row::Segmented { options }];
        if current.is_custom() {
            let editing = self.menu_edit.as_ref().filter(|(q, _)| *q == p);
            rows.push(Row::Stepper {
                label: "Every".into(),
                value: editing.map_or(custom.to_string(), |(_, t)| t.clone()),
                editing: editing.is_some(),
                actions: [Action::Step(p, -1), Action::Edit(p), Action::Step(p, 1)],
            });
        }
        let warning = match p {
            ProviderId::Claude => settings::claude_interval_warning(current),
            ProviderId::Gemini => settings::gemini_interval_warning(current),
            ProviderId::Codex => None,
        };
        if let Some(lines) = warning {
            rows.extend(lines.map(|l| Row::Warn(l.into())));
        }
        rows
    }

    fn interval_of(&self, p: ProviderId) -> (Interval, u32) {
        match p {
            ProviderId::Claude => (self.settings.claude_interval, self.settings.claude_custom),
            ProviderId::Codex => (self.settings.codex_interval, self.settings.codex_custom),
            ProviderId::Gemini => (self.settings.gemini_interval, self.settings.gemini_custom),
        }
    }

    fn set_interval(&mut self, p: ProviderId, i: Interval) {
        match p {
            ProviderId::Claude => {
                self.settings.claude_interval = i;
                self.claude_note = format!("Claude · /usage {}", every_label(i));
            }
            ProviderId::Codex => self.settings.codex_interval = i,
            ProviderId::Gemini => self.settings.gemini_interval = i,
        }
        self.save_settings();
        self.schedule_refresh();
        self.refresh_open_popup();
    }

    /// Typed or stepped minutes: remembered as the custom value and applied.
    fn set_custom(&mut self, p: ProviderId, minutes: u32) {
        let m = clamp_minutes(minutes);
        match p {
            ProviderId::Claude => self.settings.claude_custom = m,
            ProviderId::Codex => self.settings.codex_custom = m,
            ProviderId::Gemini => self.settings.gemini_custom = m,
        }
        self.set_interval(p, Interval::Minutes(m));
    }

    /// Ends typing: a valid number is applied, an empty field changes nothing.
    fn commit_edit(&mut self) {
        if let Some((p, text)) = self.menu_edit.take()
            && let Ok(m) = text.parse::<u32>()
        {
            self.set_custom(p, m);
        }
    }

    fn demo_rows(&self) -> Vec<Row> {
        let last = self.demo.as_ref().and_then(|d| d.last);
        let mut rows = vec![
            Self::item('\u{E72B}', "Back", Action::Page(Page::Main), true),
            Row::Label("Scenarios · simulated data only".into()),
        ];
        for sc in Scenario::ALL {
            rows.push(Self::item('\u{E768}', sc.label(), Action::Demo(sc), true));
        }
        rows.push(Row::Separator);
        rows.push(Self::item(
            '\u{E8EE}',
            match last {
                Some(sc) => format!("Replay · {}", sc.label()),
                None => "Replay last scenario".into(),
            },
            Action::DemoReplay,
            last.is_some(),
        ));
        rows.push(Self::item(
            '\u{E71A}',
            "Stop all motion",
            Action::DemoStop,
            true,
        ));
        rows.push(Self::toggle(
            '\u{E7B3}',
            "Override Windows setting",
            Action::ToggleDemoOverride,
            self.demo.as_ref().is_some_and(|d| d.override_system),
        ));
        if !system_animations_enabled() {
            rows.push(Row::Note("Windows animation effects are off here".into()));
        }
        rows.push(Row::Note("Hover, click, drag and switch by hand".into()));
        rows
    }

    fn render_menu(&mut self) {
        let dpi = self.dpi();
        let s = dpi / 96.0;
        let (w_px, h_px) = self.menu.size_px;
        let theme = self.theme;
        let Ok(surf) = self.gfx.surface(w_px as u32, h_px as u32) else {
            return;
        };
        let (rows, hover) = (&self.menu.rows, self.menu.hover);
        let gfx = &self.gfx;
        let (wd, hd) = (w_px as f32 / s, h_px as f32 / s);
        let _ = gfx.draw(&surf, dpi, |dc| {
            menu::draw(&Painter { dc, gfx }, &theme, rows, hover, wd, hd)
        });
        // SAFETY: visual update + commit.
        unsafe {
            let _ = self.menu.comp.root.SetContent(&surf);
            let _ = self.gfx.dcomp.Commit();
        }
    }

    /// Size and place the menu at its anchor, opening toward the screen interior.
    fn place_menu(&mut self) -> (i32, i32, f32, f32) {
        let s = self.dpi() / 96.0;
        let m = paint::shadow_margin(&self.theme);
        self.menu.rows = self.menu_rows();
        let w_px = ((menu::width(self.menu.page) + 2.0 * m) * s).round() as i32;
        let h_px = ((menu::height(&self.menu.rows) + 2.0 * m) * s).round() as i32;
        self.menu.size_px = (w_px, h_px);
        let work = self.work_area();
        let mpx = (m * s).round() as i32;
        // A ring's quick menu opens where that ring's details open: beside the
        // ring, top-aligned, on the same side, growing from the ring corner.
        if let Page::Ring(p) = self.menu.page
            && let Some(i) = self.index(p)
        {
            let (r, flipped) = self.popup_target(i, h_px);
            // Same outer edge as the details panel: its ring-side edge.
            let x = if flipped { r.left } else { r.right - w_px };
            let cx = if flipped { mpx } else { w_px - mpx } as f32;
            return (x, r.top, cx, mpx as f32);
        }
        let pt = self.menu.anchor;
        let mut x = pt.x - mpx;
        let mut y = pt.y - mpx;
        let (mut cx, mut cy) = (mpx as f32, mpx as f32);
        if x + w_px - mpx > work.right {
            x = pt.x - w_px + mpx;
            cx = (w_px - mpx) as f32;
        }
        if y + h_px - mpx > work.bottom {
            y = pt.y - h_px + mpx;
            cy = (h_px - mpx) as f32;
        }
        y = y.clamp(
            work.top - mpx,
            (work.bottom - h_px + mpx).max(work.top - mpx),
        );
        (x, y, cx, cy)
    }

    fn open_menu(&mut self, page: Page) {
        kill(self.ring_hwnd, T_INTENT);
        self.commit_edit();
        self.menu.page = page;
        self.menu.hover = None;
        let mut pt = POINT::default();
        // SAFETY: cursor query.
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        self.menu.anchor = pt;
        let (x, y, cx, cy) = self.place_menu();
        let (w_px, h_px) = self.menu.size_px;
        self.render_menu();
        let mode = self.mode();
        // SAFETY: show and activate our own menu window (keyboard + outside-click close).
        unsafe {
            let dev = &self.gfx.dcomp;
            let _ = self.menu.scale.SetCenterX2(cx);
            let _ = self.menu.scale.SetCenterY2(cy);
            if mode.any() {
                let dur = mode.dur(t::FAST);
                let fade = Tween::with(0.0, 1.0, dur, EASE_OUT);
                let from = if mode.spatial() { 0.96 } else { 1.0 };
                let zoom = Tween::with(from, 1.0, dur, EASE_OUT);
                if let (Ok(o), Ok(zx), Ok(zy)) =
                    (fade.to_dcomp(dev), zoom.to_dcomp(dev), zoom.to_dcomp(dev))
                {
                    let _ = self.menu.effect.SetOpacity(&o);
                    let _ = self.menu.scale.SetScaleX(&zx);
                    let _ = self.menu.scale.SetScaleY(&zy);
                }
            } else {
                let _ = self.menu.effect.SetOpacity2(1.0);
                let _ = self.menu.scale.SetScaleX2(1.0);
                let _ = self.menu.scale.SetScaleY2(1.0);
            }
            let _ = dev.Commit();
            let _ = SetWindowPos(
                self.menu.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                w_px,
                h_px,
                SWP_SHOWWINDOW,
            );
            let _ = SetForegroundWindow(self.menu.hwnd);
        }
        self.menu.visible = true;
    }

    /// Re-lay out the open menu in place (page change or setting change).
    fn refresh_menu(&mut self) {
        if !self.menu.visible {
            return;
        }
        let old = self.menu.size_px;
        let (x, y, _, _) = self.place_menu();
        let (w_px, h_px) = self.menu.size_px;
        if old != self.menu.size_px {
            self.menu.hover = None;
            // SAFETY: our window.
            unsafe {
                let _ = SetWindowPos(
                    self.menu.hwnd,
                    Some(HWND_TOPMOST),
                    x,
                    y,
                    w_px,
                    h_px,
                    SWP_NOACTIVATE,
                );
            }
        }
        self.render_menu();
    }

    fn close_menu(&mut self) {
        if !self.menu.visible {
            return;
        }
        self.commit_edit();
        self.menu.visible = false;
        // SAFETY: our window.
        unsafe {
            let _ = ShowWindow(self.menu.hwnd, SW_HIDE);
        }
        if !self.over_popup && self.hover.is_none() {
            self.arm_grace();
        }
    }

    fn invoke_menu(&mut self, act: Action) {
        // Any other control ends typing (and applies a valid number).
        if !matches!(act, Action::Edit(_) | Action::Custom(_)) {
            self.commit_edit();
        }
        if act.keeps_menu() {
            self.perform(act);
            self.refresh_menu();
        } else {
            self.close_menu();
            self.perform(act);
        }
    }

    fn refresh_open_popup(&mut self) {
        if let (PopState::Shown, Some(i)) = (self.popup.state, self.popup.provider) {
            self.show_popup(i);
        }
    }

    fn perform(&mut self, a: Action) {
        match a {
            Action::Quit => {
                // SAFETY: destroying our windows ends the message loop.
                unsafe {
                    let _ = DestroyWindow(self.menu.hwnd);
                    let _ = DestroyWindow(self.popup.hwnd);
                    let _ = DestroyWindow(self.ring_hwnd);
                }
            }
            Action::RefreshClaude => self.refresh_claude(),
            Action::RefreshCodex => self.refresh_codex_now(),
            Action::RefreshGemini => self.refresh_gemini_now(),
            Action::RefreshRing(p) => self.refresh_ring(p),
            Action::Size(n) => self.resize_stack(n),
            Action::Theme(k) => {
                if k != self.theme.kind {
                    self.set_theme(k);
                }
            }
            Action::Page(p) => self.menu.page = p,
            Action::Motion(m) => {
                self.settings.motion = m;
                self.save_settings();
            }
            Action::Warn(w) => {
                self.settings.warn_style = w;
                self.save_settings();
                self.render_rings();
                self.refresh_open_popup();
            }
            Action::ClaudeEvery(i) => self.set_interval(ProviderId::Claude, i),
            Action::CodexEvery(i) => self.set_interval(ProviderId::Codex, i),
            Action::GeminiEvery(i) => self.set_interval(ProviderId::Gemini, i),
            Action::Custom(p) => {
                let (_, custom) = self.interval_of(p);
                self.set_custom(p, custom);
                // Ready to type right away.
                self.menu_edit = Some((p, String::new()));
            }
            Action::Step(p, d) => {
                let (current, custom) = self.interval_of(p);
                let base = match current {
                    Interval::Minutes(m) => m,
                    Interval::Manual => custom,
                };
                self.set_custom(p, (base as i64 + d as i64).max(1) as u32);
            }
            Action::Edit(p) => self.menu_edit = Some((p, String::new())),
            Action::ToggleSnap => {
                self.settings.edge_snap = !self.settings.edge_snap;
                self.save_settings();
            }
            Action::ToggleMarkers => {
                self.set_markers(!self.settings.show_markers, self.settings.marker_style)
            }
            Action::Marker(m) => self.set_markers(true, m),
            Action::ToggleFollowWindows => {
                self.settings.follow_windows = !self.settings.follow_windows;
                self.save_settings();
            }
            Action::ToggleLowResource => {
                self.settings.low_resource = !self.settings.low_resource;
                self.save_settings();
                if self.settings.low_resource {
                    self.stop_all_motion();
                }
                self.schedule_refresh();
            }
            Action::Demo(sc) => self.run_scenario(sc),
            Action::DemoReplay => {
                if let Some(sc) = self.demo.as_ref().and_then(|d| d.last) {
                    self.run_scenario(sc);
                }
            }
            Action::DemoStop => self.demo_stop(),
            Action::ToggleWidget => self.set_widget_visible(self.manual_hidden),
            Action::ToggleDemoOverride => {
                if let Some(d) = self.demo.as_mut() {
                    d.override_system = !d.override_system;
                }
            }
            Action::Simulate => {
                self.demo_bump(
                    ProviderId::Codex,
                    |u| if u >= 93.0 { 12.0 } else { u + 7.0 },
                )
            }
        }
    }
}

// ---------------- window procedures ----------------

fn track_leave(hwnd: HWND) {
    let mut t = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    // SAFETY: local struct.
    unsafe {
        let _ = TrackMouseEvent(&mut t);
    }
}

fn lparam_pt(l: LPARAM) -> POINT {
    POINT {
        x: (l.0 & 0xFFFF) as i16 as i32,
        y: ((l.0 >> 16) & 0xFFFF) as i16 as i32,
    }
}

fn kill(hwnd: HWND, id: usize) {
    // SAFETY: timer on our window.
    unsafe {
        let _ = KillTimer(Some(hwnd), id);
    }
}

extern "system" fn ring_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            with_app(|a| {
                track_leave(hwnd);
                a.cancel_grace();
                if let Some(d) = a.drag.as_mut() {
                    let mut sp = POINT::default();
                    // SAFETY: cursor and metrics queries.
                    let (cx, cy) = unsafe {
                        let _ = GetCursorPos(&mut sp);
                        (GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG))
                    };
                    let mut started = false;
                    if !d.active && ((sp.x - d.start.x).abs() > cx || (sp.y - d.start.y).abs() > cy)
                    {
                        d.active = true;
                        started = true;
                    }
                    if d.active {
                        let (nx, ny) =
                            (d.origin.x + sp.x - d.start.x, d.origin.y + sp.y - d.start.y);
                        if started {
                            // Drag suppresses hover; details hide; the stack lifts.
                            a.snap = None;
                            a.set_hover(None);
                            if a.popup.state != PopState::Hidden {
                                a.finish_hide();
                            }
                            a.set_lift(DRAG_LIFT_SCALE);
                        }
                        // Follow the pointer directly: no trailing or inertia.
                        a.move_stack(nx, ny);
                        return;
                    }
                }
                let idx = a.hit(lparam_pt(lp));
                if idx != a.hover {
                    a.set_hover(idx);
                    if idx.is_none() {
                        a.arm_grace();
                    }
                }
            });
        }
        WM_MOUSELEAVE => {
            with_app(|a| {
                if a.drag.is_none() {
                    a.set_hover(None);
                    a.arm_grace();
                }
            });
        }
        WM_LBUTTONDOWN => {
            with_app(|a| {
                // A press cancels a pending hover intent and closes an open menu.
                kill(a.ring_hwnd, T_INTENT);
                let dismissed = a.menu.visible;
                a.close_menu();
                let mut sp = POINT::default();
                // SAFETY: capture for press/drag/click disambiguation.
                unsafe {
                    let _ = GetCursorPos(&mut sp);
                    SetCapture(hwnd);
                }
                let r = a.ring_rect();
                a.drag = Some(Drag {
                    index: a.hit(lparam_pt(lp)),
                    start: sp,
                    origin: POINT {
                        x: r.left,
                        y: r.top,
                    },
                    active: false,
                    dismissed,
                });
            });
        }
        WM_LBUTTONUP => {
            with_app(|a| {
                let d = a.drag.take();
                // SAFETY: release our capture.
                unsafe {
                    let _ = ReleaseCapture();
                }
                let Some(d) = d else { return };
                if d.active {
                    a.release_drag();
                } else if let Some(i) = d.index
                    && !d.dismissed
                    && a.hit(lparam_pt(lp)) == Some(i)
                {
                    a.toggle_pin(i);
                }
            });
        }
        WM_CAPTURECHANGED => {
            with_app(|a| {
                // Capture loss cancels an unfinished drag.
                if let Some(d) = a.drag.take()
                    && d.active
                {
                    a.set_lift(1.0);
                    a.move_stack(d.origin.x, d.origin.y);
                }
            });
        }
        WM_RBUTTONDOWN => {
            with_app(|a| {
                // Right-click while a menu is open only closes it.
                a.r_dismissed = a.menu.visible;
                a.close_menu();
            });
            return LRESULT(0);
        }
        WM_RBUTTONUP => {
            with_app(|a| {
                if !std::mem::take(&mut a.r_dismissed)
                    && a.drag.is_none()
                    && let Some(i) = a.hit(lparam_pt(lp))
                {
                    a.ring_menu(i);
                }
            });
            return LRESULT(0);
        }
        WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => {
            with_app(|a| a.escape());
        }
        WM_TIMER => {
            with_app(|a| match wp.0 {
                T_CLAUDE => a.refresh_claude(),
                T_CODEX => a.refresh_codex_now(),
                T_GEMINI => a.refresh_gemini_now(),
                T_INTENT => a.on_intent(),
                T_DISMISS => {
                    a.cancel_grace();
                    a.on_grace_expired();
                }
                T_HIDE_DONE => a.finish_hide(),
                T_MINUTE => a.on_minute(),
                T_EXPIRY => {
                    a.render_rings();
                    a.refresh_open_popup();
                    a.schedule_expiry();
                    a.schedule_minute();
                }
                T_LAYOUT_DONE => a.finish_reflow(),
                T_GHOSTS => a.cleanup_ghosts(),
                T_DEMO => a.demo_tick(),
                _ => {}
            });
        }
        WM_CLAUDE_OK | WM_CLAUDE_FAILED | WM_CLAUDE_UNCHANGED => {
            with_app(|a| {
                a.claude_busy = false;
                let every = every_label(a.settings.claude_interval);
                a.claude_note = match msg {
                    WM_CLAUDE_OK => format!("Claude updated · {every}"),
                    WM_CLAUDE_UNCHANGED => format!("No newer Claude data · {every}"),
                    _ => format!("Claude check failed · {every}"),
                };
                a.refresh_menu();
            });
        }
        WM_APP_DATA => {
            with_app(|a| {
                let items = std::mem::take(&mut *a.mailbox.lock().unwrap());
                for (p, f) in coalesce(items) {
                    a.accept(p, f);
                }
            });
        }
        WM_APP_FRAME => {
            with_app(|a| a.on_frame());
        }
        WM_DPICHANGED => {
            with_app(|a| {
                // SAFETY: lParam points to the suggested rect for this message.
                unsafe {
                    let r = &*(lp.0 as *const RECT);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                // Cached layers are re-rendered once at the new DPI (key mismatch).
                a.layout_rings();
                a.render_rings();
                if a.popup.state != PopState::Hidden {
                    a.finish_hide();
                }
            });
        }
        WM_SETTINGCHANGE => {
            with_app(|a| {
                // Only a real light/dark change re-themes (and crossfades).
                let k = a.theme.kind;
                if Theme::new(k, system_dark()).dark != a.theme.dark {
                    a.set_theme(k);
                }
            });
        }
        WM_APP_TRAY => {
            // Legacy callback: lParam carries the mouse message.
            match lp.0 as u32 {
                WM_LBUTTONUP => {
                    with_app(|a| a.set_widget_visible(a.manual_hidden));
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    with_app(|a| a.open_menu(Page::Main));
                }
                _ => {}
            }
        }
        m if TASKBAR_CREATED.get() == Some(&m) => {
            with_app(|a| a.tray.readd());
        }
        WM_DESTROY => {
            with_app(|a| a.tray.remove());
            // SAFETY: ends the message loop.
            unsafe { PostQuitMessage(0) };
        }
        _ => {}
    }
    // SAFETY: default processing.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

extern "system" fn popup_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            with_app(|a| {
                track_leave(hwnd);
                a.over_popup = true;
                a.cancel_grace();
            });
        }
        WM_MOUSELEAVE => {
            with_app(|a| {
                a.over_popup = false;
                a.arm_grace();
            });
        }
        WM_LBUTTONDOWN => {
            with_app(|a| {
                // A deliberate click takes keyboard focus so Escape can dismiss;
                // hover never activates.
                // SAFETY: our window.
                unsafe {
                    let _ = SetForegroundWindow(hwnd);
                }
                a.close_menu();
                a.pin_pressed = a.pin_at(lparam_pt(lp));
                if a.pin_pressed.is_some() {
                    // SAFETY: capture only for this popup's button press.
                    unsafe {
                        SetCapture(hwnd);
                    }
                }
            });
        }
        WM_CAPTURECHANGED => {
            with_app(|a| a.pin_pressed = None);
        }
        WM_LBUTTONUP => {
            with_app(|a| {
                let Some(i) = a.pin_pressed.take() else {
                    return;
                };
                // SAFETY: release the popup's button capture.
                unsafe {
                    let _ = ReleaseCapture();
                }
                if a.pin_at(lparam_pt(lp)) == Some(i) {
                    a.pinned = (a.pinned != Some(i)).then_some(i);
                    a.show_popup(i);
                }
            });
        }
        WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => {
            with_app(|a| a.escape());
        }
        _ => {}
    }
    // SAFETY: default processing.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

extern "system" fn menu_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            with_app(|a| {
                track_leave(hwnd);
                let s = a.dpi() / 96.0;
                let m = paint::shadow_margin(&a.theme);
                let pt = lparam_pt(lp);
                let w = menu::width(a.menu.page);
                let h = menu::hit(&a.menu.rows, m, w, pt.x as f32 / s, pt.y as f32 / s);
                if h != a.menu.hover {
                    a.menu.hover = h;
                    a.render_menu();
                }
            });
        }
        WM_MOUSELEAVE => {
            with_app(|a| {
                if a.menu.hover.is_some() {
                    a.menu.hover = None;
                    a.render_menu();
                }
            });
        }
        WM_LBUTTONUP => {
            with_app(|a| {
                let s = a.dpi() / 96.0;
                let m = paint::shadow_margin(&a.theme);
                let pt = lparam_pt(lp);
                let w = menu::width(a.menu.page);
                if let Some(t) = menu::hit(&a.menu.rows, m, w, pt.x as f32 / s, pt.y as f32 / s)
                    && let Some(act) = menu::action(&a.menu.rows, t)
                {
                    a.invoke_menu(act);
                }
            });
        }
        WM_ACTIVATE => {
            if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE {
                with_app(|a| a.close_menu());
            }
        }
        WM_CHAR => {
            with_app(|a| {
                if let Some((_, text)) = a.menu_edit.as_mut()
                    && let Some(c) = char::from_u32(wp.0 as u32)
                    && c.is_ascii_digit()
                    && text.len() < 4
                {
                    text.push(c);
                    a.refresh_menu();
                }
            });
        }
        WM_KEYDOWN if with_app(|a| a.menu_edit.is_some()).unwrap_or(false) => {
            // Typing minutes: Enter applies, Escape cancels, Backspace deletes.
            with_app(|a| {
                let key = wp.0 as u16;
                if key == VK_RETURN.0 {
                    a.commit_edit();
                } else if key == VK_ESCAPE.0 {
                    a.menu_edit = None;
                } else if key == VK_BACK.0
                    && let Some((_, text)) = a.menu_edit.as_mut()
                {
                    text.pop();
                }
                a.refresh_menu();
            });
        }
        WM_KEYDOWN => {
            with_app(|a| {
                let key = wp.0 as u16;
                let order = menu::targets(&a.menu.rows);
                let pos = a
                    .menu
                    .hover
                    .and_then(|h| order.iter().position(|t| *t == h));
                if key == VK_ESCAPE.0 {
                    a.close_menu();
                } else if key == VK_DOWN.0 || key == VK_UP.0 {
                    if !order.is_empty() {
                        let n = order.len();
                        let next = match (pos, key == VK_DOWN.0) {
                            (None, true) => 0,
                            (None, false) => n - 1,
                            (Some(p), true) => (p + 1) % n,
                            (Some(p), false) => (p + n - 1) % n,
                        };
                        a.menu.hover = Some(order[next]);
                        a.render_menu();
                    }
                } else if (key == VK_RETURN.0 || key == VK_SPACE.0)
                    && let Some(t) = a.menu.hover
                    && let Some(act) = menu::action(&a.menu.rows, t)
                {
                    a.invoke_menu(act);
                }
            });
        }
        _ => {}
    }
    // SAFETY: default processing.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

#[cfg(test)]
mod interaction_tests {
    use super::*;

    #[test]
    fn pin_button_tracks_theme_margins() {
        for kind in [ThemeKind::Light, ThemeKind::Dark, ThemeKind::Glass] {
            let t = Theme::new(kind, true);
            let m = paint::shadow_margin(&t);
            let h = 300.0 + 2.0 * m;
            assert!(paint::pin_hit(&t, h, m + 285.0, h - m - 31.0));
            assert!(!paint::pin_hit(&t, h, m + 85.0, h - m - 31.0));
            assert!(!paint::pin_hit(&t, h, m + 285.0, h - m - 5.0));
        }
    }

    #[test]
    fn tray_tip_keeps_whole_lines_within_the_limit() {
        let lines = [
            "Claude: 5 h 56.9% · week 25.3% used".to_string(),
            "Codex: 5 h 80.1% · week 19.4% used".to_string(),
            "Gemini: week 32.1% used".to_string(),
        ];
        let tip = tray_tip(false, &lines);
        assert!(tip.encode_utf16().count() <= 127);
        assert!(
            tip.ends_with("Gemini: week 32.1% used"),
            "all three fit: {tip}"
        );
        let long = ["x".repeat(60), "y".repeat(60), "z".repeat(20)];
        let tip = tray_tip(true, &long);
        assert!(tip.encode_utf16().count() <= 127);
        assert!(
            !tip.contains('y'),
            "a line that does not fit is dropped whole"
        );
    }

    #[test]
    fn bursts_coalesce_to_the_last_reading_per_provider() {
        let out = coalesce(vec![
            (ProviderId::Codex, Feed::Loading),
            (ProviderId::Claude, Feed::Loading),
            (ProviderId::Codex, Feed::Unavailable("x".into())),
        ]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].0, ProviderId::Codex);
        assert!(matches!(out[0].1, Feed::Unavailable(_)));
    }

    #[test]
    fn markers_hide_without_a_trusted_cycle() {
        let now = UtcMillis(1_797_100_000_000);
        let views = model::demo(now);
        let o = views[1].observation().unwrap().clone();
        let five = WindowKind::FiveHour;
        // Codex demo: five hours resets in 210 of 300 min, so 30% elapsed.
        let f = mark_target(Some(&o), &five, now).unwrap();
        assert!((f - 0.30).abs() < 1e-3, "{f}");
        let weekly = mark_target(Some(&o), &WindowKind::Weekly, now).unwrap();
        assert!(weekly > 0.5 && (weekly - f).abs() > 0.1);
        // No reading, no such window, rolling or unknown cycle: hidden.
        assert_eq!(mark_target(None, &five, now), None);
        assert_eq!(
            mark_target(Some(&o), &WindowKind::Other("x".into()), now),
            None
        );
        for sem in [
            aum_domain::CycleSemantics::Rolling,
            aum_domain::CycleSemantics::Unknown,
        ] {
            let mut r = o.clone();
            r.windows[0].semantics = sem;
            assert_eq!(mark_target(Some(&r), &five, now), None, "{sem:?}");
        }
        // Expected reset passed with no fresh reading: hidden, never wrapped to 0.
        let later = now.plus(Millis(4 * 3_600_000));
        assert_eq!(mark_target(Some(&o), &five, later), None);
    }

    #[test]
    fn sweeps_share_one_clock_and_arrive_together() {
        let base = Tween::with(0.0, 0.0, Duration::from_millis(650), motion::EASE_OUT)
            .delayed(Duration::from_millis(80));
        let parts = [0.80, 0.19, 0.30, 0.71].map(|to| swept(base, to, true));
        let t0 = base.start;
        for ms in (0..=800).step_by(25) {
            let at = t0 + Duration::from_millis(ms);
            let p: Vec<f32> = parts.iter().map(|t| t.value_at(at) / t.to).collect();
            // Same normalized progress at every instant.
            assert!(p.iter().all(|v| (v - p[0]).abs() < 1e-5), "{ms} ms: {p:?}");
            // Markers start at 12 o'clock with the arcs at zero.
            if ms <= 80 {
                assert!(parts.iter().all(|t| t.value_at(at) == 0.0));
            }
        }
        let end = t0 + Duration::from_millis(730);
        assert!(
            parts
                .iter()
                .all(|t| !t.running_at(end) && t.value_at(end) == t.to)
        );
        assert!(
            parts
                .iter()
                .all(|t| t.running_at(end - Duration::from_millis(1)))
        );
        // No motion: the end state at once.
        assert!(!swept(base, 0.5, false).running());
        assert_eq!(swept(base, 0.5, false).value(), 0.5);
    }

    #[test]
    fn only_a_new_cycle_with_lower_usage_is_a_confirmed_reset() {
        let now = UtcMillis(1_797_100_000_000);
        let views = model::demo(now);
        let old = views[1].observation().unwrap().clone();
        let mut new = old.clone();
        let five = WindowKind::FiveHour;
        // Same cycle, lower usage (should not happen, but is not a reset).
        new.windows[0].used_percent = 5.0;
        assert!(!confirmed_reset(Some(&old), Some(&new), &five));
        // New cycle with lower usage: confirmed.
        new.windows[0].resets_at = Some(now.plus(Millis(10 * 3_600_000)));
        assert!(confirmed_reset(Some(&old), Some(&new), &five));
        // New cycle reported but usage did not drop: not a reset animation.
        new.windows[0].used_percent = 95.0;
        assert!(!confirmed_reset(Some(&old), Some(&new), &five));
        assert!(!confirmed_reset(None, Some(&new), &five));
    }

    /// Synthetic input on the widget's own windows (no real mouse). Run on demand:
    /// `cargo test -p aum-widget-spike -- --ignored demo_window_controls`.
    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn demo_window_controls() {
        create_app(
            Gfx::new(true).unwrap(),
            Theme::new(ThemeKind::Dark, true),
            model::demo(SystemClock::new().now_utc()),
            Mode {
                live: false,
                motion_demo: false,
            },
        )
        .unwrap();
        let (ring, popup) = with_app(|a| {
            a.settings.motion = MotionMode::None;
            a.perform(Action::RefreshClaude);
            assert!(!a.claude_busy, "no refresh outside live mode");
            a.live = true;
            a.claude_busy = true;
            a.menu.page = Page::Main;
            assert!(!a.menu_rows().iter().any(|r| matches!(
                r,
                Row::Item {
                    action: Action::RefreshClaude,
                    enabled: true,
                    ..
                }
            )));
            a.live = false;
            a.claude_busy = false;
            // Claude below 5 minutes shows a red warning in Settings.
            a.menu.page = Page::Settings;
            assert!(!a.menu_rows().iter().any(|r| matches!(r, Row::Warn(_))));
            a.perform(Action::ClaudeEvery(Interval::Minutes(1)));
            assert!(a.menu_rows().iter().any(|r| matches!(r, Row::Warn(_))));
            // Custom: typed minutes apply on commit; 4 min also warns.
            a.perform(Action::Custom(ProviderId::Claude));
            a.menu_edit = Some((ProviderId::Claude, "4".into()));
            a.commit_edit();
            assert_eq!(a.settings.claude_interval, Interval::Minutes(4));
            assert!(
                a.menu_rows()
                    .iter()
                    .any(|r| matches!(r, Row::Stepper { .. }))
            );
            assert!(a.menu_rows().iter().any(|r| matches!(r, Row::Warn(_))));
            a.perform(Action::Step(ProviderId::Claude, 1));
            assert_eq!(a.settings.claude_interval, Interval::Minutes(5));
            assert!(!a.menu_rows().iter().any(|r| matches!(r, Row::Warn(_))));
            a.perform(Action::CodexEvery(Interval::Minutes(1)));
            assert!(!a.menu_rows().iter().any(|r| matches!(r, Row::Warn(_))));
            a.settings.claude_interval = Interval::Manual;
            assert!(!a.menu_rows().iter().any(|r| matches!(r, Row::Warn(_))));
            // Gemini has the same interval choices, 15 min by default, and warns
            // below 5 min (each check starts a large CLI process).
            assert_eq!(a.settings.gemini_interval, Interval::Minutes(15));
            assert!(
                a.menu_rows()
                    .iter()
                    .any(|r| matches!(r, Row::Label(l) if l == "Gemini refresh, minutes"))
            );
            a.perform(Action::GeminiEvery(Interval::Minutes(1)));
            assert!(a.menu_rows().iter().any(|r| matches!(r, Row::Warn(_))));
            a.perform(Action::GeminiEvery(Interval::Minutes(15)));
            assert!(!a.menu_rows().iter().any(|r| matches!(r, Row::Warn(_))));
            // Gemini readings: a failed check keeps the last good one, labeled.
            let g = a.index(ProviderId::Gemini).unwrap();
            let good = a.providers[g].observation().unwrap().clone();
            a.accept(
                ProviderId::Gemini,
                Feed::Failed("Antigravity CLI timed out".into()),
            );
            assert!(a.providers[g].observation().is_some());
            assert_eq!(
                a.providers[g].note.as_deref(),
                Some("Antigravity CLI timed out")
            );
            // A new check clears the note; markers need the same reset twice.
            let mut checked = good.clone();
            checked.windows[0].semantics = aum_domain::CycleSemantics::Unknown;
            let feed = |o: &aum_domain::Observation| Feed::Checked {
                observation: o.clone(),
                unavailable: vec!["Gemini · daily".into()],
                untested: None,
            };
            a.accept(ProviderId::Gemini, feed(&checked));
            let v = &a.providers[g];
            assert_eq!(v.note, None);
            assert_eq!(v.unavailable, ["Gemini · daily"]);
            assert_eq!(
                v.observation().unwrap().windows[0].semantics,
                aum_domain::CycleSemantics::FixedDerived
            );
            let mut moved = checked.clone();
            moved.windows[0].resets_at = moved.windows[0]
                .resets_at
                .map(|r| r.plus(Millis(aum_domain::HOUR.0)));
            a.accept(ProviderId::Gemini, feed(&moved));
            assert_eq!(
                a.providers[g].observation().unwrap().windows[0].semantics,
                aum_domain::CycleSemantics::Unknown,
                "a moved reset hides the marker"
            );
            // Signed out: nothing of the old reading stays.
            a.accept(
                ProviderId::Gemini,
                Feed::Unavailable("Sign in to Antigravity".into()),
            );
            assert!(a.providers[g].observation().is_none());
            assert!(a.providers[g].unavailable.is_empty());
            a.accept(ProviderId::Gemini, Feed::Failed("x".into()));
            assert!(matches!(a.providers[g].feed, Feed::Unavailable(_)));
            a.accept(ProviderId::Gemini, Feed::Ready(good));
            for n in SIZES {
                a.perform(Action::Size(n));
                let s = a.dpi() / 96.0;
                let rect = a.ring_rect();
                assert_eq!(
                    rect.right - rect.left,
                    ((n as f32 + 2.0 * STACK_PAD) * s).round() as i32
                );
                for i in 0..a.providers.len() {
                    let (x, y) = ring_origin(i, a.ring_size);
                    assert_eq!(
                        a.hit(POINT {
                            x: ((x + 15.0) * s) as i32,
                            y: ((y + 15.0) * s) as i32
                        }),
                        Some(i)
                    );
                }
            }
            (a.ring_hwnd, a.popup.hwnd)
        })
        .unwrap();
        let pt = LPARAM(20 | (20 << 16));
        // Right-click on a ring unpins and closes its details, then opens that
        // ring's quick menu; Refresh replays only that ring's reveal.
        with_app(|a| a.toggle_pin(0)).unwrap();
        ring_proc(ring, WM_RBUTTONUP, WPARAM(0), pt);
        with_app(|a| {
            let p = a.providers[0].provider;
            assert!(a.menu.visible);
            assert_eq!(a.menu.page, Page::Ring(p));
            // Opens where ring 0's details open, not at the pointer.
            let (x, y, _, _) = a.place_menu();
            let (r, flipped) = a.popup_target(0, a.menu.size_px.1);
            assert_eq!(y, r.top);
            if flipped {
                assert_eq!(x, r.left);
            } else {
                assert_eq!(x + a.menu.size_px.0, r.right);
            }
            assert_eq!(a.pinned, None);
            assert_ne!(a.popup.state, PopState::Shown);
            assert!(a.menu.rows.iter().any(|r| matches!(
                r,
                Row::Item {
                    action: Action::RefreshRing(q),
                    enabled: true,
                    ..
                } if *q == p
            )));
            let other = a.rings[1].arcs;
            a.invoke_menu(Action::RefreshRing(p));
            assert!(!a.menu.visible);
            assert!(a.rings[0].revealed);
            assert_eq!(other.map(|t| t.value()), a.rings[1].arcs.map(|t| t.value()));
        })
        .unwrap();
        // With the ring menu open, a left click on the widget only closes it
        // (no pin), and a right click only closes it (no new menu).
        ring_proc(ring, WM_RBUTTONUP, WPARAM(0), pt);
        with_app(|a| assert!(a.menu.visible)).unwrap();
        ring_proc(ring, WM_LBUTTONDOWN, WPARAM(0), pt);
        with_app(|a| assert!(!a.menu.visible)).unwrap();
        ring_proc(ring, WM_LBUTTONUP, WPARAM(0), pt);
        with_app(|a| assert_eq!(a.pinned, None)).unwrap();
        ring_proc(ring, WM_RBUTTONUP, WPARAM(0), pt);
        with_app(|a| assert!(a.menu.visible)).unwrap();
        ring_proc(ring, WM_RBUTTONDOWN, WPARAM(0), pt);
        ring_proc(ring, WM_RBUTTONUP, WPARAM(0), pt);
        with_app(|a| assert!(!a.menu.visible)).unwrap();
        // Without an open menu, a left click still pins.
        ring_proc(ring, WM_LBUTTONDOWN, WPARAM(0), pt);
        ring_proc(ring, WM_LBUTTONUP, WPARAM(0), pt);
        with_app(|a| {
            assert_eq!(a.pinned, Some(0));
            a.escape();
        })
        .unwrap();
        // Tray left-click hides and shows the widget.
        ring_proc(ring, WM_APP_TRAY, WPARAM(1), LPARAM(WM_LBUTTONUP as isize));
        with_app(|a| assert!(a.manual_hidden)).unwrap();
        ring_proc(ring, WM_APP_TRAY, WPARAM(1), LPARAM(WM_LBUTTONUP as isize));
        with_app(|a| assert!(!a.manual_hidden)).unwrap();
        // Hover grows the ring but reveals only after the intent delay.
        ring_proc(ring, WM_MOUSEMOVE, WPARAM(0), pt);
        with_app(|a| {
            assert_eq!(a.hover, Some(0));
            assert_eq!(a.popup.state, PopState::Hidden);
            a.on_intent();
            assert_eq!(a.popup.state, PopState::Shown);
            assert_eq!(a.popup.provider, Some(0));
            assert_eq!(a.pinned, None);
        })
        .unwrap();
        // Left-click pins (C3).
        ring_proc(ring, WM_LBUTTONDOWN, WPARAM(0), pt);
        ring_proc(ring, WM_LBUTTONUP, WPARAM(0), pt);
        let button = with_app(|a| {
            assert_eq!(a.pinned, Some(0));
            let s = a.dpi() / 96.0;
            let m = paint::shadow_margin(&a.theme);
            let x = ((m + 285.0) * s) as isize;
            let h = a.popup.rect.bottom - a.popup.rect.top;
            let y = h as isize - ((m + 31.0) * s) as isize;
            LPARAM(x | (y << 16))
        })
        .unwrap();
        // The footer pin control still toggles.
        for expected in [None, Some(0)] {
            popup_proc(popup, WM_LBUTTONDOWN, WPARAM(0), button);
            popup_proc(popup, WM_LBUTTONUP, WPARAM(0), button);
            with_app(|a| assert_eq!(a.pinned, expected)).unwrap();
        }
        // Switching providers reuses the popup and glides; Stop settles at once.
        with_app(|a| {
            a.settings.motion = MotionMode::Full;
            a.demo = Some(Demo {
                override_system: true,
                ..Demo::default()
            });
            a.show_popup(1);
            assert_eq!(a.popup.provider, Some(1));
            assert!(a.popup.glide.is_some(), "switch glides");
            assert!(a.animating(Instant::now()));
            a.demo_stop();
            assert!(a.popup.glide.is_none());
            assert_eq!(a.popup.rect, a.popup.target);
            assert!(!a.animating(Instant::now()));
            a.settings.motion = MotionMode::None;
            a.show_popup(0);
        })
        .unwrap();
        // Escape unpins and dismisses.
        popup_proc(popup, WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0));
        with_app(|a| {
            assert_eq!(a.pinned, None);
            assert_eq!(a.popup.state, PopState::Hidden);
            // Settled: no frame pump.
            assert!(!a.animating(Instant::now()));
        })
        .unwrap();
        // Elapsed markers (I-004e).
        with_app(|a| {
            a.settings.motion = MotionMode::Full;
            a.demo = Some(Demo {
                override_system: true,
                ..Demo::default()
            });
            // Default style is visible on both rings of both providers.
            for i in 0..2 {
                let spec = a.arc_spec(i, Instant::now());
                assert!(spec.marks.iter().all(Option::is_some));
                assert_eq!(spec.looks[1].map(|l| l.style), Some(MarkerStyle::Tick));
            }
            assert!(a.minute_needed(), "markers keep the minute wake");
            // Manual refresh: this ring's arcs and markers sweep on one clock;
            // the other provider's ring does not move.
            let codex = a.index(ProviderId::Codex).unwrap();
            let other = 1 - codex;
            let still = a.rings[other].arcs.map(|t| t.to);
            a.refresh_ring(ProviderId::Codex);
            let r = &a.rings[codex];
            let end = r.sweep_end;
            for t in r.arcs.iter().chain(&r.marks) {
                assert_eq!(
                    (t.start, t.delay, t.dur),
                    (r.arcs[0].start, r.arcs[0].delay, r.arcs[0].dur)
                );
                assert_eq!(t.from, 0.0);
            }
            assert_ne!(r.marks[0].to, r.marks[1].to, "different target angles");
            assert!(
                !a.rings[other]
                    .arcs
                    .iter()
                    .chain(&a.rings[other].marks)
                    .any(|t| t.running())
            );
            assert_eq!(still, a.rings[other].arcs.map(|t| t.to));
            // A repeated refresh mid-sweep neither restarts nor queues.
            a.refresh_ring(ProviderId::Codex);
            assert_eq!(a.rings[codex].sweep_end, end);
            // Hover, details and theme changes leave markers where they are.
            let marks = a.rings[codex].marks.map(|t| (t.start, t.to));
            a.set_hover(Some(codex));
            a.on_intent();
            a.set_hover(None);
            a.set_theme(ThemeKind::Light);
            a.set_theme(ThemeKind::Glass);
            a.set_theme(ThemeKind::Dark);
            assert_eq!(marks, a.rings[codex].marks.map(|t| (t.start, t.to)));
            a.demo_stop();
            assert!(!a.animating(Instant::now()));
            // Style change crossfades between the two looks, then settles.
            a.perform(Action::Marker(MarkerStyle::Dot));
            assert_eq!(a.settings.marker_style, MarkerStyle::Dot);
            assert!(a.marker_mix.running());
            let mid = a.marker_mix.start + a.marker_mix.dur / 2;
            let looks = a.arc_spec(0, mid).looks;
            assert_eq!(looks[0].map(|l| l.style), Some(MarkerStyle::Tick));
            assert_eq!(looks[1].map(|l| l.style), Some(MarkerStyle::Dot));
            a.demo_stop();
            let looks = a.arc_spec(0, Instant::now()).looks;
            assert_eq!(looks[0], None);
            assert_eq!(
                looks[1].map(|l| (l.style, l.alpha)),
                Some((MarkerStyle::Dot, 1.0))
            );
            // Switched off: no marker drawn and no minute wake for markers.
            a.perform(Action::ToggleMarkers);
            a.demo_stop();
            assert!(
                a.arc_spec(0, Instant::now())
                    .looks
                    .iter()
                    .all(Option::is_none)
            );
            assert!(!a.markers_shown());
            a.perform(Action::ToggleMarkers);
            a.demo_stop();
            // Time passing glides the five-hour marker; the weekly one moves
            // about 1.4° and is placed in one redraw, without a glide.
            let before = a.rings[codex].marks.map(|t| t.to);
            a.run_scenario(Scenario::TimePasses);
            let after = a.rings[codex].marks.map(|t| t.to);
            assert!(after[0] > before[0] + 0.1);
            assert!(a.rings[codex].marks[0].running(), "glides from where it is");
            assert!(after[1] > before[1] && after[1] - before[1] < MARK_GLIDE);
            assert!(!a.rings[codex].marks[1].running());
            a.demo_stop();
            // Fullscreen exit restores current positions without a sweep.
            a.set_fullscreen(true);
            a.set_fullscreen(false);
            assert!(
                !a.rings
                    .iter()
                    .any(|r| r.arcs.iter().chain(&r.marks).any(|t| t.running()))
            );
            // An expected reset with no new reading hides that marker.
            a.run_scenario(Scenario::ExpectedReset);
            let claude = a.index(ProviderId::Claude).unwrap();
            assert_eq!(a.arc_spec(claude, Instant::now()).marks[0], None);
            // A confirmed reset moves the marker with the arc, on one clock.
            a.run_scenario(Scenario::ConfirmedReset);
            let r = &a.rings[claude];
            assert!(r.marks[0].running() && r.arcs[0].running());
            assert_eq!(r.marks[0].start, r.arcs[0].start);
            assert_eq!(r.marks[0].dur, r.arcs[0].dur);
            assert!(r.marks[0].to < 0.01, "new cycle starts near 12 o'clock");
            a.demo_stop();
            a.perform(Action::Quit);
        })
        .unwrap();
    }
}
