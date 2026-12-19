//! The Windows app: one small layered window per widget, kept just above
//! the desktop (behind your other windows), a tray icon with settings, and
//! helper threads for music, the wallpaper and the weather.

mod media;
mod net;
mod prompt;
mod stats;
mod sys;
mod wallpaper;

use glass_widgets::data::*;
use glass_widgets::draw::{Backdrop, MARGIN};
use glass_widgets::layout::{self, R};
use glass_widgets::settings::*;
use glass_widgets::text::TextEngine;
use glass_widgets::theme::Theme;
use glass_widgets::widgets::{Action, Button, View};
use glass_widgets::{window_size, Painter};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tiny_skia::{IntSize, Pixmap};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_MENU};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const APP_NAME: &str = "Glass Widgets";
const WIDGET_CLASS: PCWSTR = w!("GlassWidgets.Widget");
const HUB_CLASS: PCWSTR = w!("GlassWidgets.Hub");

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_MEDIA: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const WM_SHOW_AGAIN: u32 = WM_APP + 3;
const WM_FOREGROUND: u32 = WM_APP + 4;
const WM_NET: u32 = WM_APP + 5;
const WM_WALLPAPER: u32 = WM_APP + 6;
const WM_DO: u32 = WM_APP + 7;

const T_CLOCK: usize = 1;
const T_SYS: usize = 2;
const T_WEATHER: usize = 3;
const T_TRIM: usize = 4;
const T_WALL: usize = 5;
const T_SCREENS: usize = 6;

// Menu commands.
const C_SHOW: u32 = 200; // + widget index
const C_HIDE_THIS: u32 = 210; // + widget index
const C_THEME: u32 = 220; // + 0..3
const C_ACCENT: u32 = 230; // + 0..8
const C_GLASS: u32 = 240; // + 0..3
const C_SIZE: u32 = 250; // + 0..3
const C_CLOCK_FMT: u32 = 260; // + 0 Windows, 1 12-hour, 2 24-hour
const C_SECONDS: u32 = 270;
const C_ANALOG: u32 = 271;
const C_WEEK: u32 = 280; // + 0 Windows, 1 Monday, 2 Sunday
const C_THIS_MONTH: u32 = 283;
const C_SET_CITY: u32 = 290;
const C_FAHRENHEIT: u32 = 291;
const C_WEATHER_NOW: u32 = 292;
const C_MUSIC_IDLE: u32 = 295;
const C_EDIT_NOTE: u32 = 296;
const C_SNAP: u32 = 300;
const C_LOCK: u32 = 301;
const C_ARRANGE: u32 = 302;
const C_HIDE_ALL: u32 = 303;
const C_AUTOSTART: u32 = 304;
const C_RESET: u32 = 305;
const C_REMOVE: u32 = 306;
const C_ABOUT: u32 = 307;
const C_QUIT: u32 = 308;
const C_OPEN_SETTINGS: u32 = 309;

static HUB: AtomicIsize = AtomicIsize::new(0);
/// Set while the app itself moves its windows in the stacking order; other
/// changes to their order are refused, so they stay on the desktop.
static PLACING: AtomicBool = AtomicBool::new(false);

const ORDER: [Kind; 6] = [Kind::Clock, Kind::Calendar, Kind::Music, Kind::Weather, Kind::System, Kind::Notes];

struct Win {
    kind: Kind,
    hwnd: HWND,
    pos: POINT,
    size: SIZE,
    scale: f32,
    pix: Pixmap,
    painter: Painter,
    mem_dc: HDC,
    dib: HBITMAP,
    old_bmp: HGDIOBJ,
    bits: *mut u8,
    buttons: Vec<Button>,
    hover: Option<Action>,
    inside: bool,
}

impl Win {
    fn margin(&self) -> i32 {
        (MARGIN * self.scale).round() as i32
    }

    /// The glass panel's rectangle on screen (the window minus its shadow).
    fn panel(&self) -> R {
        let m = self.margin();
        R::new(self.pos.x + m, self.pos.y + m, self.size.cx - 2 * m, self.size.cy - 2 * m)
    }

