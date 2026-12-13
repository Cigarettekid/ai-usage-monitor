//! Notification-area (tray) icon: owner request 2026-12-12. The icon is a live
//! usage glyph (outer ring = Claude five hours, inner ring = Codex five hours,
//! consumed, in brand colors over grey tracks). Left-click shows or hides the
//! widget; right-click opens the options menu. Windows places new icons in the
//! hidden-icons overflow by default.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, HBITMAP,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetSystemMetrics, HICON, ICONINFO, SM_CXSMICON,
};

const CLAUDE: [f32; 3] = [217.0, 119.0, 87.0]; // #D97757
const OPENAI: [f32; 3] = [16.0, 163.0, 127.0]; // #10A37F
const TRACK: [f32; 3] = [140.0, 140.0, 140.0];

/// Straight-alpha BGRA pixels (top-down) of the usage glyph at `n`×`n`.
/// `None` draws the track only (no reading yet: never a fake 0%).
pub fn render(n: usize, outer: Option<f32>, inner: Option<f32>) -> Vec<u32> {
    let c = n as f32 / 2.0;
    let w = (n as f32 * 0.14).max(2.0); // stroke
    let r_out = c - 0.4;
    let r_in = r_out - w - (n as f32 * 0.07).max(1.0);
    let bands = [(r_out, outer, CLAUDE), (r_in, inner, OPENAI)];
    const SS: usize = 4;
    let mut px = vec![0u32; n * n];
    for y in 0..n {
        for x in 0..n {
            let (mut r, mut g, mut b, mut a) = (0.0f32, 0.0, 0.0, 0.0);
            for sy in 0..SS {
                for sx in 0..SS {
                    let dx = x as f32 + (sx as f32 + 0.5) / SS as f32 - c;
                    let dy = y as f32 + (sy as f32 + 0.5) / SS as f32 - c;
                    let d = (dx * dx + dy * dy).sqrt();
                    // Clockwise from 12 o'clock, 0..1.
                    let mut frac = dx.atan2(-dy) / std::f32::consts::TAU;
                    if frac < 0.0 {
                        frac += 1.0;
                    }
                    for (rad, val, col) in bands {
                        if d <= rad && d >= rad - w {
                            let (col, alpha) = match val {
                                Some(v) if frac < v.clamp(0.0, 1.0) => (col, 1.0),
                                _ => (TRACK, 0.55),
                            };
                            r += col[0] * alpha;
                            g += col[1] * alpha;
                            b += col[2] * alpha;
                            a += alpha;
                        }
                    }
                }
            }
            let k = (SS * SS) as f32;
            if a > 0.0 {
                let (r, g, b) = (r / a, g / a, b / a);
                let alpha = (a / k * 255.0).round().min(255.0) as u32;
                px[y * n + x] = (alpha << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
            }
        }
    }
    px
}

fn make_icon(outer: Option<f32>, inner: Option<f32>) -> Option<HICON> {
    // SAFETY: GDI objects created, used for CreateIconIndirect, then deleted.
    unsafe {
        let n = GetSystemMetrics(SM_CXSMICON).clamp(16, 64) as usize;
        let pixels = render(n, outer, inner);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: n as i32,
                biHeight: -(n as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color: HBITMAP =
            CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, n * n);
        let mask_bits = vec![0u8; n.div_ceil(16) * 2 * n];
        let mask = CreateBitmap(
            n as i32,
            n as i32,
            1,
            1,
            Some(mask_bits.as_ptr() as *const _),
        );
        let info = ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}

pub struct Tray {
    hwnd: HWND,
    callback: u32,
    icon: Option<HICON>,
    key: Option<(Option<u8>, Option<u8>, String)>,
    added: bool,
}

impl Tray {
    pub fn new(hwnd: HWND, callback: u32) -> Self {
        Self {
            hwnd,
            callback,
            icon: None,
            key: None,
            added: false,
        }
    }

    fn data(&self, tip: &str) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: self.callback,
            hIcon: self.icon.unwrap_or_default(),
            ..Default::default()
        };
        for (slot, ch) in d
            .szTip
            .iter_mut()
            .zip(tip.encode_utf16().take(127).chain(Some(0)))
        {
            *slot = ch;
        }
        d
    }

    /// Adds the icon or updates it when the rounded values or tooltip changed.
    pub fn update(&mut self, outer: Option<f32>, inner: Option<f32>, tip: &str) {
        let pct = |v: Option<f32>| v.map(|f| (f.clamp(0.0, 1.0) * 100.0).round() as u8);
        let key = (pct(outer), pct(inner), tip.to_string());
        if self.added && self.key.as_ref() == Some(&key) {
            return;
        }
        let Some(icon) = make_icon(outer, inner) else {
            return;
        };
        let old = self.icon.replace(icon);
        let d = self.data(tip);
        // SAFETY: shell call with a fully initialized struct for our window.
        unsafe {
            if self.added {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
            } else {
                self.added = Shell_NotifyIconW(NIM_ADD, &d).as_bool();
            }
            if let Some(old) = old {
                let _ = DestroyIcon(old);
            }
        }
        self.key = Some(key);
    }

    /// Explorer restarted (TaskbarCreated): add the icon again.
    pub fn readd(&mut self) {
        self.added = false;
        if let Some((o, i, tip)) = self.key.take() {
            let f = |v: Option<u8>| v.map(|p| p as f32 / 100.0);
            self.update(f(o), f(i), &tip);
        }
    }

    pub fn remove(&mut self) {
        // SAFETY: shell call for our own icon; icon handle destroyed once.
        unsafe {
            if self.added {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.data(""));
                self.added = false;
            }
            if let Some(icon) = self.icon.take() {
                let _ = DestroyIcon(icon);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(p: u32) -> u32 {
        p >> 24
    }

    #[test]
    fn glyph_shows_consumed_arcs_and_tracks() {
        let n = 32;
        let px = render(n, Some(0.25), None);
        // Outer band at 3 o'clock (frac 0.25 boundary) vs 12:30 (inside the arc).
        let top = px[n + n / 2 + 1];
        assert!(alpha(top) > 100, "outer arc near 12 o'clock is opaque");
        assert_eq!(
            top & 0x00FF_FFFF,
            0x00D9_7757 & 0x00FF_FFFF,
            "Claude orange"
        );
        let left = px[(n / 2) * n + 1];
        assert!(
            alpha(left) > 60 && alpha(left) < 200,
            "unconsumed part is grey track"
        );
        // Inner ring with no reading: track only, no green anywhere.
        assert!(px.iter().all(|p| (p & 0x00FF_FFFF) != 0x0010_A37F));
        // Center is transparent.
        assert_eq!(alpha(px[(n / 2) * n + n / 2]), 0);
    }
}
