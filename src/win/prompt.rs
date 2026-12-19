//! A small "type something" window, for the weather city and the note.

use std::cell::RefCell;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("GlassWidgets.Prompt");
const ID_OK: usize = 1;
const EM_SETSEL: u32 = 0x00B1;
const EM_SETLIMITTEXT: u32 = 0x00C5;
const ID_CANCEL: usize = 2;

struct State {
    edit: HWND,
    done: bool,
    result: Option<String>,
}

static OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn edit_text(h: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(h).max(0) as usize;
        let mut buf = vec![0u16; n + 1];
        let got = GetWindowTextW(h, &mut buf) as usize;
        String::from_utf16_lossy(&buf[..got.min(n)]).replace("\r\n", "\n")
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let finish = |ok: bool| {
        STATE.with(|s| {
            if let Some(st) = s.borrow_mut().as_mut() {
                st.result = if ok { Some(edit_text(st.edit)) } else { None };
                st.done = true;
            }
        });
    };
    match msg {
        WM_COMMAND => {
            match wp.0 & 0xFFFF {
                ID_OK => finish(true),
                ID_CANCEL => finish(false),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            finish(false);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Shows the box and waits. Returns None when cancelled.
pub fn input(title: &str, label: &str, initial: &str, multiline: bool) -> Option<String> {
    use std::sync::atomic::Ordering;
    // Only one box at a time (a double-click can ask twice).
    if OPEN.swap(true, Ordering::Relaxed) {
        return None;
    }
    let r = show(title, label, initial, multiline);
    OPEN.store(false, Ordering::Relaxed);
    r
}

fn show(title: &str, label: &str, initial: &str, multiline: bool) -> Option<String> {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: hinst,
            lpszClassName: CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(hinst), PCWSTR(1 as _)).unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as isize as _),
            ..Default::default()
        };
        RegisterClassW(&wc); // fails harmlessly the second time

        // Centre on the screen with the mouse, sized for its DPI.
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let (mut dpi, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy).is_err() {
            dpi = 96;
        }
        let sc = |v: i32| v * dpi as i32 / 96;
        let (cw, ch) = (sc(460), sc(if multiline { 330 } else { 150 }));
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let ex = WS_EX_DLGMODALFRAME | WS_EX_TOPMOST;
        let mut rc = RECT { left: 0, top: 0, right: cw, bottom: ch };
        let _ = AdjustWindowRectEx(&mut rc, style, false, ex);
        let (ww, wh) = (rc.right - rc.left, rc.bottom - rc.top);
        let work = mi.rcWork;
        let x = work.left + (work.right - work.left - ww) / 2;
        let y = work.top + (work.bottom - work.top - wh) / 2;
        let Ok(win) = CreateWindowExW(ex, CLASS, &HSTRING::from(title), style, x, y, ww, wh, None, None, Some(hinst), None) else {
            return None;
        };

        let font = CreateFontW(-sc(15), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let child = |cls: PCWSTR, text: &str, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE, x: i32, y: i32, w: i32, h: i32, id: usize| -> HWND {
            let h = CreateWindowExW(ex, cls, &HSTRING::from(text), WS_CHILD | WS_VISIBLE | style, x, y, w, h, Some(win), Some(HMENU(id as _)), Some(hinst), None)
                .unwrap_or_default();
            SendMessageW(h, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            h
        };
        let pad = sc(16);
        child(w!("STATIC"), label, WINDOW_STYLE(0), WINDOW_EX_STYLE(0), pad, pad, cw - 2 * pad, sc(22), 0);
        let (bw, bh) = (sc(92), sc(30));
        let edit_h = ch - pad - sc(30) - pad - bh - pad;
        let edit_style = if multiline {
            WINDOW_STYLE((ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL) as u32) | WS_VSCROLL | WS_TABSTOP
        } else {
            WINDOW_STYLE(ES_AUTOHSCROLL as u32) | WS_TABSTOP
        };
        let edit = child(w!("EDIT"), &initial.replace('\n', "\r\n"), edit_style, WS_EX_CLIENTEDGE, pad, pad + sc(30), cw - 2 * pad, if multiline { edit_h } else { sc(28) }, 100);
        SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(2000)), None);
        let by = ch - pad - bh;
        child(w!("BUTTON"), "OK", WINDOW_STYLE(BS_DEFPUSHBUTTON as u32) | WS_TABSTOP, WINDOW_EX_STYLE(0), cw - pad - 2 * bw - sc(8), by, bw, bh, ID_OK);
        child(w!("BUTTON"), "Cancel", WINDOW_STYLE(BS_PUSHBUTTON as u32) | WS_TABSTOP, WINDOW_EX_STYLE(0), cw - pad - bw, by, bw, bh, ID_CANCEL);

        STATE.with(|s| *s.borrow_mut() = Some(State { edit, done: false, result: None }));
        let _ = ShowWindow(win, SW_SHOW);
        let _ = SetForegroundWindow(win);
        let _ = SetFocus(Some(edit));
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));

        let mut msg = MSG::default();
        loop {
            if STATE.with(|s| s.borrow().as_ref().map(|st| st.done).unwrap_or(true)) {
                break;
            }
            if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                // Quitting: pass the quit on to the main loop.
                PostQuitMessage(msg.wParam.0 as i32);
                break;
            }
            if !IsDialogMessageW(win, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let result = STATE.with(|s| s.borrow_mut().take()).and_then(|st| st.result);
        let _ = DestroyWindow(win);
        let _ = DeleteObject(font.into());
        result
    }
}