    fn free(&mut self) {
        unsafe {
            if !self.mem_dc.is_invalid() {
                SelectObject(self.mem_dc, self.old_bmp);
                let _ = DeleteObject(self.dib.into());
                let _ = DeleteDC(self.mem_dc);
                self.mem_dc = HDC::default();
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

struct Drag {
    kind: Kind,
    grab: POINT,
    start: POINT,
    moved: bool,
    button: Option<Button>,
}

struct App {
    hub: HWND,
    icon: HICON,
    settings: Settings,
    wins: Vec<Win>,
    te: TextEngine,
    names: Names,
    win_h24: bool,
    win_monday: bool,
    win_dark: bool,
    win_accent: Option<[u8; 3]>,
    backdrops: Vec<Backdrop>,
    backdrop_ver: u64,
    wall_loading: bool,
    wall_out: Arc<Mutex<Option<Vec<Backdrop>>>>,
    now: DateTime,
    stats: stats::Stats,
    media: Option<Media>,
    media_at: Instant,
    art: Option<(Arc<Vec<u8>>, Arc<Pixmap>)>,
    media_tx: Sender<media::Cmd>,
    media_shared: media::Shared,
    weather: Option<(Weather, Instant)>,
    weather_state: WeatherState,
    weather_busy: bool,
    net_out: Arc<Mutex<Vec<net::Answer>>>,
    cal_offset: i32,
    drag: Option<Drag>,
    locked: bool,
    fullscreen: bool,
    tray_added: bool,
    taskbar_created: u32,
    /// The widgets are in front because "Show desktop" is on.
    on_top: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn hub() -> HWND {
    HWND(HUB.load(Ordering::Relaxed) as _)
}

fn post(msg: u32, wp: usize) {
    unsafe {
        let _ = PostMessageW(Some(hub()), msg, WPARAM(wp), LPARAM(0));
    }
}

fn kind_of(hwnd: HWND) -> Option<Kind> {
    let i = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
    if i >= 1 && i as usize <= Kind::ALL.len() {
        Some(Kind::ALL[i as usize - 1])
    } else {
        None
    }
}

fn load_settings() -> (Settings, bool) {
    match std::fs::read_to_string(sys::settings_path()) {
        Ok(t) => (Settings::parse(&t), true),
        Err(_) => (Settings::default(), false),
    }
}

pub fn run() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // One copy at a time: starting it again just shows the widgets.
        let _mutex = CreateMutexW(None, true, w!("Local\\GlassWidgets.Running"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = FindWindowW(HUB_CLASS, PCWSTR::null()) {
                let _ = PostMessageW(Some(h), WM_SHOW_AGAIN, WPARAM(0), LPARAM(0));
            }
            return;
        }
        let hinst: HINSTANCE = GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default();
        let icon = LoadImageW(Some(hinst), PCWSTR(1 as _), IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(widget_proc),
            hInstance: hinst,
            lpszClassName: WIDGET_CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: icon,
            style: CS_DBLCLKS,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let wc2 = WNDCLASSW { lpszClassName: HUB_CLASS, lpfnWndProc: Some(hub_proc), style: WNDCLASS_STYLES(0), ..wc };
        RegisterClassW(&wc2);
        let Ok(hub) = CreateWindowExW(WS_EX_TOOLWINDOW, HUB_CLASS, w!("Glass Widgets"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hinst), None) else {
            return;
        };
        HUB.store(hub.0 as isize, Ordering::Relaxed);

        let (settings, existed) = load_settings();
        let (media_tx, media_rx) = channel();
        let media_shared: media::Shared = Arc::new(Mutex::new(None));
        {
            let (tx, sh) = (media_tx.clone(), media_shared.clone());
            let h = hub.0 as isize;
            std::thread::spawn(move || media::run(h, WM_MEDIA, media_rx, tx, sh));
        }
        let _ = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        let _ = WTSRegisterSessionNotification(hub, NOTIFY_FOR_THIS_SESSION);

        let mut app = App {
            hub,
            icon,
            settings,
            wins: Vec::new(),
            te: TextEngine::new(sys::system_fonts()),
            names: sys::names(),
            win_h24: sys::windows_uses_24h(),
            win_monday: sys::windows_monday_first(),
            win_dark: sys::windows_dark(),
            win_accent: sys::windows_accent(),
            backdrops: Vec::new(),
            backdrop_ver: 1,
            wall_loading: false,
            wall_out: Arc::new(Mutex::new(None)),
            now: sys::now(),
            stats: stats::Stats::default(),
            media: None,
            media_at: Instant::now(),
            art: None,
            media_tx,
            media_shared,
            weather: None,
            weather_state: WeatherState::NoCity,
            weather_busy: false,
            net_out: Arc::new(Mutex::new(Vec::new())),
            cal_offset: 0,
            drag: None,
            locked: false,
            fullscreen: false,
            tray_added: false,
            on_top: false,
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
        };
        app.add_tray();
        app.load_wallpaper();
        app.stats.read();
        app.sync_windows();
        app.place_z();
        app.start_timers();
        app.fetch_weather(false);
        if !existed {
            app.save();
        }
        let _ = SetTimer(Some(hub), T_TRIM, 15_000, None);
        APP.with(|c| *c.borrow_mut() = Some(app));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        with(|a| a.shutdown());
    }
}

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    post(WM_FOREGROUND, 0);
}

unsafe extern "system" fn widget_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_WINDOWPOSCHANGING => {
            // Stay on the desktop: only the app itself may change where the
            // widgets sit in the stacking order.
            if !PLACING.load(Ordering::Relaxed) {
                if let Some(p) = (lp.0 as *mut WINDOWPOS).as_mut() {
                    p.flags |= SWP_NOZORDER;
                }
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_RBUTTONUP => {
            if let Some(k) = kind_of(hwnd) {
                show_menu(Some(k));
            }
            return LRESULT(0);
        }
        WM_LBUTTONDBLCLK => {
            match kind_of(hwnd) {
                Some(Kind::Notes) => run_command(C_EDIT_NOTE),
                Some(Kind::Weather) => run_command(C_SET_CITY),
                _ => {}
            }
            return LRESULT(0);
        }
        WM_CLOSE => return LRESULT(0),
        WM_DPICHANGED => return LRESULT(0),
        _ => {}
    }
    if let Some(Some(r)) = with(|a| a.widget_msg(hwnd, msg, wp, lp)) {
        return r;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe extern "system" fn hub_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            let ev = (lp.0 as u32) & 0xFFFF;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP || ev == WM_CONTEXTMENU {
                show_menu(None);
            }
            return LRESULT(0);
        }
        WM_DO => {
            run_command(wp.0 as u32);
            return LRESULT(0);
        }
        WM_CLOSE => return LRESULT(0),
        WM_ENDSESSION => {
            with(|a| a.shutdown());
            return LRESULT(0);
        }
        _ => {}
    }
    if let Some(Some(r)) = with(|a| a.hub_msg(msg, wp, lp)) {
        return r;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

// ----- menus -----

fn widget_menu(m: HMENU, kind: Kind, s: &Settings, cal_offset: i32) -> bool {
    let add = |id: u32, label: &str, checked: bool| unsafe {
        let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(m, flags, id as usize, &HSTRING::from(label));
    };
    let sep = || unsafe {
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
    };
    match kind {
        Kind::Clock => {
            for (i, (label, v)) in [("Same as Windows", None), ("12-hour", Some(false)), ("24-hour", Some(true))].iter().enumerate() {
                add(C_CLOCK_FMT + i as u32, label, s.clock_24h == *v);
            }
            sep();
            add(C_SECONDS, "Show seconds", s.clock_seconds);
            add(C_ANALOG, "Clock face", s.clock_analog);
        }
        Kind::Calendar => {
            for (i, (label, v)) in [("Week starts as in Windows", None), ("Week starts on Monday", Some(true)), ("Week starts on Sunday", Some(false))].iter().enumerate() {
                add(C_WEEK + i as u32, label, s.week_starts_monday == *v);
            }
            if cal_offset != 0 {
                sep();
                add(C_THIS_MONTH, "Back to this month", false);
            }
        }
        Kind::Music => add(C_MUSIC_IDLE, "Hide when nothing is playing", s.music_hide_when_idle),
        Kind::Weather => {
            add(C_SET_CITY, if s.weather_city.is_some() { "Change city…" } else { "Set your city…" }, false);
            add(C_FAHRENHEIT, "Show °F", s.fahrenheit);
            if s.weather_city.is_some() {
                add(C_WEATHER_NOW, "Refresh now", false);
            }
        }
        Kind::Notes => add(C_EDIT_NOTE, "Edit note…", false),
        Kind::System => return false,
    }
    true
}

fn show_menu(on: Option<Kind>) {
    let Some((hub, s, auto, cal_offset)) = with(|a| (a.hub, a.settings.clone(), sys::autostart_enabled(), a.cal_offset)) else {
        return;
    };
    unsafe {
        let menu = CreatePopupMenu().unwrap();
        let add = |m: HMENU, id: u32, label: &str, checked: bool| {
            let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(m, flags, id as usize, &HSTRING::from(label));
        };
        let sep = |m: HMENU| {
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        };
        let sub = |m: HMENU, child: HMENU, label: &str| {
            let _ = AppendMenuW(m, MF_POPUP, child.0 as usize, &HSTRING::from(label));
        };

        if let Some(k) = on {
            let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &HSTRING::from(k.name()));
            if widget_menu(menu, k, &s, cal_offset) {
                sep(menu);
            }
            add(menu, C_HIDE_THIS + k.index() as u32, "Hide this widget", false);
            sep(menu);
        } else {
            let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w!("Glass Widgets"));
            sep(menu);
        }

        // Widgets, each with its own options.
        let list = CreatePopupMenu().unwrap();
        for k in ORDER {
            let m = CreatePopupMenu().unwrap();
            add(m, C_SHOW + k.index() as u32, "Show on the desktop", s.place(k).on);
            let opts = CreatePopupMenu().unwrap();
            if widget_menu(opts, k, &s, cal_offset) {
                sep(m);
                let n = GetMenuItemCount(Some(opts));
                // Move the options into this menu.
                for _ in 0..n {
                    let mut buf = [0u16; 64];
                    let mut info = MENUITEMINFOW {
                        cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                        fMask: MIIM_ID | MIIM_STRING | MIIM_STATE | MIIM_FTYPE,
                        dwTypeData: windows::core::PWSTR(buf.as_mut_ptr()),
                        cch: buf.len() as u32,
                        ..Default::default()
                    };
                    if GetMenuItemInfoW(opts, 0, true, &mut info).is_ok() {
                        let _ = InsertMenuItemW(m, GetMenuItemCount(Some(m)) as u32, true, &info);
                    }
                    let _ = RemoveMenu(opts, 0, MF_BYPOSITION);
                }
            }
            let _ = DestroyMenu(opts);
            let label = if s.place(k).on { k.name().to_string() } else { format!("{} (hidden)", k.name()) };
            sub(list, m, &label);
        }
        sub(menu, list, "Widgets");

        // Look.
        let look = CreatePopupMenu().unwrap();
        for (i, (label, v)) in [("Match Windows", ThemeMode::MatchWindows), ("Dark", ThemeMode::Dark), ("Light", ThemeMode::Light)].iter().enumerate() {
            add(look, C_THEME + i as u32, label, s.theme == *v);
        }
        sep(look);
        let accent = CreatePopupMenu().unwrap();
        for (i, a) in Accent::ALL.iter().enumerate() {
            add(accent, C_ACCENT + i as u32, a.label(), s.accent == *a);
        }
        sub(look, accent, "Accent colour");
        let glass = CreatePopupMenu().unwrap();
        for (i, (label, v)) in [("Frosted (shows your wallpaper)", Glass::Frosted), ("Clear", Glass::Clear), ("Solid", Glass::Solid)].iter().enumerate() {
            add(glass, C_GLASS + i as u32, label, s.glass == *v);
        }
        sub(look, glass, "Glass");
        let size = CreatePopupMenu().unwrap();
        for (i, (label, v)) in [("Small", Size::Small), ("Medium", Size::Medium), ("Large", Size::Large)].iter().enumerate() {
            add(size, C_SIZE + i as u32, label, s.size == *v);
        }
        sub(look, size, "Size");
        sub(menu, look, "Look");
        sep(menu);
        add(menu, C_SNAP, "Snap to edges and each other", s.snap);
        add(menu, C_LOCK, "Lock positions", s.locked);
        add(menu, C_ARRANGE, "Arrange neatly", false);
        sep(menu);
        add(menu, C_HIDE_ALL, if s.hidden { "Show widgets" } else { "Hide widgets" }, false);
        add(menu, C_AUTOSTART, "Start with Windows", auto);
        sep(menu);
        add(menu, C_OPEN_SETTINGS, "Open settings file", false);
        add(menu, C_RESET, "Reset to defaults…", false);
        add(menu, C_REMOVE, "Remove from this PC…", false);
        add(menu, C_ABOUT, "About", false);
        sep(menu);
        add(menu, C_QUIT, "Quit", false);

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hub);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, Some(0), hub, None);
        let _ = PostMessageW(Some(hub), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        run_command(cmd.0 as u32);
    }
}

fn run_command(cmd: u32) {
    let owner = hub();
    let idx = |base: u32, n: usize| (base..base + n as u32).contains(&cmd).then(|| (cmd - base) as usize);
    match cmd {
        0 => {}
        C_QUIT => unsafe { PostQuitMessage(0) },
        C_EDIT_NOTE => {
            let Some(note) = with(|a| a.settings.note.clone()) else { return };
            if let Some(text) = prompt::input("Note", "Write anything you want to keep in view:", &note, true) {
                with(|a| {
                    a.settings.note = text.trim_end().to_string();
                    a.save();
                    a.redraw(Kind::Notes);
                });
            }
        }
        C_SET_CITY => {
            let Some(current) = with(|a| a.settings.weather_city.as_ref().map(|c| c.name.clone()).unwrap_or_default()) else { return };
            let label = "Type your city, for example Lahore or London.\nThe forecast comes from Open-Meteo, free and with no account.";
            if let Some(name) = prompt::input("Weather", label, &current, false) {
                let name = name.trim().to_string();
                if !name.is_empty() {
                    with(|a| a.find_city(name));
                }
            }
        }
        C_RESET => {
            if sys::ask(owner, APP_NAME, "Reset Glass Widgets to how they started?\n\nThis puts the widgets back in their first places, clears your city and note, and turns off Start with Windows.") {
                sys::set_autostart(false);
                with(|a| {
                    a.settings = Settings::default();
                    a.weather = None;
                    a.after_settings(true);
                    a.arrange();
                });
            }
        }
        C_REMOVE => {
            let text = "Remove Glass Widgets from this PC?\n\nThis turns off Start with Windows, deletes its settings folder and closes it. \
                        File Explorer then opens with GlassWidgets.exe selected, so you can delete it to finish.";
            if sys::ask(owner, APP_NAME, text) {
                sys::set_autostart(false);
                with(|a| a.shutdown());
                let _ = std::fs::remove_dir_all(sys::settings_dir());
                if let Ok(exe) = std::env::current_exe() {
                    sys::open_path(&exe.display().to_string(), true);
                }
                unsafe { PostQuitMessage(0) };
            }
        }
        C_ABOUT => sys::tell(
            owner,
            APP_NAME,
            &format!(
                "Glass Widgets 1.0\n\nDesktop widgets for Windows, written in Rust.\n\nRight-click a widget for its options. Drag a widget to move it; hold Alt to move it without snapping.\n\n\
                 Only the Weather widget goes online, and only after you set a city. It asks Open-Meteo (open-meteo.com) for the forecast. Everything else stays on this PC.\n\n\
                 Settings file:\n{}\n\nTo remove it: choose Remove from this PC in this menu, then delete GlassWidgets.exe.",
                sys::settings_path().display()
            ),
        ),
        C_OPEN_SETTINGS => {
            with(|a| a.save());
            sys::open_path(&sys::settings_path().display().to_string(), false);
        }
        C_AUTOSTART => {
            let on = !sys::autostart_enabled();
            if !sys::set_autostart(on) {
                sys::tell(owner, APP_NAME, "Windows didn't let Glass Widgets change Start with Windows.");
            }
        }
        _ => {
            with(|a| a.command(cmd, idx));
        }
    }
}

impl App {
    fn command(&mut self, cmd: u32, idx: impl Fn(u32, usize) -> Option<usize>) {
        let s = &mut self.settings;
        let mut relayout = false;
        if let Some(i) = idx(C_SHOW, 6) {
            let k = Kind::ALL[i];
            let p = s.place_mut(k);
            p.on = !p.on;
            if p.on {
                s.hidden = false;
            }
            relayout = true;
        } else if let Some(i) = idx(C_HIDE_THIS, 6) {
            s.place_mut(Kind::ALL[i]).on = false;
            relayout = true;
        } else if let Some(i) = idx(C_THEME, 3) {
            s.theme = [ThemeMode::MatchWindows, ThemeMode::Dark, ThemeMode::Light][i];
        } else if let Some(i) = idx(C_ACCENT, Accent::ALL.len()) {
            s.accent = Accent::ALL[i];
        } else if let Some(i) = idx(C_GLASS, 3) {
            s.glass = [Glass::Frosted, Glass::Clear, Glass::Solid][i];
        } else if let Some(i) = idx(C_SIZE, 3) {
            s.size = [Size::Small, Size::Medium, Size::Large][i];
            relayout = true;
        } else if let Some(i) = idx(C_CLOCK_FMT, 3) {
            s.clock_24h = [None, Some(false), Some(true)][i];
        } else if let Some(i) = idx(C_WEEK, 3) {
            s.week_starts_monday = [None, Some(true), Some(false)][i];
        } else {
            match cmd {
                C_SECONDS => s.clock_seconds = !s.clock_seconds,
                C_ANALOG => s.clock_analog = !s.clock_analog,
                C_THIS_MONTH => self.cal_offset = 0,
                C_MUSIC_IDLE => {
                    s.music_hide_when_idle = !s.music_hide_when_idle;
                    relayout = true;
                }
                C_FAHRENHEIT => {
                    s.fahrenheit = !s.fahrenheit;
                    self.weather = None;
                    self.save();
                    self.fetch_weather(true);
                    self.redraw(Kind::Weather);
                    return;
                }
                C_WEATHER_NOW => {
                    self.fetch_weather(true);
                    return;
                }
                C_SNAP => s.snap = !s.snap,
                C_LOCK => s.locked = !s.locked,
                C_HIDE_ALL => {
                    s.hidden = !s.hidden;
                    relayout = true;
                }
                C_ARRANGE => {
                    self.arrange();
                    return;
                }
                _ => return,
            }
        }
        self.after_settings(relayout);
    }

    /// Saves and shows a change of settings.
    fn after_settings(&mut self, relayout: bool) {
        self.save();
        if self.settings.glass == Glass::Frosted && self.backdrops.is_empty() {
            self.load_wallpaper();
        } else if self.settings.glass != Glass::Frosted && !self.backdrops.is_empty() {
            // Not needed now: give the memory back.
            self.backdrops.clear();
        }
        if relayout {
            // Sizes may have changed: rebuild the windows.
            for w in &mut self.wins {
                w.size = SIZE::default();
            }
        }
        self.sync_windows();
        self.redraw_all();
        self.place_z();
        self.start_timers();
        self.fetch_weather(false);
        self.trim_later();
    }

    fn save(&self) {
        let _ = std::fs::create_dir_all(sys::settings_dir());
        let _ = std::fs::write(sys::settings_path(), self.settings.to_json());
    }

    fn theme(&self) -> Theme {
        let dark = match self.settings.theme {
            ThemeMode::MatchWindows => self.win_dark,
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
        };
        Theme::new(dark, self.settings.accent, self.win_accent, self.settings.glass)
    }

    fn paused(&self) -> bool {
        self.locked || self.fullscreen
    }

    fn wants(&self, k: Kind) -> bool {
        let s = &self.settings;
        if s.hidden || !s.place(k).on {
            return false;
        }
        !(k == Kind::Music && s.music_hide_when_idle && self.media.is_none())
    }

    fn shown(&self, k: Kind) -> bool {
        self.wins.iter().any(|w| w.kind == k)
    }

    // ----- windows -----

    /// Creates the windows that should be on screen and closes the others.
    fn sync_windows(&mut self) {
        let mut i = 0;
        while i < self.wins.len() {
            if self.wants(self.wins[i].kind) {
                i += 1;
            } else {
                let mut w = self.wins.remove(i);
                w.free();
            }
        }
        let missing: Vec<Kind> = ORDER.iter().copied().filter(|k| self.wants(*k) && !self.shown(*k)).collect();
        if missing.is_empty() {
            return;
        }
        // Widgets that have never been placed get a spot of their own.
        let unplaced: Vec<Kind> = missing.iter().copied().filter(|k| self.settings.place(*k).x.is_none()).collect();
        if !unplaced.is_empty() {
            let mons = sys::monitors();
            let mon = mons[0];
            let s = mon.dpi as f32 / 96.0 * self.settings.size.factor();
            let m = (MARGIN * s).round() as i32;
            let (margin, gap) = ((24.0 * s) as i32, (16.0 * s) as i32);
            let never = ORDER.iter().all(|k| self.settings.place(*k).x.is_none());
            if never {
                // First start: lay them all out together.
                let all: Vec<Kind> = ORDER.iter().copied().filter(|k| self.settings.place(*k).on).collect();
                let sizes: Vec<(i32, i32)> = all
                    .iter()
                    .map(|k| {
                        let (w, h) = window_size(*k, s);
                        (w as i32 - 2 * m, h as i32 - 2 * m)
                    })
                    .collect();
                let pos = layout::arrange(mon.work, &sizes, margin, gap);
                for (k, (x, y)) in all.iter().zip(pos) {
                    let p = self.settings.place_mut(*k);
                    p.x = Some(x - m);
                    p.y = Some(y - m);
                }
            } else {
                let mut taken: Vec<R> = self.wins.iter().map(|w| w.panel()).collect();
                for k in &unplaced {
                    let (w, h) = window_size(*k, s);
                    let (pw, ph) = (w as i32 - 2 * m, h as i32 - 2 * m);
                    let (x, y) = layout::free_spot(mon.work, &taken, pw, ph, margin, gap);
                    taken.push(R::new(x, y, pw, ph));
                    let p = self.settings.place_mut(*k);
                    p.x = Some(x - m);
                    p.y = Some(y - m);
                }
            }
            self.save();
        }
        for k in missing {
            self.create(k);
        }
        self.keep_on_screen();
    }

    fn create(&mut self, kind: Kind) {
        let p = self.settings.place(kind);
        let (x, y) = (p.x.unwrap_or(0), p.y.unwrap_or(0));
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default();
            let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let Ok(hwnd) = CreateWindowExW(ex, WIDGET_CLASS, &HSTRING::from(kind.name()), WS_POPUP, x, y, 10, 10, None, None, Some(hinst), None) else {
                return;
            };
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, kind.index() as isize + 1);
            self.wins.push(Win {
                kind,
                hwnd,
                pos: POINT { x, y },
                size: SIZE::default(),
                scale: 1.0,
                pix: Pixmap::new(1, 1).unwrap(),
                painter: Painter::default(),
                mem_dc: HDC::default(),
                dib: HBITMAP::default(),
                old_bmp: HGDIOBJ::default(),
                bits: std::ptr::null_mut(),
                buttons: Vec::new(),
                hover: None,
                inside: false,
            });
        }
        self.redraw(kind);
        if let Some(w) = self.wins.iter().find(|w| w.kind == kind) {
            unsafe {
                PLACING.store(true, Ordering::Relaxed);
                let _ = ShowWindow(w.hwnd, SW_SHOWNOACTIVATE);
                PLACING.store(false, Ordering::Relaxed);
            }
        }
    }

