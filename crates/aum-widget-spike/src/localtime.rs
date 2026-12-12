//! Local, user-locale reset times ("Sat 12 Dec · 2:20 PM PST") via Win32.

use aum_domain::UtcMillis;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::System::Time::{
    DYNAMIC_TIME_ZONE_INFORMATION, FileTimeToSystemTime, GetDynamicTimeZoneInformation,
    SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx,
};
use windows::core::{PCWSTR, w};

const UNIX_TO_FILETIME_100NS: i64 = 116_444_736_000_000_000;

pub fn format(t: UtcMillis) -> String {
    // SAFETY: plain Win32 calls with stack buffers we own.
    unsafe {
        let ft100 = t.0 * 10_000 + UNIX_TO_FILETIME_100NS;
        let ft = FILETIME {
            dwLowDateTime: ft100 as u32,
            dwHighDateTime: (ft100 >> 32) as u32,
        };
        let mut utc = SYSTEMTIME::default();
        if FileTimeToSystemTime(&ft, &mut utc).is_err() {
            return t.to_utc_string();
        }
        let mut tz = DYNAMIC_TIME_ZONE_INFORMATION::default();
        GetDynamicTimeZoneInformation(&mut tz);
        let mut local = SYSTEMTIME::default();
        if SystemTimeToTzSpecificLocalTimeEx(Some(&tz), &utc, &mut local).is_err() {
            return t.to_utc_string();
        }
        let date = fmt_date(&local);
        let time = fmt_time(&local);
        // Standard or daylight name, abbreviated by initials ("Pacific Standard Time" -> PST).
        let mut lft = FILETIME::default();
        let offset_min = if SystemTimeToFileTime(&local, &mut lft).is_ok() {
            let l = ((lft.dwHighDateTime as i64) << 32) | lft.dwLowDateTime as i64;
            ((l - ft100) / 600_000_000) as i32
        } else {
            -(tz.Bias + tz.StandardBias)
        };
        let std_offset = -(tz.Bias + tz.StandardBias);
        let name: &[u16] = if offset_min == std_offset || tz.DaylightDate.wMonth == 0 {
            &tz.StandardName
        } else {
            &tz.DaylightName
        };
        let name = String::from_utf16_lossy(name);
        let abbr: String = name
            .trim_end_matches('\0')
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .filter(|c| c.is_uppercase())
            .collect();
        format!("{date} · {time} {abbr}").trim_end().to_string()
    }
}

unsafe fn fmt_date(st: &SYSTEMTIME) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe {
        GetDateFormatEx(
            PCWSTR::null(),
            Default::default(),
            Some(st),
            w!("ddd d MMM"),
            Some(&mut buf),
            PCWSTR::null(),
        )
    };
    String::from_utf16_lossy(&buf[..(n.max(1) as usize - 1)])
}

unsafe fn fmt_time(st: &SYSTEMTIME) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOSECONDS,
            Some(st),
            PCWSTR::null(),
            Some(&mut buf),
        )
    };
    String::from_utf16_lossy(&buf[..(n.max(1) as usize - 1)])
}
