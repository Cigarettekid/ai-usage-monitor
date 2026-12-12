//! I-004 disposable native widget spike (not production code).
//!
//! Win32 + DirectComposition + Direct2D/DirectWrite. Two top-level, never-activating
//! windows: the ring stack and the detail popup. Event-driven: the message loop
//! blocks in `GetMessageW`; timers exist only while something is pending.
//!
//! Usage: aum-widget-spike [--demo] [--theme light|dark|glass] [--open N [--pin]] [--gpu] [--bench FILE]
//!   default renders with WARP (software): same speed here, ~50 MB less memory (I-004)
//!   default: live data via the read-only I-001 readers (Claude cache, Codex app server)

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gfx;
mod localtime;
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
    IDCompositionEffectGroup, IDCompositionSurface, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dwm::{
    DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DwmExtendFrameIntoClientArea,
    DwmSetWindowAttribute,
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
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

use crate::gfx::Gfx;
use crate::model::{Feed, ProviderView};
use crate::motion::Tween;
use crate::paint::{Painter, PopupSpec, RING_GAP, RING_SIZE, RingSpec, Theme, ThemeKind};

const WM_APP_DATA: u32 = WM_APP + 1;
const T_DWELL: usize = 1;
const T_DISMISS: usize = 2;
const T_HIDE_DONE: usize = 3;
const T_RING_ANIM: usize = 4;
const T_MINUTE: usize = 5;
const T_EXPIRY: usize = 6;

const REVEAL: Duration = Duration::from_millis(160);
const DISMISS: Duration = Duration::from_millis(110);
const SWITCH: Duration = Duration::from_millis(100);
const RING_EASE: Duration = Duration::from_millis(180);
const HOVER_DWELL_MS: u32 = 200;
const GRACE_MS: u32 = 300;
const INSET: f32 = 16.0;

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

struct Popup {
    hwnd: HWND,
    comp: Comp,
    effect: IDCompositionEffectGroup,
    shell: IDCompositionVisual,
    content: IDCompositionVisual,
    content_effect: IDCompositionEffectGroup,
    size_px: (i32, i32),
    shell_key: Option<(i32, i32, ThemeKind, bool)>,
    provider: Option<usize>,
    state: PopState,
    opacity: Tween,
    offset: Tween,
    dir: f32,
    glass_ok: bool,
}

struct Drag {
    index: Option<usize>,
    start: POINT,
    origin: POINT,
    active: bool,
}

struct App {
    gfx: Gfx,
    clock: SystemClock,
    theme: Theme,
    reduce_motion_user: bool,
    providers: Vec<ProviderView>,
    displayed: Vec<[Tween; 2]>,
    ring_hwnd: HWND,
    ring_comp: Comp,
    ring_surface: Option<IDCompositionSurface>,
    popup: Popup,
    hover: Option<usize>,
    over_popup: bool,
    pending_show: Option<usize>,
    pinned: Option<usize>,
    drag: Option<Drag>,
    live: bool,
    mailbox: Mailbox,
    codex_busy: Arc<AtomicBool>,
    started: Instant,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let theme_arg = args
        .windows(2)
        .find(|w| w[0] == "--theme")
        .map(|w| w[1].clone());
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
    let kind = match theme_arg.as_deref() {
        Some("light") => ThemeKind::Light,
        Some("dark") => ThemeKind::Dark,
        Some("glass") => ThemeKind::Glass,
        _ => {
            if system_dark {
                ThemeKind::Dark
            } else {
                ThemeKind::Light
            }
        }
    };
    let clock = SystemClock::new();
    let now = clock.now_utc();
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
    }
    // Measurement aid: time popup layout + draw + commit, write results, quit.
    if let Some(path) = args
        .windows(2)
        .find(|w| w[0] == "--bench")
        .map(|w| w[1].clone())
    {
        let report = with_app(|a| {
            let mut out = String::new();
            for i in 0..a.providers.len() {
                let mut samples = Vec::new();
                for _ in 0..40 {
                    a.finish_hide();
                    let t0 = Instant::now();
                    a.show_popup(i);
                    // SAFETY: wait so the measurement includes compositor acceptance.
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
            out += &a.memory_line();
            out
        })
        .unwrap_or_default();
        let _ = std::fs::write(&path, report);
        return;
    }
    // Review aid: open (and optionally pin) details at startup without pointer input.
    if let Some(i) = args
        .windows(2)
        .find(|w| w[0] == "--open")
        .and_then(|w| w[1].parse::<usize>().ok())
    {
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
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> windows::core::Result<HWND> {
    // SAFETY: window creation with registered class.
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            class,
            title,
            WS_POPUP,
            x,
            y,
            w,
            h,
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

fn stack_height(n: usize) -> f32 {
    n as f32 * RING_SIZE + (n.saturating_sub(1)) as f32 * RING_GAP
}

fn create_app(
    gfx: Gfx,
    theme: Theme,
    providers: Vec<ProviderView>,
    live: bool,
) -> windows::core::Result<()> {
    register(w!("AumSpikeRings"), Some(ring_proc))?;
    register(w!("AumSpikePopup"), Some(popup_proc))?;
    // Top right of the primary work area with a 16 DIP inset.
    // SAFETY: monitor queries.
    let (x, y, w, h) = unsafe {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let s = dx as f32 / 96.0;
        let w = (RING_SIZE * s).round() as i32;
        let h = (stack_height(providers.len()) * s).round() as i32;
        let x = mi.rcWork.right - (INSET * s).round() as i32 - w;
        let y = mi.rcWork.top + (INSET * s).round() as i32;
        (x, y, w, h)
    };
    let ring_hwnd = create_window(w!("AumSpikeRings"), w!("AI Usage Monitor"), x, y, w, h)?;
    let popup_hwnd = create_window(w!("AumSpikePopup"), w!("AI Usage details"), x, y, 10, 10)?;
    let ring_comp = comp_for(&gfx, ring_hwnd)?;
    let pc = comp_for(&gfx, popup_hwnd)?;
    // SAFETY: visual tree construction.
    let popup = unsafe {
        let effect = gfx.dcomp.CreateEffectGroup()?;
        pc.root.SetEffect(&effect)?;
        let shell = gfx.dcomp.CreateVisual()?;
        let content = gfx.dcomp.CreateVisual()?;
        let content_effect = gfx.dcomp.CreateEffectGroup()?;
        content.SetEffect(&content_effect)?;
        pc.root.AddVisual(&shell, false, None)?;
        pc.root.AddVisual(&content, true, &shell)?;
        Popup {
            hwnd: popup_hwnd,
            comp: pc,
            effect,
            shell,
            content,
            content_effect,
            size_px: (0, 0),
            shell_key: None,
            provider: None,
            state: PopState::Hidden,
            opacity: Tween::settled(0.0),
            offset: Tween::settled(0.0),
            dir: 1.0,
            glass_ok: false,
        }
    };
    let n = providers.len();
    let app = App {
        gfx,
        clock: SystemClock::new(),
        theme,
        reduce_motion_user: false,
        providers,
        displayed: vec![[Tween::settled(0.0), Tween::settled(0.0)]; n],
        ring_hwnd,
        ring_comp,
        ring_surface: None,
        popup,
        hover: None,
        over_popup: false,
        pending_show: None,
        pinned: None,
        drag: None,
        live,
        mailbox: Arc::new(Mutex::new(Vec::new())),
        codex_busy: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
    };
    APP.with(|a| *a.borrow_mut() = Some(app));
    with_app(|app| {
        for i in 0..app.providers.len() {
            app.snap_ring(i);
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

fn post_data(hwnd: isize) {
    // SAFETY: posting to our own window; the handle is only used as a message target.
    unsafe {
        let _ = PostMessageW(
            Some(HWND(hwnd as *mut _)),
            WM_APP_DATA,
            WPARAM(0),
            LPARAM(0),
        );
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
        post_data(hwnd);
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
                    post_data(hwnd);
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
        post_data(hwnd);
    });
}

// ---------------- app behavior ----------------

impl App {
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

    fn targets(&self, i: usize) -> [Option<f32>; 2] {
        let now = self.now();
        let Some(o) = self.providers[i].observation() else {
            return [None, None];
        };
        let f = |k: &WindowKind| {
            o.window(k).map(|w| {
                let _ = now;
                (w.used_percent / 100.0) as f32
            })
        };
        [f(&WindowKind::FiveHour), f(&WindowKind::Weekly)]
    }

    fn snap_ring(&mut self, i: usize) {
        let t = self.targets(i);
        self.displayed[i] = [
            Tween::settled(t[0].unwrap_or(0.0)),
            Tween::settled(t[1].unwrap_or(0.0)),
        ];
    }

    /// New data: ease only for a fresh, comparable reading in the same cycle;
    /// snap on first reading, reset, identity change or unavailability.
    fn accept(&mut self, i: usize, feed: Feed) {
        let old = self.providers[i].observation().cloned();
        self.providers[i].feed = feed;
        let new = self.providers[i].observation().cloned();
        let comparable = match (&old, &new) {
            (Some(a), Some(b)) => {
                a.account_ref == b.account_ref
                    && [WindowKind::FiveHour, WindowKind::Weekly].iter().all(|k| {
                        a.window(k).map(|w| w.resets_at) == b.window(k).map(|w| w.resets_at)
                    })
            }
            _ => false,
        };
        if comparable && self.motion_enabled() {
            let t = self.targets(i);
            for (k, slot) in self.displayed[i].iter_mut().enumerate() {
                let cur = slot.value();
                *slot = Tween::new(cur, t[k].unwrap_or(0.0), RING_EASE);
            }
            // SAFETY: timer on our window, killed when the ease completes.
            unsafe {
                SetTimer(Some(self.ring_hwnd), T_RING_ANIM, 15, None);
            }
        } else {
            self.snap_ring(i);
        }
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
        let shown = &self.displayed[i];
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
            freshness: model::freshness(v, now),
            outer_awaiting: awaiting(&WindowKind::FiveHour),
            inner_awaiting: awaiting(&WindowKind::Weekly),
            selected: self.popup.state == PopState::Shown && self.popup.provider == Some(i),
            pinned: self.pinned == Some(i),
        }
    }

    fn render_rings(&mut self) {
        let dpi = self.dpi();
        let s = dpi / 96.0;
        let w = (RING_SIZE * s).round() as u32;
        let h = (stack_height(self.providers.len()) * s).round() as u32;
        let specs: Vec<RingSpec> = (0..self.providers.len())
            .map(|i| self.ring_spec(i))
            .collect();
        let theme = self.theme;
        let Ok(surface) = self
            .ring_surface
            .clone()
            .map_or_else(|| self.gfx.surface(w, h), Ok)
        else {
            return;
        };
        let gfx = &self.gfx;
        let _ = gfx.draw(&surface, dpi, |dc| {
            let p = Painter { dc, gfx };
            for (i, spec) in specs.iter().enumerate() {
                paint::draw_ring(&p, &theme, i as f32 * (RING_SIZE + RING_GAP), spec);
            }
        });
        // SAFETY: visual tree update + commit.
        unsafe {
            let _ = self.ring_comp.root.SetContent(&surface);
            let _ = self.gfx.dcomp.Commit();
        }
        self.ring_surface = Some(surface);
    }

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

    fn hit(&self, y_px: i32) -> Option<usize> {
        let s = self.dpi() / 96.0;
        let y = y_px as f32 / s;
        let pitch = RING_SIZE + RING_GAP;
        let i = (y / pitch).floor();
        if i < 0.0 || (i as usize) >= self.providers.len() || y - i * pitch > RING_SIZE {
            return None;
        }
        Some(i as usize)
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

    fn show_popup(&mut self, i: usize) {
        let dpi = self.dpi();
        let s = dpi / 96.0;
        let theme = self.theme;
        let m = paint::shadow_margin(&theme);
        let now = self.now();
        let pinned = self.pinned == Some(i);
        let h_dip = {
            let spec = PopupSpec {
                view: &self.providers[i],
                now,
                pinned,
            };
            paint::popup_height(&spec)
        };
        let (w_px, h_px) = (
            ((paint::POPUP_W + 2.0 * m) * s).round() as i32,
            ((h_dip + 2.0 * m) * s).round() as i32,
        );

        // Anchor left of the stack at the selected ring; flip right, then clamp.
        let rr = self.ring_rect();
        let work = self.work_area();
        let ring_top = rr.top + ((i as f32 * (RING_SIZE + RING_GAP)) * s).round() as i32;
        let gap = (8.0 * s).round() as i32;
        let mpx = (m * s).round() as i32;
        let mut dir = 1.0; // content slides from the icon side (right) toward the anchor
        let mut x = rr.left - gap - (w_px - mpx);
        if x + mpx < work.left {
            x = rr.right + gap - mpx;
            dir = -1.0;
        }
        let y = (ring_top - mpx).clamp(
            work.top - mpx,
            (work.bottom - h_px + mpx).max(work.top - mpx),
        );

        // Lay out at final size before the first frame.
        let resized = self.popup.size_px != (w_px, h_px);
        let shell_key = (w_px, h_px, theme.kind, theme.dark);
        let gfx = &self.gfx;
        if resized || self.popup.shell_key != Some(shell_key) {
            if let Ok(surf) = gfx.surface(w_px as u32, h_px as u32) {
                let (wd, hd) = (w_px as f32 / s, h_px as f32 / s);
                let _ = gfx.draw(&surf, dpi, |dc| {
                    paint::draw_shell(&Painter { dc, gfx }, &theme, wd, hd)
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
                paint::draw_content(&Painter { dc, gfx }, &theme, &spec)
            });
            // SAFETY: visual update.
            unsafe {
                let _ = self.popup.content.SetContent(&surf);
            }
        }
        self.popup.size_px = (w_px, h_px);

        let motion = self.motion_enabled();
        let switching = self.popup.state == PopState::Shown && self.popup.provider != Some(i);
        let shift = 6.0 * s * dir;
        // SAFETY: window placement without activation + compositor animations.
        unsafe {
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
                    self.popup.offset = Tween::settled(0.0);
                    let _ = self.popup.effect.SetOpacity2(1.0);
                    let _ = self.popup.comp.root.SetOffsetX2(0.0);
                    let _ = self.popup.content_effect.SetOpacity2(1.0);
                }
                (PopState::Shown, true) => {
                    if switching {
                        // Replace provider and values together: 100 ms reveal of new content only.
                        let t = Tween::new(0.0, 1.0, SWITCH);
                        if let Ok(a) = t.to_dcomp(dev) {
                            let _ = self.popup.content_effect.SetOpacity(&a);
                        }
                    }
                }
                (PopState::Hidden | PopState::Hiding, true) => {
                    // Retarget from the current visual state (reverse mid-fade smoothly).
                    let (o0, x0) = if self.popup.state == PopState::Hidden {
                        (0.0, shift)
                    } else {
                        (self.popup.opacity.value(), self.popup.offset.value())
                    };
                    let dur = REVEAL.mul_f32((1.0 - o0).clamp(0.25, 1.0));
                    self.popup.opacity = Tween::new(o0, 1.0, dur);
                    self.popup.offset = Tween::new(x0, 0.0, dur);
                    let _ = self.popup.content_effect.SetOpacity2(1.0);
                    if let Ok(a) = self.popup.opacity.to_dcomp(dev) {
                        let _ = self.popup.effect.SetOpacity(&a);
                    }
                    if let Ok(a) = self.popup.offset.to_dcomp(dev) {
                        let _ = self.popup.comp.root.SetOffsetX(&a);
                    }
                }
            }
            let _ = dev.Commit();
        }
        self.popup.dir = dir;
        self.popup.provider = Some(i);
        self.popup.state = PopState::Shown;
        self.render_rings();
        self.schedule_minute();
    }

    fn hide_popup(&mut self, animate: bool) {
        if self.popup.state == PopState::Hidden {
            return;
        }
        // SAFETY: timers/animations on our windows.
        unsafe {
            let _ = KillTimer(Some(self.ring_hwnd), T_MINUTE);
            if animate && self.motion_enabled() && self.popup.state == PopState::Shown {
                let s = self.dpi() / 96.0;
                let o0 = self.popup.opacity.value();
                let x0 = self.popup.offset.value();
                self.popup.opacity = Tween::new(o0, 0.0, DISMISS);
                self.popup.offset = Tween::new(x0, 6.0 * s * self.popup.dir, DISMISS);
                let dev = &self.gfx.dcomp;
                if let Ok(a) = self.popup.opacity.to_dcomp(dev) {
                    let _ = self.popup.effect.SetOpacity(&a);
                }
                if let Ok(a) = self.popup.offset.to_dcomp(dev) {
                    let _ = self.popup.comp.root.SetOffsetX(&a);
                }
                let _ = dev.Commit();
                self.popup.state = PopState::Hiding;
                SetTimer(
                    Some(self.ring_hwnd),
                    T_HIDE_DONE,
                    DISMISS.as_millis() as u32 + 20,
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
        self.popup.offset = Tween::settled(0.0);
        self.popup.state = PopState::Hidden;
        self.popup.provider = None;
        self.render_rings();
    }

    /// Pointer left both surfaces long enough: restore the pin or dismiss.
    fn on_grace_expired(&mut self) {
        if self.hover.is_some() || self.over_popup {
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

    fn memory_line(&self) -> String {
        let mut c = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        // SAFETY: query of our own process into a sized struct.
        unsafe {
            let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut _, c.cb);
        }
        format!(
            "This process: {:.1} MB working set · {:.1} MB private · up {}",
            c.WorkingSetSize as f64 / 1_048_576.0,
            c.PrivateUsage as f64 / 1_048_576.0,
            model::short_span(aum_domain::Millis(self.started.elapsed().as_millis() as i64))
        )
    }
}

// ---------------- menu ----------------

const M_REFRESH: usize = 1;
const M_LIGHT: usize = 10;
const M_DARK: usize = 11;
const M_GLASS: usize = 12;
const M_MOTION: usize = 20;
const M_SIMULATE: usize = 30;
const M_QUIT: usize = 99;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn open_menu(owner: HWND) {
    // Build while borrowed; run the modal loop with no borrow held.
    let Some((live, busy, kind, reduce, glass_ok, mem)) = with_app(|a| {
        (
            a.live,
            a.codex_busy.load(Ordering::SeqCst),
            a.theme.kind,
            a.reduce_motion_user,
            a.popup.glass_ok,
            a.memory_line(),
        )
    }) else {
        return;
    };
    // SAFETY: menu lifetime is local; destroyed below.
    let cmd = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let add = |flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
            let t = wide(text);
            let _ = AppendMenuW(menu, flags, id, PCWSTR(t.as_ptr()));
        };
        if live {
            add(
                if busy { MF_GRAYED } else { MF_STRING },
                M_REFRESH,
                if busy {
                    "Refreshing Codex…"
                } else {
                    "Refresh Codex now"
                },
            );
            add(
                MF_GRAYED,
                0,
                "Claude refreshes when Claude Code updates (open /usage)",
            );
        } else {
            add(MF_STRING, M_SIMULATE, "Simulate a new reading (demo)");
        }
        add(MF_SEPARATOR, 0, "");
        let chk = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        add(MF_STRING | chk(kind == ThemeKind::Light), M_LIGHT, "Light");
        add(MF_STRING | chk(kind == ThemeKind::Dark), M_DARK, "Dark");
        add(
            MF_STRING | chk(kind == ThemeKind::Glass),
            M_GLASS,
            if kind == ThemeKind::Glass && !glass_ok {
                "Frosted glass (unavailable: tinted fallback)"
            } else {
                "Frosted glass"
            },
        );
        add(MF_SEPARATOR, 0, "");
        add(MF_STRING | chk(reduce), M_MOTION, "Reduce motion");
        add(MF_SEPARATOR, 0, "");
        add(MF_GRAYED, 0, &mem);
        add(MF_SEPARATOR, 0, "");
        add(MF_STRING, M_QUIT, "Quit");
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(owner);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            None,
            owner,
            None,
        );
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        cmd.0 as usize
    };
    match cmd {
        M_QUIT => {
            // SAFETY: closing our own window ends the loop.
            with_app(|a| unsafe {
                let _ = DestroyWindow(a.popup.hwnd);
                let _ = DestroyWindow(a.ring_hwnd);
            });
        }
        M_REFRESH => {
            if let Some((h, mb, b)) = with_app(|a| {
                (
                    a.ring_hwnd.0 as isize,
                    a.mailbox.clone(),
                    a.codex_busy.clone(),
                )
            }) {
                refresh_codex(h, mb, b);
            }
        }
        M_LIGHT => {
            with_app(|a| a.set_theme(ThemeKind::Light));
        }
        M_DARK => {
            with_app(|a| a.set_theme(ThemeKind::Dark));
        }
        M_GLASS => {
            with_app(|a| a.set_theme(ThemeKind::Glass));
        }
        M_MOTION => {
            with_app(|a| a.reduce_motion_user = !a.reduce_motion_user);
        }
        M_SIMULATE => {
            with_app(|a| {
                if let Some(mut o) = a.providers[1].observation().cloned() {
                    for w in o.windows.iter_mut() {
                        if w.kind == WindowKind::FiveHour {
                            w.used_percent = if w.used_percent >= 93.0 {
                                12.0
                            } else {
                                w.used_percent + 7.0
                            };
                        }
                    }
                    o.observed_at = Some(a.now());
                    a.accept(1, Feed::Ready(o));
                }
            });
        }
        _ => {}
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

extern "system" fn ring_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let handled = match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => with_app(|a| {
            track_leave(hwnd);
            a.cancel_grace();
            let pt = lparam_pt(lp);
            if let Some(d) = a.drag.as_mut() {
                let mut sp = POINT::default();
                // SAFETY: cursor query.
                unsafe {
                    let _ = GetCursorPos(&mut sp);
                }
                // SAFETY: metrics query.
                let (cx, cy) =
                    unsafe { (GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG)) };
                if !d.active && ((sp.x - d.start.x).abs() > cx || (sp.y - d.start.y).abs() > cy) {
                    d.active = true;
                }
                if d.active {
                    let (nx, ny) = (d.origin.x + sp.x - d.start.x, d.origin.y + sp.y - d.start.y);
                    // Follow the pointer directly; details hide and transitions cancel.
                    a.pending_show = None;
                    // SAFETY: our windows.
                    unsafe {
                        let _ = KillTimer(Some(hwnd), T_DWELL);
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
            let idx = a.hit(pt.y);
            if idx != a.hover {
                a.hover = idx;
                // SAFETY: timer on our window.
                unsafe {
                    let _ = KillTimer(Some(hwnd), T_DWELL);
                    if let Some(i) = idx
                        && !(a.popup.state == PopState::Shown && a.popup.provider == Some(i))
                    {
                        a.pending_show = Some(i);
                        SetTimer(Some(hwnd), T_DWELL, HOVER_DWELL_MS, None);
                    }
                }
                if idx.is_none() {
                    a.arm_grace();
                }
            }
        }),
        WM_MOUSELEAVE => with_app(|a| {
            a.hover = None;
            a.pending_show = None;
            // SAFETY: timer on our window.
            unsafe {
                let _ = KillTimer(Some(hwnd), T_DWELL);
            }
            a.arm_grace();
        }),
        WM_LBUTTONDOWN => with_app(|a| {
            let mut sp = POINT::default();
            // SAFETY: capture for press/drag/click disambiguation.
            unsafe {
                let _ = GetCursorPos(&mut sp);
                SetCapture(hwnd);
            }
            let r = a.ring_rect();
            a.drag = Some(Drag {
                index: a.hit(lparam_pt(lp).y),
                start: sp,
                origin: POINT {
                    x: r.left,
                    y: r.top,
                },
                active: false,
            });
        }),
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
                    && a.hit(lparam_pt(lp).y) == Some(i)
                {
                    // Click without drag: toggle the pin.
                    if a.pinned == Some(i) {
                        a.pinned = None;
                    } else {
                        a.pinned = Some(i);
                    }
                    a.pending_show = None;
                    // SAFETY: timer on our window.
                    unsafe {
                        let _ = KillTimer(Some(hwnd), T_DWELL);
                    }
                    a.show_popup(i);
                }
            })
        }
        WM_CAPTURECHANGED => with_app(|a| {
            // Capture loss cancels activation (a drag already moved stays where it is).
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
        }),
        WM_RBUTTONUP => {
            open_menu(hwnd);
            Some(())
        }
        WM_TIMER => with_app(|a| match wp.0 {
            T_DWELL => {
                // SAFETY: one-shot.
                unsafe {
                    let _ = KillTimer(Some(hwnd), T_DWELL);
                }
                if let Some(i) = a.pending_show.take()
                    && a.hover == Some(i)
                {
                    a.show_popup(i);
                }
            }
            T_DISMISS => {
                a.cancel_grace();
                a.on_grace_expired();
            }
            T_HIDE_DONE => a.finish_hide(),
            T_RING_ANIM => {
                let done = a.displayed.iter().all(|d| d.iter().all(|t| t.done()));
                a.render_rings();
                if done {
                    // SAFETY: stop frames when settled.
                    unsafe {
                        let _ = KillTimer(Some(hwnd), T_RING_ANIM);
                    }
                }
            }
            T_MINUTE => {
                if let (PopState::Shown, Some(i)) = (a.popup.state, a.popup.provider) {
                    a.show_popup(i);
                } else {
                    // SAFETY: timer on our window.
                    unsafe {
                        let _ = KillTimer(Some(hwnd), T_MINUTE);
                    }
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
        }),
        WM_APP_DATA => with_app(|a| {
            let items: Vec<(usize, Feed)> = std::mem::take(&mut *a.mailbox.lock().unwrap());
            for (i, f) in items {
                a.accept(i, f);
            }
        }),
        WM_DPICHANGED => with_app(|a| {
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
            a.ring_surface = None;
            a.render_rings();
            if a.popup.state != PopState::Hidden {
                a.finish_hide();
            }
        }),
        WM_SETTINGCHANGE => with_app(|a| {
            let k = a.theme.kind;
            a.set_theme(k);
        }),
        WM_DESTROY => {
            // SAFETY: ends the message loop.
            unsafe { PostQuitMessage(0) };
            Some(())
        }
        _ => None,
    };
    let _ = handled;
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
        WM_RBUTTONUP => open_menu(hwnd),
        _ => {}
    }
    // SAFETY: default processing.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}