    /// Moves widgets back onto a screen if theirs was unplugged.
    fn keep_on_screen(&mut self) {
        let works: Vec<R> = sys::monitors().iter().map(|m| m.work).collect();
        let mut moved = Vec::new();
        for w in &self.wins {
            let p = w.panel();
            let (x, y) = layout::keep_on_screen(p, &works);
            if (x, y) != (p.x, p.y) {
                moved.push((w.kind, x - w.margin(), y - w.margin()));
            }
        }
        for (k, x, y) in moved {
            self.move_to(k, x, y);
            let p = self.settings.place_mut(k);
            p.x = Some(x);
            p.y = Some(y);
        }
    }

    fn move_to(&mut self, kind: Kind, x: i32, y: i32) {
        if let Some(w) = self.wins.iter_mut().find(|w| w.kind == kind) {
            w.pos = POINT { x, y };
            unsafe {
                let _ = SetWindowPos(w.hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        self.redraw(kind);
    }

    fn arrange(&mut self) {
        let mon = sys::monitors()[0];
        let s = mon.dpi as f32 / 96.0 * self.settings.size.factor();
        let m = (MARGIN * s).round() as i32;
        let kinds: Vec<Kind> = ORDER.iter().copied().filter(|k| self.settings.place(*k).on).collect();
        let sizes: Vec<(i32, i32)> = kinds
            .iter()
            .map(|k| {
                let (w, h) = window_size(*k, s);
                (w as i32 - 2 * m, h as i32 - 2 * m)
            })
            .collect();
        let pos = layout::arrange(mon.work, &sizes, (24.0 * s) as i32, (16.0 * s) as i32);
        for (k, (x, y)) in kinds.iter().zip(pos) {
            let p = self.settings.place_mut(*k);
            p.x = Some(x - m);
            p.y = Some(y - m);
            if self.shown(*k) {
                self.move_to(*k, x - m, y - m);
            }
        }
        self.save();
    }

    /// Keeps the widgets just above the desktop: behind every other window,
    /// but in front of the wallpaper and icons. After "Show desktop" the
    /// desktop comes to the front, and the widgets come with it.
    fn place_z(&mut self) {
        if self.wins.is_empty() {
            return;
        }
        let Some(desk) = sys::desktop_window() else { return };
        let ours: Vec<HWND> = self.wins.iter().map(|w| w.hwnd).collect();
        let set = |after: HWND| unsafe {
            PLACING.store(true, Ordering::Relaxed);
            for h in &ours {
                let _ = SetWindowPos(*h, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
            PLACING.store(false, Ordering::Relaxed);
        };
        // While the desktop is shown in front of everything, the widgets
        // stay in front too, so they don't vanish with the other windows.
        if sys::desktop_in_front(desk, &ours) {
            if !self.on_top {
                set(HWND_TOPMOST);
                self.on_top = true;
            }
            return;
        }
        if self.on_top {
            set(HWND_NOTOPMOST);
            self.on_top = false;
        }
        unsafe {
            let mut above = GetWindow(desk, GW_HWNDPREV).unwrap_or_default();
            let mut count = 0;
            while !above.is_invalid() && ours.contains(&above) {
                count += 1;
                above = GetWindow(above, GW_HWNDPREV).unwrap_or_default();
            }
            if count == ours.len() {
                return; // already in place
            }
            let topmost = !above.is_invalid() && (GetWindowLongPtrW(above, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0) != 0;
            set(if above.is_invalid() || topmost { HWND_TOP } else { above });
        }
    }

    // ----- drawing -----

    fn redraw_all(&mut self) {
        let kinds: Vec<Kind> = self.wins.iter().map(|w| w.kind).collect();
        for k in kinds {
            self.redraw(k);
        }
    }

    fn redraw(&mut self, kind: Kind) {
        let Some(i) = self.wins.iter().position(|w| w.kind == kind) else { return };
        let theme = self.theme();
        let h24 = self.settings.clock_24h.unwrap_or(self.win_h24);
        let monday_first = self.settings.week_starts_monday.unwrap_or(self.win_monday);
        let media = self.media.as_ref().map(|m| {
            let mut m = m.clone();
            if m.playing {
                m.position += self.media_at.elapsed().as_secs_f32();
                if m.duration > 0.0 {
                    m.position = m.position.min(m.duration);
                }
            }
            m
        });
        let weather = match (&self.weather_state, &self.weather) {
            (WeatherState::Ready { city, .. }, Some((w, at))) => WeatherState::Ready { city: city.clone(), w: w.clone(), age_min: (at.elapsed().as_secs() / 60) as u32 },
            (s, _) => s.clone(),
        };

        let w = &mut self.wins[i];
        // Size for the screen it's on.
        let guess = R::new(w.pos.x, w.pos.y, w.size.cx.max(1), w.size.cy.max(1));
        let scale = sys::monitor_for(guess).dpi as f32 / 96.0 * self.settings.size.factor();
        let (ww, wh) = window_size(kind, scale);
        if w.size.cx != ww as i32 || w.size.cy != wh as i32 || w.scale != scale || w.mem_dc.is_invalid() {
            w.scale = scale;
            w.size = SIZE { cx: ww as i32, cy: wh as i32 };
            unsafe {
                if !w.mem_dc.is_invalid() {
                    SelectObject(w.mem_dc, w.old_bmp);
                    let _ = DeleteObject(w.dib.into());
                    let _ = DeleteDC(w.mem_dc);
                }
                let screen = GetDC(None);
                w.mem_dc = CreateCompatibleDC(Some(screen));
                ReleaseDC(None, screen);
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: ww as i32,
                        biHeight: -(wh as i32),
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
                w.dib = CreateDIBSection(Some(w.mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
                w.bits = bits as *mut u8;
                w.old_bmp = SelectObject(w.mem_dc, w.dib.into());
            }
            w.pix = Pixmap::new(ww, wh).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
            w.painter.forget();
        }
        if w.bits.is_null() {
            return;
        }
        let panel = w.panel();
        let (cx, cy) = panel.center();
        let backdrop = if theme.glass == Glass::Frosted {
            self.backdrops.iter().find(|b| b.contains(cx, cy)).or(self.backdrops.first()).map(|b| (b, self.backdrop_ver))
        } else {
            None
        };
        let view = View {
            settings: &self.settings,
            now: self.now,
            names: &self.names,
            h24,
            monday_first,
            cal_offset: self.cal_offset,
            sys: &self.stats.now,
            media: media.as_ref(),
            weather: &weather,
            hover: w.hover,
        };
        w.buttons = w.painter.paint(&mut w.pix, kind, scale, &theme, backdrop, (w.pos.x, w.pos.y), w.inside, &mut self.te, &view);
        present(w);
    }

    // ----- input -----

    fn local(w: &Win, lp: LPARAM) -> (f32, f32) {
        let x = (lp.0 & 0xFFFF) as i16 as f32;
        let y = ((lp.0 >> 16) & 0xFFFF) as i16 as f32;
        let m = MARGIN * w.scale;
        ((x - m) / w.scale, (y - m) / w.scale)
    }

    fn widget_msg(&mut self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let i = self.wins.iter().position(|w| w.hwnd == hwnd)?;
        let kind = self.wins[i].kind;
        match msg {
            WM_MOUSEMOVE => {
                if let Some(d) = &mut self.drag {
                    if d.kind == kind {
                        self.drag_move();
                        return Some(LRESULT(0));
                    }
                }
                let w = &mut self.wins[i];
                let (x, y) = Self::local(w, lp);
                let hover = w.buttons.iter().find(|b| b.hit(x, y)).map(|b| b.action);
                let mut dirty = false;
                if !w.inside {
                    w.inside = true;
                    dirty = true;
                    let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                    }
                }
                if hover.map(|h| std::mem::discriminant(&h)) != w.hover.map(|h| std::mem::discriminant(&h)) {
                    w.hover = hover;
                    dirty = true;
                }
                if dirty {
                    self.redraw(kind);
                }
                Some(LRESULT(0))
            }
            WM_MOUSELEAVE => {
                let w = &mut self.wins[i];
                w.inside = false;
                w.hover = None;
                self.redraw(kind);
                self.trim_later();
                Some(LRESULT(0))
            }
            WM_SETCURSOR => {
                if self.wins[i].hover.is_some() {
                    unsafe {
                        SetCursor(LoadCursorW(None, IDC_HAND).ok());
                    }
                    return Some(LRESULT(1));
                }
                None
            }
            WM_LBUTTONDOWN => {
                let w = &self.wins[i];
                let (x, y) = Self::local(w, lp);
                let button = w.buttons.iter().find(|b| b.hit(x, y)).copied();
                let mut pt = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut pt);
                    SetCapture(hwnd);
                }
                self.drag = Some(Drag { kind, grab: POINT { x: pt.x - w.pos.x, y: pt.y - w.pos.y }, start: pt, moved: false, button });
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                unsafe {
                    let _ = ReleaseCapture();
                }
                let Some(d) = self.drag.take() else { return Some(LRESULT(0)) };
                if d.moved {
                    self.drag_end(kind);
                } else if let Some(b) = d.button {
                    let w = &self.wins[i];
                    let (x, y) = Self::local(w, lp);
                    if b.hit(x, y) {
                        let action = match b.action {
                            Action::Seek(_) => Action::Seek(((x - b.x - 4.0) / (b.w - 8.0)).clamp(0.0, 1.0)),
                            a => a,
                        };
                        self.act(action);
                    }
                }
                Some(LRESULT(0))
            }
            WM_CAPTURECHANGED => {
                if let Some(d) = self.drag.take() {
                    if d.moved {
                        self.drag_end(d.kind);
                    }
                }
                Some(LRESULT(0))
            }
            WM_MOUSEWHEEL if kind == Kind::Calendar => {
                let delta = ((wp.0 >> 16) & 0xFFFF) as i16;
                self.cal_offset += if delta > 0 { -1 } else { 1 };
                self.redraw(kind);
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    fn drag_move(&mut self) {
        let Some(d) = &mut self.drag else { return };
        let mut pt = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        if !d.moved {
            if (pt.x - d.start.x).abs() < 4 && (pt.y - d.start.y).abs() < 4 {
                return;
            }
            if self.settings.locked {
                return;
            }
            d.moved = true;
        }
        let (kind, grab) = (d.kind, d.grab);
        let Some(w) = self.wins.iter().find(|w| w.kind == kind) else { return };
        let m = w.margin();
        let (x, y) = (pt.x - grab.x, pt.y - grab.y);
        let panel = R::new(x + m, y + m, w.size.cx - 2 * m, w.size.cy - 2 * m);
        let alt = unsafe { GetKeyState(VK_MENU.0 as i32) } < 0;
        let (x, y) = if self.settings.snap && !alt {
            let others: Vec<R> = self.wins.iter().filter(|o| o.kind != kind).map(|o| o.panel()).collect();
            let mon = sys::monitor_for(R::new(pt.x, pt.y, 1, 1));
            let s = w.scale;
            let (px, py) = layout::snap(panel, &others, mon.work, (24.0 * s) as i32, (16.0 * s) as i32, (14.0 * s) as i32);
            (px - m, py - m)
        } else {
            (x, y)
        };
        self.move_to(kind, x, y);
    }

    fn drag_end(&mut self, kind: Kind) {
        if let Some(w) = self.wins.iter().find(|w| w.kind == kind) {
            let p = self.settings.place_mut(kind);
            p.x = Some(w.pos.x);
            p.y = Some(w.pos.y);
        }
        self.save();
        // It may have moved to a screen with another scale.
        self.redraw(kind);
        self.trim_later();
    }

    fn act(&mut self, a: Action) {
        match a {
            Action::Prev => {
                let _ = self.media_tx.send(media::Cmd::Prev);
            }
            Action::Next => {
                let _ = self.media_tx.send(media::Cmd::Next);
            }
            Action::PlayPause => {
                let _ = self.media_tx.send(media::Cmd::PlayPause);
            }
            Action::Seek(f) => {
                let _ = self.media_tx.send(media::Cmd::Seek(f));
                if let Some(m) = &mut self.media {
                    m.position = f * m.duration;
                    self.media_at = Instant::now();
                }
                self.redraw(Kind::Music);
            }
            Action::CalPrev => {
                self.cal_offset -= 1;
                self.redraw(Kind::Calendar);
            }
            Action::CalNext => {
                self.cal_offset += 1;
                self.redraw(Kind::Calendar);
            }
            Action::CalToday => {
                self.cal_offset = 0;
                self.redraw(Kind::Calendar);
            }
            // These open a window, so they run outside this borrow.
            Action::SetCity => post(WM_DO, C_SET_CITY as usize),
            Action::EditNote => post(WM_DO, C_EDIT_NOTE as usize),
        }
    }

    // ----- timers and events -----

    fn hub_msg(&mut self, msg: u32, wp: WPARAM, _lp: LPARAM) -> Option<LRESULT> {
        if msg == self.taskbar_created && self.taskbar_created != 0 {
            self.tray_added = false;
            self.add_tray();
            self.place_z();
            return Some(LRESULT(0));
        }
        match msg {
            WM_TIMER => {
                match wp.0 {
                    T_CLOCK => self.tick(),
                    T_SYS => {
                        if self.shown(Kind::System) && !self.paused() {
                            self.stats.read();
                            self.redraw(Kind::System);
                        }
                    }
                    T_WEATHER => {
                        unsafe {
                            let _ = KillTimer(Some(self.hub), T_WEATHER);
                        }
                        self.fetch_weather(true);
                    }
                    T_TRIM => {
                        unsafe {
                            let _ = KillTimer(Some(self.hub), T_TRIM);
                        }
                        sys::trim_memory();
                    }
                    T_WALL => {
                        unsafe {
                            let _ = KillTimer(Some(self.hub), T_WALL);
                        }
                        self.load_wallpaper();
                    }
                    T_SCREENS => {
                        unsafe {
                            let _ = KillTimer(Some(self.hub), T_SCREENS);
                        }
                        self.keep_on_screen();
                        self.redraw_all();
                        self.place_z();
                        self.load_wallpaper();
                    }
                    _ => {}
                }
                Some(LRESULT(0))
            }
            WM_MEDIA => {
                self.take_media();
                Some(LRESULT(0))
            }
            WM_NET => {
                self.take_net();
                Some(LRESULT(0))
            }
            WM_WALLPAPER => {
                self.wall_loading = false;
                let got = self.wall_out.lock().ok().and_then(|mut g| g.take());
                if let Some(b) = got {
                    if self.settings.glass == Glass::Frosted {
                        self.backdrops = b;
                        self.backdrop_ver += 1;
                        self.redraw_all();
                    }
                }
                self.trim_later();
                Some(LRESULT(0))
            }
            WM_FOREGROUND => {
                let was = self.paused();
                self.fullscreen = sys::fullscreen_in_front();
                self.place_z();
                if was != self.paused() {
                    self.pause_changed();
                }
                Some(LRESULT(0))
            }
            WM_SHOW_AGAIN => {
                if self.settings.hidden {
                    self.settings.hidden = false;
                    self.after_settings(true);
                }
                Some(LRESULT(0))
            }
            WM_WTSSESSION_CHANGE => {
                let was = self.paused();
                match wp.0 as u32 {
                    WTS_SESSION_LOCK => self.locked = true,
                    WTS_SESSION_UNLOCK => self.locked = false,
                    _ => {}
                }
                if was != self.paused() {
                    self.pause_changed();
                }
                Some(LRESULT(0))
            }
            WM_POWERBROADCAST => {
                if wp.0 as u32 == PBT_APMRESUMEAUTOMATIC {
                    self.tick();
                    self.fetch_weather(false);
                }
                None
            }
            WM_TIMECHANGE => {
                self.tick();
                None
            }
            WM_DISPLAYCHANGE => {
                unsafe {
                    let _ = SetTimer(Some(self.hub), T_SCREENS, 800, None);
                }
                None
            }
            WM_SETTINGCHANGE => {
                if wp.0 as u32 == SPI_SETDESKWALLPAPER.0 {
                    unsafe {
                        let _ = SetTimer(Some(self.hub), T_WALL, 400, None);
                    }
                }
                if wp.0 as u32 == SPI_SETWORKAREA.0 {
                    unsafe {
                        let _ = SetTimer(Some(self.hub), T_SCREENS, 800, None);
                    }
                }
                self.read_windows_look();
                None
            }
            WM_DWMCOLORIZATIONCOLORCHANGED => {
                self.read_windows_look();
                None
            }
            _ => None,
        }
    }

    /// Picks up a change to Windows' dark mode, accent colour or language.
    fn read_windows_look(&mut self) {
        let before = (self.win_dark, self.win_accent, self.win_h24, self.win_monday);
        self.win_dark = sys::windows_dark();
        self.win_accent = sys::windows_accent();
        self.win_h24 = sys::windows_uses_24h();
        self.win_monday = sys::windows_monday_first();
        let names = sys::names();
        let names_changed = names.months != self.names.months || names.days != self.names.days;
        self.names = names;
        if before != (self.win_dark, self.win_accent, self.win_h24, self.win_monday) || names_changed {
            self.redraw_all();
        }
    }

    fn pause_changed(&mut self) {
        if self.paused() {
            unsafe {
                let _ = KillTimer(Some(self.hub), T_CLOCK);
                let _ = KillTimer(Some(self.hub), T_SYS);
            }
            sys::trim_memory();
        } else {
            self.stats.restart();
            self.stats.read();
            self.now = sys::now();
            self.redraw_all();
            self.start_timers();
            self.fetch_weather(false);
        }
    }

    /// Does the clock need to tick every second right now?
    fn every_second(&self) -> bool {
        (self.shown(Kind::Clock) && self.settings.clock_seconds) || (self.shown(Kind::Music) && self.media.as_ref().map(|m| m.playing && m.duration > 0.0).unwrap_or(false))
    }

    fn start_timers(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hub), T_CLOCK);
            let _ = KillTimer(Some(self.hub), T_SYS);
            if self.paused() || self.wins.is_empty() {
                return;
            }
            let _ = SetTimer(Some(self.hub), T_CLOCK, sys::ms_to_next(self.every_second()), None);
            if self.shown(Kind::System) {
                let _ = SetTimer(Some(self.hub), T_SYS, 2000, None);
            }
        }
    }

    fn tick(&mut self) {
        let before = self.now;
        self.now = sys::now();
        let new_minute = (before.hour, before.minute, before.day) != (self.now.hour, self.now.minute, self.now.day);
        if new_minute || self.settings.clock_seconds {
            self.redraw(Kind::Clock);
        }
        if before.day != self.now.day || before.month != self.now.month {
            self.redraw(Kind::Calendar);
            self.redraw(Kind::Weather);
        }
        if self.media.as_ref().map(|m| m.playing).unwrap_or(false) {
            self.redraw(Kind::Music);
        }
        if new_minute && self.now.minute == 0 {
            // "Updated 2 h ago", when the forecast couldn't be refreshed.
            self.redraw(Kind::Weather);
        }
        unsafe {
            let _ = KillTimer(Some(self.hub), T_CLOCK);
            if !self.paused() && !self.wins.is_empty() {
                let _ = SetTimer(Some(self.hub), T_CLOCK, sys::ms_to_next(self.every_second()), None);
            }
        }
    }

    fn trim_later(&self) {
        unsafe {
            let _ = SetTimer(Some(self.hub), T_TRIM, 10_000, None);
        }
    }

    // ----- music -----

    fn take_media(&mut self) {
        let snap = self.media_shared.lock().ok().and_then(|mut g| g.take());
        let Some(snap) = snap else { return };
        let had = self.media.is_some();
        self.media = snap.map(|s| {
            let art = s.art.as_ref().and_then(|a| {
                if let Some((key, pix)) = &self.art {
                    if Arc::ptr_eq(key, a) {
                        return Some(pix.clone());
                    }
                }
                let size = IntSize::from_wh(media::ART, media::ART)?;
                let pix = Arc::new(Pixmap::from_vec(a.as_ref().clone(), size)?);
                self.art = Some((a.clone(), pix.clone()));
                Some(pix)
            });
            if art.is_none() {
                self.art = None;
            }
            Media {
                title: s.title,
                artist: s.artist,
                app: s.app,
                playing: s.playing,
                position: s.position,
                duration: s.duration,
                can_prev: s.can_prev,
                can_next: s.can_next,
                art,
            }
        });
        if self.media.is_none() {
            self.art = None;
        }
        self.media_at = Instant::now();
        if had != self.media.is_some() && self.settings.music_hide_when_idle {
            self.sync_windows();
            self.place_z();
        }
        self.redraw(Kind::Music);
        self.start_timers();
        self.trim_later();
    }

    // ----- weather -----

    fn fetch_weather(&mut self, force: bool) {
        let Some(city) = self.settings.weather_city.clone() else {
            self.weather_state = WeatherState::NoCity;
            return;
        };
        if !self.shown(Kind::Weather) || self.weather_busy || self.paused() {
            return;
        }
        if !force {
            if let Some((_, at)) = &self.weather {
                if at.elapsed().as_secs() < 30 * 60 && matches!(self.weather_state, WeatherState::Ready { .. }) {
                    return;
                }
            }
        }
        if self.weather.is_none() {
            self.weather_state = WeatherState::Loading { city: city.name.clone() };
            self.redraw(Kind::Weather);
        }
        self.weather_busy = true;
        let out = self.net_out.clone();
        let f = self.settings.fahrenheit;
        std::thread::spawn(move || {
            let a = net::forecast(&city, f);
            if let Ok(mut g) = out.lock() {
                g.push(a);
            }
            post(WM_NET, 0);
        });
    }

    fn find_city(&mut self, name: String) {
        self.weather_state = WeatherState::Loading { city: name.clone() };
        self.redraw(Kind::Weather);
        let out = self.net_out.clone();
        std::thread::spawn(move || {
            let a = net::find_place(&name);
            if let Ok(mut g) = out.lock() {
                g.push(a);
            }
            post(WM_NET, 0);
        });
    }

    fn take_net(&mut self) {
        let answers: Vec<net::Answer> = self.net_out.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default();
        for a in answers {
            match a {
                net::Answer::Place { asked, city, failed } => match city {
                    Some(c) => {
                        self.settings.weather_city = Some(c);
                        self.settings.place_mut(Kind::Weather).on = true;
                        self.weather = None;
                        self.save();
                        self.sync_windows();
                        self.place_z();
                        self.fetch_weather(true);
                    }
                    None => {
                        // Keep showing what was there before.
                        self.weather_state = match (&self.settings.weather_city, &self.weather) {
                            (Some(c), Some((w, _))) => WeatherState::Ready { city: c.name.clone(), w: w.clone(), age_min: 0 },
                            (Some(c), None) => WeatherState::Failed { city: c.name.clone(), last: None },
                            (None, _) => WeatherState::NoCity,
                        };
                        self.redraw(Kind::Weather);
                        let text = if failed {
                            "Glass Widgets couldn't reach the weather service. Check that this PC is online, then try again.".to_string()
                        } else {
                            format!("No place called \"{asked}\" was found. Try the city's name in English, without the country.")
                        };
                        // On its own thread, so the widgets keep running while it shows.
                        std::thread::spawn(move || sys::tell(HWND::default(), "Weather", &text));
                    }
                },
                net::Answer::Forecast { city, weather } => {
                    self.weather_busy = false;
                    // Ignore an answer for a city that has since changed.
                    if self.settings.weather_city.as_ref().map(|c| c.name != city).unwrap_or(true) {
                        self.fetch_weather(true);
                        continue;
                    }
                    let next_min = match weather {
                        Some(w) => {
                            self.weather = Some((w.clone(), Instant::now()));
                            self.weather_state = WeatherState::Ready { city, w, age_min: 0 };
                            30
                        }
                        None => {
                            self.weather_state = WeatherState::Failed { city, last: self.weather.as_ref().map(|w| w.0.clone()) };
                            5
                        }
                    };
                    unsafe {
                        let _ = SetTimer(Some(self.hub), T_WEATHER, next_min * 60 * 1000, None);
                    }
                    self.redraw(Kind::Weather);
                }
            }
        }
        self.trim_later();
    }

    // ----- wallpaper -----

    fn load_wallpaper(&mut self) {
        if self.settings.glass != Glass::Frosted || self.wall_loading {
            return;
        }
        self.wall_loading = true;
        let mons: Vec<R> = sys::monitors().iter().map(|m| m.rect).collect();
        let out = self.wall_out.clone();
        std::thread::spawn(move || {
            let b = wallpaper::load(&mons);
            if let Ok(mut g) = out.lock() {
                *g = Some(b);
            }
            post(WM_WALLPAPER, 0);
        });
    }

    // ----- tray -----

    fn add_tray(&mut self) {
        if self.tray_added {
            return;
        }
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hub,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon,
            ..Default::default()
        };
        let tip = sys::wide(APP_NAME);
        nid.szTip[..tip.len()].copy_from_slice(&tip);
        self.tray_added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
    }

    fn shutdown(&mut self) {
        let nid = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.hub, uID: 1, ..Default::default() };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.tray_added = false;
        for w in &mut self.wins {
            w.free();
        }
        self.wins.clear();
    }
}

/// Copies a widget's picture to its window.
fn present(w: &mut Win) {
    let (ww, wh) = (w.size.cx, w.size.cy);
    let n = (ww * wh * 4) as usize;
    let src = w.pix.data();
    if src.len() != n || w.bits.is_null() {
        return;
    }
    // tiny-skia gives premultiplied RGBA; Windows wants premultiplied BGRA.
    let dst = unsafe { std::slice::from_raw_parts_mut(w.bits as *mut u32, (ww * wh) as usize) };
    for (d, s) in dst.iter_mut().zip(src.chunks_exact(4)) {
        let p = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
        *d = (p & 0xFF00_FF00) | ((p >> 16) & 0xFF) | ((p & 0xFF) << 16);
    }
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    let zero = POINT::default();
    unsafe {
        let _ = UpdateLayeredWindow(w.hwnd, None, Some(&w.pos), Some(&w.size), Some(w.mem_dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA);
    }
}
