//! I-004 disposable native widget spike (not production code).
//!
//! Win32 + DirectComposition + Direct2D/DirectWrite. Three top-level windows: the
//! ring stack and the detail popup never activate; the context menu activates only
//! while open (so an outside click or Escape closes it). Event-driven: the message
//! loop blocks in `GetMessageW`; a frame pump runs only while a ring animates.
//!
//! Usage: aum-widget-spike [--demo] [--theme light|dark|glass] [--open N [--pin]]
//!                         [--menu] [--gpu] [--bench FILE]
//!   default: live data via the read-only I-001 readers, WARP (software) renderer

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod claude_refresh;
mod gfx;
mod localtime;
mod logo;
mod menu;
mod model;
mod motion;
mod paint;

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aum_domain::{Clock, SystemClock, UtcMillis, WindowKind};
use aum_providers::watch;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionEffectGroup, IDCompositionScaleTransform, IDCompositionSurface,
    IDCompositionTarget, IDCompositionVisual,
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
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_ESCAPE,
    VK_RETURN, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

use crate::gfx::Gfx;
use crate::logo::Logos;
use crate::menu::{Action, Row, Target};
use crate::model::{Feed, ProviderView};
use crate::motion::{SMOOTH_IN, SMOOTH_OUT, SOFT, Tween};
use crate::paint::{Painter, PopupSpec, RING_GAP, RING_SIZE, RingSpec, Theme, ThemeKind};

const WM_APP_DATA: u32 = WM_APP + 1;
const WM_APP_FRAME: u32 = WM_APP + 2;
const T_DISMISS: usize = 2;
const T_HIDE_DONE: usize = 3;
const T_MINUTE: usize = 5;
const T_EXPIRY: usize = 6;
const T_CLAUDE: usize = 7;
const WM_CLAUDE_OK: u32 = WM_APP + 3;
const WM_CLAUDE_FAILED: u32 = WM_APP + 4;
const WM_CLAUDE_UNCHANGED: u32 = WM_APP + 5;

// Motion (owner direction: smooth, Apple-like; fast start, gentle settle).
const OPEN_ZOOM: Duration = Duration::from_millis(380);
const OPEN_FADE: Duration = Duration::from_millis(220);
const CLOSE: Duration = Duration::from_millis(170);
const SWITCH: Duration = Duration::from_millis(180);
const MENU_OPEN: Duration = Duration::from_millis(160);
const HOVER_GROW: Duration = Duration::from_millis(220);
const SWEEP: Duration = Duration::from_millis(750);
const OPEN_SCALE_FROM: f32 = 0.90;
const CLOSE_SCALE_TO: f32 = 0.96;
const HOVER_SCALE: f32 = 1.10;

const GRACE_MS: u32 = 300;
const INSET: f32 = 16.0;
/// Transparent room around the stack so a hovered ring can grow without clipping.
const STACK_PAD: f32 = 4.0;

type Mailbox = Arc<Mutex<Vec<(usize, Feed)>>>;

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

struct RingVis {
    visual: IDCompositionVisual,
    scale: IDCompositionScaleTransform,
    surface: Option<IDCompositionSurface>,
    grow: Tween,
    /// Displayed remaining fractions (outer = five hours, inner = weekly).
    arcs: [Tween; 2],
}

struct Popup {
    hwnd: HWND,
    _comp: Comp,
    effect: IDCompositionEffectGroup,
    scale: IDCompositionScaleTransform,
    shell: IDCompositionVisual,
    content: IDCompositionVisual,
    content_effect: IDCompositionEffectGroup,
    size_px: (i32, i32),
    shell_key: Option<(i32, i32, ThemeKind, bool)>,
    provider: Option<usize>,
    state: PopState,
    opacity: Tween,
    zoom: Tween,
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
    size_px: (i32, i32),
}

struct Drag {
    index: Option<usize>,
    start: POINT,
    origin: POINT,
    active: bool,
}

