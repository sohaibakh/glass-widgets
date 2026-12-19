//! Small Windows helpers: time and language, monitors, theme colours,
//! full-screen check, start with Windows, settings file and fonts.

use glass_widgets::data::{DateTime, Names};
use glass_widgets::layout::R;
use std::path::PathBuf;
use windows::core::{w, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

// ----- time and language -----

fn locale_info(kind: u32) -> String {
    let mut buf = [0u16; 96];
    let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), kind, Some(&mut buf)) };
    if n > 0 {
        from_wide(&buf)
    } else {
        String::new()
    }
}

pub fn windows_uses_24h() -> bool {
    locale_info(LOCALE_STIMEFORMAT).contains('H')
}

/// True when Windows' calendar starts weeks on Monday.
pub fn windows_monday_first() -> bool {
    // "0" is Monday, "6" is Sunday.
    locale_info(LOCALE_IFIRSTDAYOFWEEK).trim() != "6"
}

/// Month and day names in the user's Windows language.
pub fn names() -> Names {
    let mut n = Names::default();
    let pick = |kind: u32, fallback: &str| {
        let s = locale_info(kind);
        if s.trim().is_empty() {
            fallback.to_string()
        } else {
            s
        }
    };
    for i in 0..12u32 {
        n.months[i as usize] = pick(LOCALE_SMONTHNAME1 + i, &n.months[i as usize].clone());
    }
    for i in 0..7u32 {
        // LOCALE_SDAYNAME1 is Monday.
        n.days[i as usize] = pick(LOCALE_SDAYNAME1 + i, &n.days[i as usize].clone());
        n.days_short[i as usize] = pick(LOCALE_SABBREVDAYNAME1 + i, &n.days_short[i as usize].clone());
    }
    n.am = pick(LOCALE_S1159, "AM");
    n.pm = pick(LOCALE_S2359, "PM");
    n
}

pub fn now() -> DateTime {
    let st = unsafe { GetLocalTime() };
    DateTime {
        year: st.wYear as i32,
        month: st.wMonth as u32,
        day: st.wDay as u32,
        hour: st.wHour as u32,
        minute: st.wMinute as u32,
        second: st.wSecond as u32,
        // Windows counts from Sunday.
        weekday: (st.wDayOfWeek as u32 + 6) % 7,
    }
}

/// Milliseconds until the next whole second or minute.
pub fn ms_to_next(seconds: bool) -> u32 {
    let st = unsafe { GetLocalTime() };
    let ms = st.wMilliseconds as u32;
    if seconds {
        1000 - ms + 15
    } else {
        (59 - st.wSecond as u32) * 1000 + (1000 - ms) + 30
    }
}

// ----- monitors -----

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    pub handle: isize,
    pub rect: R,
    pub work: R,
    pub dpi: u32,
    pub primary: bool,
}

fn r(rc: RECT) -> R {
    R::new(rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top)
}

pub fn monitor_info(handle: HMONITOR) -> Monitor {
    unsafe {
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(handle, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_err() {
            dx = 96;
        }
        Monitor { handle: handle.0 as isize, rect: r(mi.rcMonitor), work: r(mi.rcWork), dpi: dx.max(48), primary: mi.dwFlags & MONITORINFOF_PRIMARY != 0 }
    }
}

unsafe extern "system" fn add_monitor(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    let list = &mut *(data.0 as *mut Vec<Monitor>);
    list.push(monitor_info(h));
    BOOL(1)
}

/// All screens, the main one first.
pub fn monitors() -> Vec<Monitor> {
    let mut list: Vec<Monitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(add_monitor), LPARAM(&mut list as *mut _ as isize));
    }
    list.sort_by_key(|m| !m.primary);
    if list.is_empty() {
        list.push(monitor_info(unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) }));
    }
    list
}

/// The screen that holds most of a rectangle.
pub fn monitor_for(rect: R) -> Monitor {
    let rc = RECT { left: rect.x, top: rect.y, right: rect.r(), bottom: rect.b() };
    monitor_info(unsafe { MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST) })
}

// ----- theme -----

fn reg_dword(root: HKEY, key: PCWSTR, value: PCWSTR) -> Option<u32> {
    let mut v = 0u32;
    let mut len = 4u32;
    unsafe { RegGetValueW(root, key, value, RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut len)) }
        .is_ok()
        .then_some(v)
}

/// True when Windows apps use the dark look.
pub fn windows_dark() -> bool {
    reg_dword(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme")) == Some(0)
}

/// The accent colour picked in Windows' settings.
pub fn windows_accent() -> Option<[u8; 3]> {
    if let Some(v) = reg_dword(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor")) {
        // 0xAABBGGRR
        return Some([(v & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, ((v >> 16) & 0xFF) as u8]);
    }
    let mut c = 0u32;
    let mut opaque = BOOL(0);
    unsafe { windows::Win32::Graphics::Dwm::DwmGetColorizationColor(&mut c, &mut opaque) }.ok()?;
    Some([((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8])
}

// ----- memory and full screen -----

/// Lets Windows take back memory the widgets aren't using right now.
pub fn trim_memory() {
    unsafe {
        let _ = windows::Win32::System::Threading::SetProcessWorkingSetSize(windows::Win32::System::Threading::GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub fn class_name(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

/// True when a full-screen game, video or slideshow is in front.
pub fn fullscreen_in_front() -> bool {
    unsafe {
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE || state == QUNS_BUSY {
                return true;
            }
        }
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return false;
        }
        let cls = class_name(fg);
        if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow") {
            return false;
        }
        let mon = monitor_info(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST));
        let mut rc = RECT::default();
        if GetWindowRect(fg, &mut rc).is_err() {
            return false;
        }
        let m = mon.rect;
        rc.left <= m.x && rc.top <= m.y && rc.right >= m.r() && rc.bottom >= m.b()
    }
}

// ----- the desktop window -----

unsafe extern "system" fn find_defview(h: HWND, data: LPARAM) -> BOOL {
    if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), PCWSTR::null()).is_ok() {
        *(data.0 as *mut HWND) = h;
        return BOOL(0);
    }
    BOOL(1)
}

/// The top-level window that holds the desktop icons (Progman, or a
/// WorkerW on some versions of Windows).
pub fn desktop_window() -> Option<HWND> {
    unsafe {
        let mut found = HWND::default();
        let _ = EnumWindows(Some(find_defview), LPARAM(&mut found as *mut _ as isize));
        if !found.is_invalid() {
            return Some(found);
        }
        FindWindowW(w!("Progman"), PCWSTR::null()).ok()
    }
}

fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe {
        windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut v as *mut u32 as *mut _, 4).is_ok() && v != 0
    }
}

