//! The icon near the clock, and the Windows notifications that hang from it.

use std::cell::{Cell, RefCell};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_LARGE_ICON, NIIF_RESPECT_QUIET_TIME, NIIF_USER,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, LoadImageW, RegisterClassW, RegisterWindowMessageW, HICON, HMENU, IMAGE_ICON,
    LR_DEFAULTSIZE, LR_SHARED, WINDOW_EX_STYLE, WM_APP, WM_CONTEXTMENU, WM_USER, WNDCLASSW, WS_POPUP,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrayEvent {
    /// The icon was clicked, or chosen with the keyboard.
    Open,
    Menu,
    NotificationClicked,
}

const CALLBACK: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;
// The shell's own messages, missing from the `windows` crate as plain numbers.
const NIN_SELECT: u32 = WM_USER;
const NIN_KEYSELECT: u32 = WM_USER + 1;
const NIN_BALLOONUSERCLICK: u32 = WM_USER + 5;

type Listener = Box<dyn Fn(TrayEvent)>;

thread_local! {
    static WINDOW: Cell<Option<HWND>> = const { Cell::new(None) };
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
    /// What Explorer broadcasts once it has restarted, with every icon gone.
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

/// Puts the icon near the clock. `listener` runs on this thread.
pub fn show(listener: impl Fn(TrayEvent) + 'static) {
    if WINDOW.get().is_some() {
        return;
    }
    LISTENER.with(|l| *l.borrow_mut() = Some(Box::new(listener)));
    unsafe {
        TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let instance = GetModuleHandleW(PCWSTR::null()).map(|h| h.into()).unwrap_or_default();
        let class = w!("bBrowserTray");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: instance, lpszClassName: class, ..Default::default() });
        // Never shown, but top-level: a message-only window would not hear that Explorer restarted.
        let window = CreateWindowExW(WINDOW_EX_STYLE::default(), class, None, WS_POPUP, 0, 0, 0, 0, None, None::<HMENU>, Some(instance), None);
        if let Ok(hwnd) = window {
            WINDOW.set(Some(hwnd));
            add_icon(hwnd);
        }
    }
}

pub fn hide() {
    if let Some(hwnd) = WINDOW.take() {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// The window a menu opened from the icon must belong to, or it would not close on a click elsewhere.
pub fn window() -> Option<HWND> {
    WINDOW.get()
}

/// Shows a Windows notification; without the icon there is nothing to hang it from. Windows itself
/// holds it back while "do not disturb" is on.
pub fn notify(title: &str, text: &str) {
    let Some(hwnd) = WINDOW.get() else { return };
    let mut data = data(hwnd);
    data.uFlags = NIF_INFO | NIF_SHOWTIP;
    data.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON | NIIF_RESPECT_QUIET_TIME;
    data.hBalloonIcon = icon(32);
    copy(&mut data.szInfoTitle, title);
    copy(&mut data.szInfo, text);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: ICON_ID, ..Default::default() }
}

fn add_icon(hwnd: HWND) {
    let mut data = data(hwnd);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    data.uCallbackMessage = CALLBACK;
    data.hIcon = icon(16);
    copy(&mut data.szTip, "bBrowser");
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
    }
}

fn icon(size: i32) -> HICON {
    // MAKEINTRESOURCE(1), the `1 ICON` of assets/bbrowser.rc: an id, never dereferenced.
    const ICON_RESOURCE: PCWSTR = PCWSTR(std::ptr::without_provenance(1));
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).map(|h| h.into()).unwrap_or_default();
        LoadImageW(Some(instance), ICON_RESOURCE, IMAGE_ICON, size, size, LR_DEFAULTSIZE | LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default()
    }
}

/// Copies as much of `text` as fits, without cutting a character in two, and ends it with a zero.
fn copy(target: &mut [u16], text: &str) {
    let mut len = 0;
    for c in text.chars() {
        if len + c.len_utf16() >= target.len() {
            break;
        }
        c.encode_utf16(&mut target[len..]);
        len += c.len_utf16();
    }
    target[len] = 0;
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == CALLBACK {
        let event = match lparam.0 as u32 & 0xffff {
            NIN_SELECT | NIN_KEYSELECT => Some(TrayEvent::Open),
            WM_CONTEXTMENU => Some(TrayEvent::Menu),
            NIN_BALLOONUSERCLICK => Some(TrayEvent::NotificationClicked),
            _ => None,
        };
        if let Some(event) = event {
            LISTENER.with(|l| {
                if let Some(listener) = l.borrow().as_ref() {
                    listener(event);
                }
            });
        }
        return LRESULT(0);
    }
    if msg != 0 && msg == TASKBAR_CREATED.get() {
        add_icon(hwnd);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_between_characters() {
        let mut target = [9u16; 4];
        copy(&mut target, "ab😀");
        assert_eq!(target, [b'a' as u16, b'b' as u16, 0, 9]);
        copy(&mut target, "é");
        assert_eq!(target[..2], [0xe9, 0]);
        copy(&mut target, "abcdef");
        assert_eq!(target[3], 0);
    }
}