struct App {
    gfx: Gfx,
    logos: Logos,
    clock: SystemClock,
    theme: Theme,
    reduce_motion_user: bool,
    providers: Vec<ProviderView>,
    rings: Vec<RingVis>,
    ring_hwnd: HWND,
    _ring_comp: Comp,
    popup: Popup,
    menu: MenuWin,
    hover: Option<usize>,
    over_popup: bool,
    ring_size: f32,
    pin_pressed: Option<usize>,
    pinned: Option<usize>,
    drag: Option<Drag>,
    live: bool,
    mailbox: Mailbox,
    codex_busy: Arc<AtomicBool>,
    claude_busy: bool,
    claude_note: &'static str,
    pump_running: Arc<AtomicBool>,
    frame_pending: Arc<AtomicBool>,
    started: Instant,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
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
        vec![
            ProviderView {
                provider: aum_domain::ProviderId::Claude,
                feed: Feed::Loading,
            },
            ProviderView {
                provider: aum_domain::ProviderId::Codex,
                feed: Feed::Loading,
            },
        ]
    };
    if let Err(e) = create_app(gfx, Theme::new(kind, system_dark), providers, !demo) {
        fatal(&format!("Window creation failed: {e}"));
        return;
    }
    if !demo {
        start_live_feeds();
        with_app(App::refresh_claude);
    }
    if let Some(path) = arg("--bench") {
        let report = with_app(bench).unwrap_or_default();
        let _ = std::fs::write(path, report);
        return;
    }
    // Review aid: show the context menu at the cursor without pointer input.
    if args.iter().any(|a| a == "--menu") {
        with_app(|a| a.open_menu());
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
    // SAFETY: standard message loop on the UI thread.
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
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
    let mut ring = Vec::new();
    for _ in 0..40 {
        let t0 = Instant::now();
        for i in 0..a.rings.len() {
            a.render_ring(i);
        }
        ring.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    ring.sort_by(|x, y| x.partial_cmp(y).unwrap());
    out += &format!(
        "ring frame (all rings) median {:.2} ms, p95 {:.2} ms\n",
        ring[20], ring[37]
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
        target.SetRoot(&root)?;
        Ok(Comp {
            _target: target,
            root,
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
    live: bool,
) -> windows::core::Result<()> {
    register(w!("AumSpikeRings"), Some(ring_proc))?;
    register(w!("AumSpikePopup"), Some(popup_proc))?;
    register(w!("AumSpikeMenu"), Some(menu_proc))?;
    let ring_size = saved_size();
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
    let ring_comp = comp_for(&gfx, ring_hwnd)?;
    let dev = gfx.dcomp.clone();
    // SAFETY: visual tree construction.
    let (rings, popup, menu) = unsafe {
        let mut rings = Vec::new();
        for _ in 0..providers.len() {
            let visual = dev.CreateVisual()?;
            let scale = dev.CreateScaleTransform()?;
            visual.SetTransform(&scale)?;
            ring_comp.root.AddVisual(&visual, true, None)?;
            rings.push(RingVis {
                visual,
                scale,
                surface: None,
                grow: Tween::settled(1.0),
                arcs: [Tween::settled(0.0), Tween::settled(0.0)],
            });
        }
        let pc = comp_for(&gfx, popup_hwnd)?;
        let effect = dev.CreateEffectGroup()?;
        pc.root.SetEffect(&effect)?;
        let scale = dev.CreateScaleTransform()?;
        pc.root.SetTransform(&scale)?;
        let shell = dev.CreateVisual()?;
        let content = dev.CreateVisual()?;
        let content_effect = dev.CreateEffectGroup()?;
        content.SetEffect(&content_effect)?;
        pc.root.AddVisual(&shell, false, None)?;
        pc.root.AddVisual(&content, true, &shell)?;
        let popup = Popup {
            hwnd: popup_hwnd,
            _comp: pc,
            effect,
            scale,
            shell,
            content,
            content_effect,
            size_px: (0, 0),
            shell_key: None,
            provider: None,
            state: PopState::Hidden,
            opacity: Tween::settled(0.0),
            zoom: Tween::settled(1.0),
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
            size_px: (0, 0),
        };
        (rings, popup, menu)
    };
    let logos = logo::load(&gfx.dc);
    let app = App {
        gfx,
        logos,
        clock: SystemClock::new(),
        theme,
        reduce_motion_user: false,
        providers,
        rings,
        ring_hwnd,
        _ring_comp: ring_comp,
        popup,
        menu,
        hover: None,
        over_popup: false,
        ring_size,
        pin_pressed: None,
        pinned: None,
        drag: None,
        live,
        mailbox: Arc::new(Mutex::new(Vec::new())),
        codex_busy: Arc::new(AtomicBool::new(false)),
        claude_busy: false,
        claude_note: "Claude · /usage every 5 min",
        pump_running: Arc::new(AtomicBool::new(false)),
        frame_pending: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
    };
    APP.with(|a| *a.borrow_mut() = Some(app));
    with_app(|app| {
        app.layout_rings();
        for i in 0..app.providers.len() {
            app.sweep_in(i);
        }
        app.apply_glass();
        app.render_rings();
        app.schedule_expiry();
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
            .push((0, model::read_claude(clock.now_utc())));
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
                        .push((0, model::read_claude(clock.now_utc())));
                    post(hwnd, WM_APP_DATA);
                }
                Err(_) => return,
            }
        }
    });
    refresh_codex(hwnd, mailbox, busy);
}

fn refresh_codex(hwnd: isize, mailbox: Mailbox, busy: Arc<AtomicBool>) {
    if busy.swap(true, Ordering::SeqCst) {
        return; // single flight
    }
    std::thread::spawn(move || {
        let clock = SystemClock::new();
        let feed = model::read_codex(|| clock.now_utc());
        mailbox.lock().unwrap().push((1, feed));
        busy.store(false, Ordering::SeqCst);
        post(hwnd, WM_APP_DATA);
    });
}

// ---------------- app behavior ----------------

impl App {
    fn refresh_claude(&mut self) {
        if !self.live || self.claude_busy {
            return;
        }
        self.claude_busy = true;
        self.claude_note = "Checking Claude Code /usage…";
        if self.menu.visible {
            self.menu.rows = self.menu_rows();
            self.render_menu();
        }
        // SAFETY: a manual refresh resets the one timer on our stack window.
        unsafe {
            SetTimer(
                Some(self.ring_hwnd),
                T_CLAUDE,
                claude_refresh::INTERVAL_MS,
                None,
            );
        }
        let hwnd = self.ring_hwnd.0 as isize;
        let mailbox = self.mailbox.clone();
        let previous = self.providers[0].observation().and_then(|o| o.observed_at);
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
                mailbox.lock().unwrap().push((0, feed));
                post(hwnd, WM_APP_DATA);
            }
            post(hwnd, result);
        });
    }

    fn now(&self) -> UtcMillis {
        self.clock.now_utc()
    }

    fn dpi(&self) -> f32 {
        // SAFETY: our window.
        (unsafe { GetDpiForWindow(self.ring_hwnd) }.max(96)) as f32
    }

    fn motion_enabled(&self) -> bool {
        !self.reduce_motion_user && system_animations_enabled()
    }

    /// Remaining fractions (outer = five hours, inner = weekly).
    fn targets(&self, i: usize) -> [Option<f32>; 2] {
        let Some(o) = self.providers[i].observation() else {
            return [None, None];
        };
        let f = |k: &WindowKind| o.window(k).map(|w| (1.0 - w.used_percent / 100.0) as f32);
        [f(&WindowKind::FiveHour), f(&WindowKind::Weekly)]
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
        for r in &mut self.rings {
            r.surface = None;
        }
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

    fn layout_rings(&mut self) {
        let s = self.dpi() / 96.0;
        for (i, r) in self.rings.iter().enumerate() {
            let (x, y) = ring_origin(i, self.ring_size);
            // SAFETY: visual properties.
            unsafe {
                let _ = r.visual.SetOffsetX2((x * s).round());
                let _ = r.visual.SetOffsetY2((y * s).round());
                let _ = r.scale.SetCenterX2(self.ring_size * s / 2.0);
                let _ = r.scale.SetCenterY2(self.ring_size * s / 2.0);
            }
        }
    }

    /// Arcs sweep from empty to the current values (owner: animate on hover/refresh).
    fn sweep_in(&mut self, i: usize) {
        let t = self.targets(i);
        let motion = self.motion_enabled();
        for (k, slot) in self.rings[i].arcs.iter_mut().enumerate() {
            let to = t[k].unwrap_or(0.0);
            *slot = if motion {
                Tween::with(0.0, to, SWEEP, SMOOTH_OUT)
            } else {
                Tween::settled(to)
            };
        }
        if motion {
            self.ensure_pump();
        }
    }

    fn set_grow(&mut self, i: usize, to: f32) {
        let motion = self.motion_enabled();
        let r = &mut self.rings[i];
        let cur = r.grow.value();
        r.grow = if motion {
            Tween::with(cur, to, HOVER_GROW, SOFT)
        } else {
            Tween::settled(to)
        };
        let dev = &self.gfx.dcomp;
        // SAFETY: compositor animations on our visuals.
        unsafe {
            if motion {
                if let (Ok(ax), Ok(ay)) = (r.grow.to_dcomp(dev), r.grow.to_dcomp(dev)) {
                    let _ = r.scale.SetScaleX(&ax);
                    let _ = r.scale.SetScaleY(&ay);
                }
            } else {
                let _ = r.scale.SetScaleX2(to);
                let _ = r.scale.SetScaleY2(to);
            }
            let _ = dev.Commit();
        }
    }

    fn set_hover(&mut self, idx: Option<usize>) {
        if idx == self.hover {
            return;
        }
        if let Some(old) = self.hover {
            self.set_grow(old, 1.0);
        }
        self.hover = idx;
        if let Some(new) = idx {
            self.set_grow(new, HOVER_SCALE);
            self.sweep_in(new);
        }
    }

    /// New data: arcs sweep in (owner: animate on refresh); snap when motion is off.
    fn accept(&mut self, i: usize, feed: Feed) {
        if let (Feed::Ready(old), Feed::Ready(new)) = (&self.providers[i].feed, &feed)
            && i == 0
            && old.account_ref == new.account_ref
            && old.observed_at >= new.observed_at
        {
            return;
        }
        self.providers[i].feed = feed;
        self.sweep_in(i);
        self.render_rings();
        if self.popup.state == PopState::Shown && self.popup.provider == Some(i) {
            self.show_popup(i);
        }
        self.schedule_expiry();
    }

    fn ring_spec(&self, i: usize) -> RingSpec {
        let now = self.now();
        let v = &self.providers[i];
        let t = self.targets(i);
        let shown = &self.rings[i].arcs;
        let awaiting = |k: &WindowKind| {
            v.observation()
                .and_then(|o| o.window(k))
                .map(|w| {
                    matches!(
                        w.reset_state(now),
                        aum_domain::ResetState::AwaitingConfirmation
                    )
                })
                .unwrap_or(false)
        };
        RingSpec {
            provider: v.provider,
            outer: t[0].map(|_| shown[0].value()),
            inner: t[1].map(|_| shown[1].value()),
            outer_remaining: t[0].unwrap_or(1.0),
            inner_remaining: t[1].unwrap_or(1.0),
            freshness: model::freshness(v, now),
            outer_awaiting: awaiting(&WindowKind::FiveHour),
            inner_awaiting: awaiting(&WindowKind::Weekly),
            selected: self.popup.state == PopState::Shown && self.popup.provider == Some(i),
            pinned: self.pinned == Some(i),
        }
    }

    fn render_ring(&mut self, i: usize) {
        let dpi = self.dpi() * self.ring_size / RING_SIZE;
        let px = (RING_SIZE * dpi / 96.0).round() as u32;
        let spec = self.ring_spec(i);
        let theme = self.theme;
        let surface = match self.rings[i].surface.clone() {
            Some(s) => s,
            None => match self.gfx.surface(px, px) {
                Ok(s) => s,
                Err(_) => return,
            },
        };
        let (gfx, logos) = (&self.gfx, &self.logos);
        let _ = gfx.draw(&surface, dpi, |dc| {
            paint::draw_ring(&Painter { dc, gfx }, &theme, logos, &spec)
        });
        // SAFETY: visual content update.
        unsafe {
            let _ = self.rings[i].visual.SetContent(&surface);
        }
        self.rings[i].surface = Some(surface);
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

    /// Display-paced frames (DwmFlush) only while an arc animates.
    fn ensure_pump(&self) {
        if self.pump_running.swap(true, Ordering::SeqCst) {
            return;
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
                if !pending.swap(true, Ordering::SeqCst) {
                    post(hwnd, WM_APP_FRAME);
                }
            }
        });
    }

    fn on_frame(&mut self) {
        self.frame_pending.store(false, Ordering::SeqCst);
        let animating = self.rings.iter().any(|r| r.arcs.iter().any(|t| !t.done()));
        self.render_rings();
        if !animating {
            self.pump_running.store(false, Ordering::SeqCst);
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
        if self.popup.state == PopState::Shown
            && paint::pin_hit(
                &self.theme,
                self.popup.size_px.1 as f32 / s,
                pt.x as f32 / s,
                pt.y as f32 / s,
            )
        {
            self.popup.provider
        } else {
            None
        }
    }

    fn show_popup(&mut self, i: usize) {
        let dpi = self.dpi();
        let s = dpi / 96.0;
        let theme = self.theme;
        let m = paint::shadow_margin(&theme);
        let now = self.now();
        let pinned = self.pinned == Some(i);
        let h_dip = paint::popup_height(&PopupSpec {
            view: &self.providers[i],
            now,
            pinned,
        });
        let (w_px, h_px) = (
            ((paint::POPUP_W + 2.0 * m) * s).round() as i32,
            ((h_dip + 2.0 * m) * s).round() as i32,
        );

        // Anchor left of the stack at the selected ring; flip right, then clamp.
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

        // Lay out at final size before the first frame.
        let shell_key = (w_px, h_px, theme.kind, theme.dark);
        let (gfx, logos) = (&self.gfx, &self.logos);
        if self.popup.shell_key != Some(shell_key) {
            if let Ok(surf) = gfx.surface(w_px as u32, h_px as u32) {
                let (wd, hd) = (w_px as f32 / s, h_px as f32 / s);
                let _ = gfx.draw(&surf, dpi, |dc| {
                    paint::draw_panel(&Painter { dc, gfx }, &theme, wd, hd, 16.0)
                });
                // SAFETY: visual update.
                unsafe {
                    let _ = self.popup.shell.SetContent(&surf);
                }
            }
            self.popup.shell_key = Some(shell_key);
        }
        if let Ok(surf) = gfx.surface(w_px as u32, h_px as u32) {
            let spec = PopupSpec {
                view: &self.providers[i],
                now,
                pinned,
            };
            let _ = gfx.draw(&surf, dpi, |dc| {
                paint::draw_content(&Painter { dc, gfx }, &theme, logos, &spec)
            });
            // SAFETY: visual update.
            unsafe {
                let _ = self.popup.content.SetContent(&surf);
            }
        }
        self.popup.size_px = (w_px, h_px);

        let motion = self.motion_enabled();
        let switching = self.popup.state == PopState::Shown && self.popup.provider != Some(i);
        // SAFETY: window placement without activation + compositor animations.
        unsafe {
            // Zoom grows out of the panel corner nearest the ring.
            let cx = if flipped {
                (m * s).round()
            } else {
                w_px as f32 - (m * s).round()
            };
            let _ = self.popup.scale.SetCenterX2(cx);
            let _ = self.popup.scale.SetCenterY2((m * s).round());
            let _ = SetWindowPos(
                self.popup.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                w_px,
                h_px,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = KillTimer(Some(self.ring_hwnd), T_HIDE_DONE);
            let dev = &self.gfx.dcomp;
            match (self.popup.state, motion) {
                (_, false) => {
                    self.popup.opacity = Tween::settled(1.0);
                    self.popup.zoom = Tween::settled(1.0);
                    let _ = self.popup.effect.SetOpacity2(1.0);
                    let _ = self.popup.scale.SetScaleX2(1.0);
                    let _ = self.popup.scale.SetScaleY2(1.0);
                    let _ = self.popup.content_effect.SetOpacity2(1.0);
                }
                (PopState::Shown, true) => {
                    if switching {
                        // Replace provider and values together: content-only reveal.
                        if let Ok(a) = Tween::with(0.0, 1.0, SWITCH, SMOOTH_OUT).to_dcomp(dev) {
                            let _ = self.popup.content_effect.SetOpacity(&a);
                        }
                    }
                }
                (PopState::Hidden | PopState::Hiding, true) => {
                    // Retarget from the current visual state (reverse mid-close smoothly).
                    let (o0, z0) = if self.popup.state == PopState::Hidden {
                        (0.0, OPEN_SCALE_FROM)
                    } else {
                        (self.popup.opacity.value(), self.popup.zoom.value())
                    };
                    let left = (1.0 - o0).clamp(0.35, 1.0);
                    self.popup.opacity = Tween::with(o0, 1.0, OPEN_FADE.mul_f32(left), SMOOTH_OUT);
                    self.popup.zoom = Tween::with(z0, 1.0, OPEN_ZOOM.mul_f32(left), SMOOTH_OUT);
                    let _ = self.popup.content_effect.SetOpacity2(1.0);
                    self.apply_popup_anim();
                }
            }
            let _ = dev.Commit();
        }
        self.popup.provider = Some(i);
        self.popup.state = PopState::Shown;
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
        }
    }

    fn hide_popup(&mut self, animate: bool) {
        if self.popup.state == PopState::Hidden {
            return;
        }
        // SAFETY: timers/animations on our windows.
        unsafe {
            let _ = KillTimer(Some(self.ring_hwnd), T_MINUTE);
            if animate && self.motion_enabled() && self.popup.state == PopState::Shown {
                let (o0, z0) = (self.popup.opacity.value(), self.popup.zoom.value());
                self.popup.opacity = Tween::with(o0, 0.0, CLOSE, SMOOTH_IN);
                self.popup.zoom = Tween::with(z0, CLOSE_SCALE_TO, CLOSE, SMOOTH_IN);
                self.apply_popup_anim();
                let _ = self.gfx.dcomp.Commit();
                self.popup.state = PopState::Hiding;
                SetTimer(
                    Some(self.ring_hwnd),
                    T_HIDE_DONE,
                    CLOSE.as_millis() as u32 + 20,
                    None,
                );
            } else {
                self.finish_hide();
            }
        }
        self.render_rings();
    }

    fn finish_hide(&mut self) {
        // A true hide: no zero-opacity layer left for the compositor (UI_DESIGN).
        // SAFETY: our windows.
        unsafe {
            let _ = KillTimer(Some(self.ring_hwnd), T_HIDE_DONE);
            let _ = ShowWindow(self.popup.hwnd, SW_HIDE);
            let _ = self.popup.effect.SetOpacity2(0.0);
            let _ = self.gfx.dcomp.Commit();
        }
        self.popup.opacity = Tween::settled(0.0);
        self.popup.zoom = Tween::settled(OPEN_SCALE_FROM);
        self.popup.state = PopState::Hidden;
        self.popup.provider = None;
        self.over_popup = false;
        self.pin_pressed = None;
        self.render_rings();
    }

    /// Pointer left both surfaces long enough: restore the pin or dismiss.
    fn on_grace_expired(&mut self) {
        if self.hover.is_some() || self.over_popup || self.menu.visible {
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
        // SAFETY: timer on our window.
        unsafe {
            let _ = KillTimer(Some(self.ring_hwnd), T_DISMISS);
        }
    }

    /// Visible minute labels update on minute boundaries only while details are open.
    fn schedule_minute(&self) {
        let ms = 60_000 - (self.now().0.rem_euclid(60_000)) as u32 + 50;
        // SAFETY: timer on our window.
        unsafe {
            SetTimer(Some(self.ring_hwnd), T_MINUTE, ms, None);
        }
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

    fn set_theme(&mut self, kind: ThemeKind) {
        self.theme = Theme::new(kind, system_dark());
        self.apply_glass();
        self.render_rings();
        if let (PopState::Shown, Some(i)) = (self.popup.state, self.popup.provider) {
            self.show_popup(i);
        }
    }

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

    fn menu_rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if self.live {
            let busy = self.codex_busy.load(Ordering::SeqCst);
            rows.push(Row::Item {
                icon: '\u{E72C}',
                label: if busy {
                    "Refreshing Codex…".into()
                } else {
                    "Refresh Codex".into()
                },
                action: Action::RefreshCodex,
                enabled: !busy,
                toggle: None,
                danger: false,
            });
            rows.push(Row::Item {
                icon: '\u{E72C}',
                label: if self.claude_busy {
                    "Refreshing Claude…"
                } else {
                    "Refresh Claude"
                }
                .into(),
                action: Action::RefreshClaude,
                enabled: !self.claude_busy,
                toggle: None,
                danger: false,
            });
            rows.push(Row::Note(self.claude_note.into()));
        } else {
            rows.push(Row::Item {
                icon: '\u{E72C}',
                label: "Simulate a new reading".into(),
                action: Action::Simulate,
                enabled: true,
                toggle: None,
                danger: false,
            });
        }
        rows.push(Row::Separator);
        rows.push(Row::Label("Widget size".into()));
        rows.push(Row::Segmented {
            options: SIZES
                .into_iter()
                .map(|n| (n.to_string(), Action::Size(n), self.ring_size == n as f32))
                .collect(),
        });
        rows.push(Row::Label("Appearance".into()));
        let k = self.theme.kind;
        rows.push(Row::Segmented {
            options: vec![
                (
                    "Light".into(),
                    Action::Theme(ThemeKind::Light),
                    k == ThemeKind::Light,
                ),
                (
                    "Dark".into(),
                    Action::Theme(ThemeKind::Dark),
                    k == ThemeKind::Dark,
                ),
                (
                    "Glass".into(),
                    Action::Theme(ThemeKind::Glass),
                    k == ThemeKind::Glass,
                ),
            ],
        });
        if k == ThemeKind::Glass && !self.popup.glass_ok {
            rows.push(Row::Note("Glass unavailable here · tinted fallback".into()));
        }
        rows.push(Row::Item {
            icon: '\u{E916}',
            label: "Reduce motion".into(),
            action: Action::ToggleMotion,
            enabled: true,
            toggle: Some(self.reduce_motion_user),
            danger: false,
        });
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

    fn open_menu(&mut self) {
        let s = self.dpi() / 96.0;
        let m = paint::shadow_margin(&self.theme);
        self.menu.rows = self.menu_rows();
        self.menu.hover = None;
        let w_px = ((menu::MENU_W + 2.0 * m) * s).round() as i32;
        let h_px = ((menu::height(&self.menu.rows) + 2.0 * m) * s).round() as i32;
        self.menu.size_px = (w_px, h_px);
        let mut pt = POINT::default();
        // SAFETY: cursor query.
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        // Open toward the screen interior from the cursor.
        let work = self.work_area();
        let mpx = (m * s).round() as i32;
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
        self.render_menu();
        let motion = self.motion_enabled();
        // SAFETY: show and activate our own menu window (keyboard + outside-click close).
        unsafe {
            let dev = &self.gfx.dcomp;
            let _ = self.menu.scale.SetCenterX2(cx);
            let _ = self.menu.scale.SetCenterY2(cy);
            if motion {
                let fade = Tween::with(0.0, 1.0, MENU_OPEN, SMOOTH_OUT);
                let zoom = Tween::with(0.94, 1.0, MENU_OPEN, SMOOTH_OUT);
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

    fn close_menu(&mut self) {
        if !self.menu.visible {
            return;
        }
        self.menu.visible = false;
        // SAFETY: our window.
        unsafe {
            let _ = ShowWindow(self.menu.hwnd, SW_HIDE);
        }
        if !self.over_popup && self.hover.is_none() {
            self.arm_grace();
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
            Action::RefreshCodex => {
                refresh_codex(
                    self.ring_hwnd.0 as isize,
                    self.mailbox.clone(),
                    self.codex_busy.clone(),
                );
            }
            Action::Size(n) => self.resize_stack(n),
            Action::Theme(k) => self.set_theme(k),
            Action::ToggleMotion => self.reduce_motion_user = !self.reduce_motion_user,
            Action::Simulate => {
                if let Some(mut o) = self.providers[1].observation().cloned() {
                    for w in o.windows.iter_mut() {
                        if w.kind == WindowKind::FiveHour {
                            w.used_percent = if w.used_percent >= 93.0 {
                                12.0
                            } else {
                                w.used_percent + 7.0
                            };
                        }
                    }
                    o.observed_at = Some(self.now());
                    self.accept(1, Feed::Ready(o));
                }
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
                    if !d.active && ((sp.x - d.start.x).abs() > cx || (sp.y - d.start.y).abs() > cy)
                    {
                        d.active = true;
                    }
                    if d.active {
                        let (nx, ny) =
                            (d.origin.x + sp.x - d.start.x, d.origin.y + sp.y - d.start.y);

                        // Follow the pointer directly; details hide, rings settle.
                        // SAFETY: our window.
                        unsafe {
                            let _ = SetWindowPos(
                                hwnd,
                                None,
                                nx,
                                ny,
                                0,
                                0,
                                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                            );
                        }
                        if a.popup.state != PopState::Hidden {
                            a.finish_hide();
                        }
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
                a.set_hover(None);

                a.arm_grace();
            });
        }
        WM_LBUTTONDOWN => {
            with_app(|a| {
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
                    // Clamp the group once at release.
                    let r = a.ring_rect();
                    let work = a.work_area();
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    let x = r.left.clamp(work.left, work.right - w);
                    let y = r.top.clamp(work.top, work.bottom - h);
                    // SAFETY: our window.
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            x,
                            y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                    if let Some(p) = a.pinned {
                        a.show_popup(p);
                    }
                } else if let Some(i) = d.index
                    && a.hit(lparam_pt(lp)) == Some(i)
                {
                    a.cancel_grace();
                    a.show_popup(i);
                }
            });
        }
        WM_CAPTURECHANGED => {
            with_app(|a| {
                // Capture loss cancels an unfinished drag.
                if let Some(d) = a.drag.take()
                    && d.active
                {
                    // SAFETY: our window.
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            d.origin.x,
                            d.origin.y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
            });
        }
        WM_RBUTTONUP => {
            with_app(|a| a.open_menu());
        }
        WM_TIMER => {
            with_app(|a| match wp.0 {
                T_CLAUDE => a.refresh_claude(),
                T_DISMISS => {
                    a.cancel_grace();
                    a.on_grace_expired();
                }
                T_HIDE_DONE => a.finish_hide(),
                T_MINUTE => {
                    if let (PopState::Shown, Some(i)) = (a.popup.state, a.popup.provider) {
                        a.show_popup(i);
                    } else {
                        kill(hwnd, T_MINUTE);
                    }
                }
                T_EXPIRY => {
                    a.render_rings();
                    if let (PopState::Shown, Some(i)) = (a.popup.state, a.popup.provider) {
                        a.show_popup(i);
                    }
                    a.schedule_expiry();
                }
                _ => {}
            });
        }
        WM_CLAUDE_OK | WM_CLAUDE_FAILED | WM_CLAUDE_UNCHANGED => {
            with_app(|a| {
                a.claude_busy = false;
                a.claude_note = match msg {
                    WM_CLAUDE_OK => "Claude updated · every 5 min",
                    WM_CLAUDE_UNCHANGED => "No newer Claude data · every 5 min",
                    _ => "Claude check failed · retry in 5 min",
                };
                if a.menu.visible {
                    a.menu.rows = a.menu_rows();
                    a.render_menu();
                }
            });
        }
        WM_APP_DATA => {
            with_app(|a| {
                let items: Vec<(usize, Feed)> = std::mem::take(&mut *a.mailbox.lock().unwrap());
                for (i, f) in items {
                    a.accept(i, f);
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
                for r in a.rings.iter_mut() {
                    r.surface = None;
                }
                a.layout_rings();
                a.render_rings();
                if a.popup.state != PopState::Hidden {
                    a.finish_hide();
                }
            });
        }
        WM_SETTINGCHANGE => {
            with_app(|a| {
                let k = a.theme.kind;
                a.set_theme(k);
            });
        }
        WM_DESTROY => {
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
        WM_RBUTTONUP => {
            with_app(|a| a.open_menu());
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
                let h = menu::hit(&a.menu.rows, m, pt.x as f32 / s, pt.y as f32 / s);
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
                if let Some(t) = menu::hit(&a.menu.rows, m, pt.x as f32 / s, pt.y as f32 / s)
                    && let Some(act) = menu::action(&a.menu.rows, t)
                {
                    a.close_menu();
                    a.perform(act);
                }
            });
        }
        WM_ACTIVATE => {
            if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE {
                with_app(|a| a.close_menu());
            }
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
                    a.close_menu();
                    a.perform(act);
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
    #[ignore = "requires an interactive Windows desktop"]
    fn demo_window_controls() {
        create_app(
            Gfx::new(true).unwrap(),
            Theme::new(ThemeKind::Dark, true),
            model::demo(SystemClock::new().now_utc()),
            false,
        )
        .unwrap();
        let (ring, popup) = with_app(|a| {
            a.reduce_motion_user = true;
            a.perform(Action::RefreshClaude);
            assert!(!a.claude_busy);
            a.live = true;
            a.claude_busy = true;
            a.perform(Action::RefreshClaude);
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
            for n in SIZES {
                a.perform(Action::Size(n));
                let s = a.dpi() / 96.0;
                let rect = a.ring_rect();
                assert_eq!(
                    rect.right - rect.left,
                    ((n as f32 + 2.0 * STACK_PAD) * s).round() as i32
                );
                for i in 0..2 {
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
        ring_proc(ring, WM_MOUSEMOVE, WPARAM(0), pt);
        with_app(|a| {
            assert_eq!(a.hover, Some(0));
            assert_eq!(a.popup.state, PopState::Hidden);
        })
        .unwrap();
        ring_proc(ring, WM_LBUTTONDOWN, WPARAM(0), pt);
        ring_proc(ring, WM_LBUTTONUP, WPARAM(0), pt);
        let button = with_app(|a| {
            assert_eq!(a.popup.provider, Some(0));
            assert_eq!(a.pinned, None);
            let s = a.dpi() / 96.0;
            let m = paint::shadow_margin(&a.theme);
            let x = ((m + 285.0) * s) as isize;
            let y = a.popup.size_px.1 as isize - ((m + 31.0) * s) as isize;
            LPARAM(x | (y << 16))
        })
        .unwrap();
        for expected in [Some(0), None] {
            popup_proc(popup, WM_LBUTTONDOWN, WPARAM(0), button);
            popup_proc(popup, WM_LBUTTONUP, WPARAM(0), button);
            with_app(|a| assert_eq!(a.pinned, expected)).unwrap();
        }
        with_app(|a| a.perform(Action::Quit)).unwrap();
    }
}