/// True when the desktop is in front: it has the focus and no ordinary
/// window sits above it (after "Show desktop" or Windows+D).
pub fn desktop_in_front(desk: HWND, own: &[HWND]) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if !matches!(class_name(fg).as_str(), "Progman" | "WorkerW") {
            return false;
        }
        let mut h = GetWindow(desk, GW_HWNDPREV).unwrap_or_default();
        let mut guard = 0;
        while !h.is_invalid() && guard < 2000 {
            guard += 1;
            if !own.contains(&h) && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && !cloaked(h) {
                let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
                if ex & (WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0) == 0 {
                    let mut rc = RECT::default();
                    if GetWindowRect(h, &mut rc).is_ok() && rc.right - rc.left > 1 && rc.bottom - rc.top > 1 {
                        return false;
                    }
                }
            }
            h = GetWindow(h, GW_HWNDPREV).unwrap_or_default();
        }
        true
    }
}

// ----- files -----

pub fn settings_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("GlassWidgets")
}

pub fn settings_path() -> PathBuf {
    settings_dir().join("settings.json")
}

/// Maps a font file into memory for the life of the app.
fn map_file(path: &str) -> Option<&'static [u8]> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), FILE_GENERIC_READ.0, FILE_SHARE_READ, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).ok()?;
        let mut size = 0i64;
        let ok = GetFileSizeEx(h, &mut size).is_ok() && size > 0;
        let map = if ok { CreateFileMappingW(h, None, PAGE_READONLY, 0, 0, PCWSTR::null()).ok() } else { None };
        let _ = CloseHandle(h);
        let map = map?;
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        let _ = CloseHandle(map);
        if view.Value.is_null() {
            return None;
        }
        Some(std::slice::from_raw_parts(view.Value as *const u8, size as usize))
    }
}

pub fn system_fonts() -> glass_widgets::text::FontSet {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\";
    let load = |names: &[&str]| -> Vec<(&'static [u8], u32)> {
        let mut out = Vec::new();
        for n in names {
            // A name can list alternatives with '|' (file names differ between Windows versions).
            for alt in n.split('|') {
                if let Some(d) = map_file(&(dir.clone() + alt)) {
                    out.push((d, 0));
                    break;
                }
            }
        }
        out
    };
    let regular = load(&[
        "segoeui.ttf",
        "seguisym.ttf",
        "Nirmala.ttc|Nirmala.ttf",
        "msyh.ttc",
        "YuGothM.ttc|msgothic.ttc",
        "malgun.ttf",
        "tahoma.ttf",
        "ebrima.ttf",
        "seguiemj.ttf",
        "arial.ttf",
    ]);
    let semibold = load(&["seguisb.ttf|segoeuib.ttf"]);
    let light = load(&["segoeuil.ttf|segoeuisl.ttf"]);
    glass_widgets::text::FontSet::from_static(regular, semibold, light)
}

// ----- start with Windows -----

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("Glass Widgets");

fn exe_command() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    format!("\"{exe}\"")
}

pub fn autostart_enabled() -> bool {
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)) };
    r.is_ok() && from_wide(&buf).eq_ignore_ascii_case(&exe_command())
}

pub fn set_autostart(on: bool) -> bool {
    unsafe {
        let mut key = HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None).is_err() {
            return false;
        }
        let ok = if on {
            let v = wide(&exe_command());
            let bytes = std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2);
            RegSetValueExW(key, RUN_VALUE, None, REG_SZ, Some(bytes)).is_ok()
        } else {
            let r = RegDeleteValueW(key, RUN_VALUE);
            r.is_ok() || r == ERROR_FILE_NOT_FOUND
        };
        let _ = RegCloseKey(key);
        ok
    }
}

pub fn open_path(path: &str, select: bool) {
    unsafe {
        if select {
            let args = HSTRING::from(format!("/select,\"{path}\""));
            ShellExecuteW(None, w!("open"), w!("explorer.exe"), &args, PCWSTR::null(), SW_SHOWNORMAL);
        } else {
            ShellExecuteW(None, w!("open"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
        }
    }
}

pub fn ask(owner: HWND, title: &str, text: &str) -> bool {
    unsafe { MessageBoxW(Some(owner), &HSTRING::from(text), &HSTRING::from(title), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND) == IDYES }
}

pub fn tell(owner: HWND, title: &str, text: &str) {
    unsafe {
        MessageBoxW(Some(owner), &HSTRING::from(text), &HSTRING::from(title), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND);
    }
}
