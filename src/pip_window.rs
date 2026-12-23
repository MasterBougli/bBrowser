//! The small window that stays above the others, in which picture-in-picture shows a site's player:
//! a page made for it, or a tab's own page lent to it.
//!
//! No title bar: the page inside draws one that appears under the mouse. A thin border is left
//! around the page, to resize the window by.

use std::cell::{Cell, RefCell};

use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Settings9};
use webview2_com::{take_pwstr, WebMessageReceivedEventHandler, WindowCloseRequestedEventHandler};
use windows::core::{w, Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, GetStockObject, MonitorFromWindow, ScreenToClient, BLACK_BRUSH, HBRUSH, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetCursorPos, GetWindowRect, LoadCursorW, PostMessageW, RegisterClassW, SetWindowPos,
    HMENU, HTBOTTOM, HTCAPTION, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_TOPMOST, IDC_ARROW,
    MINMAXINFO, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_SHOWWINDOW, WM_CLOSE, WM_GETMINMAXINFO, WM_MOVE, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCLBUTTONDOWN,
    WM_SIZE, WNDCLASSW, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_THICKFRAME,
};

const BORDER: i32 = 4;
const MARGIN: i32 = 24;
const MIN_SIZE: (i32, i32) = (240, 135);

/// Where the window was left: right and bottom edges, as it usually sits in that corner, and width.
/// The height follows from the shape of the video.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub right: i32,
    pub bottom: i32,
    pub width: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PipEvent {
    /// Windows asks the window to close (Alt+F4). The page has to do it, to take its player back.
    CloseAsked,
    /// The page has closed it.
    Closed,
    /// "Back to the tab" was clicked.
    Back,
}

type Listener = fn(PipEvent);

thread_local! {
    static CONTROLLER: RefCell<Option<ICoreWebView2Controller>> = const { RefCell::new(None) };
    /// The page shown is a tab's, which goes on without this window.
    static LENT: Cell<bool> = const { Cell::new(false) };
    static LISTENER: Cell<Option<Listener>> = const { Cell::new(None) };
}

pub struct PipWindow {
    pub hwnd: HWND,
}

impl PipWindow {
    /// Creates the window, hidden and empty.
    pub fn new(listener: Listener) -> windows::core::Result<Self> {
        LISTENER.set(Some(listener));
        let class = w!("bBrowserPip");
        unsafe {
            let instance = GetModuleHandleW(PCWSTR::null())?.into();
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                ..Default::default()
            });
            let style = WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN;
            let (ex_style, title) = (WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("PiP - bBrowser"));
            let hwnd = CreateWindowExW(ex_style, class, title, style, 0, 0, 480, 270, None, None::<HMENU>, Some(instance), None)?;
            Ok(Self { hwnd })
        }
    }

    /// Puts the page view in the window. Answers what the page that asked for the window gets.
    pub fn host(&self, controller: ICoreWebView2Controller) -> windows::core::Result<ICoreWebView2> {
        let mut token = 0i64;
        let core = unsafe {
            // Made inside a hidden window, it takes itself for hidden until told otherwise.
            controller.SetIsVisible(false)?;
            let core = controller.CoreWebView2()?;
            // For the strip the window is moved by (`app-region: drag`).
            if let Ok(settings) = core.Settings()?.cast::<ICoreWebView2Settings9>() {
                let _ = settings.SetIsNonClientRegionSupportEnabled(true);
            }
            core.add_WindowCloseRequested(
                &WindowCloseRequestedEventHandler::create(Box::new(|_, _| {
                    tell(PipEvent::Closed);
                    Ok(())
                })),
                &mut token,
            )?;
            core.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(|_, args| {
                    let mut message = PWSTR::null();
                    if args.is_some_and(|a| a.TryGetWebMessageAsString(&mut message).is_ok()) && take_pwstr(message) == "pip-back" {
                        tell(PipEvent::Back);
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            core
        };
        LENT.set(false);
        CONTROLLER.with(|c| *c.borrow_mut() = Some(controller));
        Ok(core)
    }

    /// Shows a tab's own page. Its caller puts it in this window, and back in the main one at the end.
    pub fn borrow_page(&self, controller: ICoreWebView2Controller) {
        LENT.set(true);
        CONTROLLER.with(|c| *c.borrow_mut() = Some(controller));
    }

    /// Gives the page the window's whole area again.
    pub fn lay_out(&self) {
        lay_out(self.hwnd);
    }

    /// The mouse button went down on the strip of a lent page: the window follows the mouse from now on.
    pub fn start_move(&self) {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
            let _ = ReleaseCapture();
            let at = LPARAM(((p.y as u16 as isize) << 16) | p.x as u16 as isize);
            // Posted: Windows moves the window from its own loop, until the button is released.
            let _ = PostMessageW(Some(self.hwnd), WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), at);
        }
    }

    /// Shows the window without taking the keyboard from the current one.
    /// `aspect` is the video's width over its height, `main` the window whose screen to use at first.
    pub fn show(&self, place: Option<Place>, aspect: f64, main: HWND) {
        let area = fit(place, aspect, work_area(main));
        // The place it was left at may be on a screen that is gone.
        unsafe {
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), area.left, area.top, area.right - area.left, area.bottom - area.top, flags);
        }
        let screen = work_area(self.hwnd);
        let visible = area.right.min(screen.right) - area.left.max(screen.left) > 80 && area.bottom.min(screen.bottom) - area.top.max(screen.top) > 60;
        if !visible {
            let area = fit(None, aspect, screen);
            unsafe {
                let _ = SetWindowPos(self.hwnd, None, area.left, area.top, area.right - area.left, area.bottom - area.top, SWP_NOACTIVATE);
            }
        }
        lay_out(self.hwnd);
        CONTROLLER.with(|c| {
            if let Some(controller) = c.borrow().as_ref() {
                let _ = unsafe { controller.SetIsVisible(true) };
            }
        });
    }

    pub fn place(&self) -> Option<Place> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.hwnd, &mut r).ok()? };
        Some(Place { right: r.right, bottom: r.bottom, width: r.right - r.left })
    }
}

impl Drop for PipWindow {
    fn drop(&mut self) {
        let controller = CONTROLLER.with(|c| c.borrow_mut().take());
        unsafe {
            if let Some(controller) = controller.filter(|_| !LENT.get()) {
                let _ = controller.Close();
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn tell(event: PipEvent) {
    if let Some(listener) = LISTENER.get() {
        listener(event);
    }
}

/// The window's area for a video of this shape: where it was left, or the bottom right corner.
fn fit(place: Option<Place>, aspect: f64, screen: RECT) -> RECT {
    let aspect = if aspect.is_finite() { aspect.clamp(0.4, 3.0) } else { 16.0 / 9.0 };
    let (screen_width, screen_height) = (screen.right - screen.left, screen.bottom - screen.top);
    let place = place.unwrap_or(Place { right: screen.right - MARGIN, bottom: screen.bottom - MARGIN, width: screen_width / 4 });
    // Never taller than most of the screen, which a vertical video could be.
    let tallest = (f64::from(screen_height) * 0.8 * aspect) as i32;
    let width = place.width.clamp(MIN_SIZE.0, tallest.max(MIN_SIZE.0));
    let height = (f64::from(width - 2 * BORDER) / aspect).round() as i32 + 2 * BORDER;
    RECT { left: place.right - width, top: place.bottom - height, right: place.right, bottom: place.bottom }
}

fn work_area(hwnd: HWND) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
    }
    info.rcWork
}

/// Gives the page everything but the border.
fn lay_out(hwnd: HWND) {
    CONTROLLER.with(|c| {
        let Ok(controller) = c.try_borrow() else { return };
        let Some(controller) = controller.as_ref() else { return };
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut r);
            let page = RECT { left: BORDER, top: BORDER, right: r.right - BORDER, bottom: r.bottom - BORDER };
            let _ = controller.SetBounds(page);
        }
    });
}

/// What part of the window a point is, seen from its top left corner.
fn hit(x: i32, y: i32, width: i32, height: i32) -> u32 {
    // Corners reach further along the border than it is thick, or they would be hard to catch.
    const CORNER: i32 = 14;
    let (left, right, top, bottom) = (x < CORNER, x >= width - CORNER, y < CORNER, y >= height - CORNER);
    let on_border = x < BORDER || y < BORDER || x >= width - BORDER || y >= height - BORDER;
    match (left, right, top, bottom) {
        _ if !on_border => HTCLIENT,
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        _ if x < BORDER => HTLEFT,
        _ if x >= width - BORDER => HTRIGHT,
        _ if y < BORDER => HTTOP,
        _ => HTBOTTOM,
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // The page area takes the place of the title bar and of Windows' own border.
        WM_NCCALCSIZE if wparam.0 != 0 => return LRESULT(0),
        WM_NCHITTEST => {
            let mut p = POINT { x: lparam.0 as i16 as i32, y: (lparam.0 >> 16) as i16 as i32 };
            let mut r = RECT::default();
            unsafe {
                let _ = ScreenToClient(hwnd, &mut p);
                let _ = GetClientRect(hwnd, &mut r);
            }
            return LRESULT(hit(p.x, p.y, r.right, r.bottom) as isize);
        }
        WM_GETMINMAXINFO => {
            // Windows passes a valid MINMAXINFO to fill in.
            let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
            info.ptMinTrackSize = POINT { x: MIN_SIZE.0, y: MIN_SIZE.1 };
            return LRESULT(0);
        }
        WM_SIZE => lay_out(hwnd),
        WM_MOVE => CONTROLLER.with(|c| {
            let Ok(controller) = c.try_borrow() else { return };
            if let Some(controller) = controller.as_ref() {
                let _ = unsafe { controller.NotifyParentWindowPositionChanged() };
            }
        }),
        WM_CLOSE => {
            tell(PipEvent::CloseAsked);
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };

    #[test]
    fn opens_in_the_corner_with_the_shape_of_the_video() {
        let r = fit(None, 16.0 / 9.0, SCREEN);
        assert_eq!((r.right, r.bottom, r.right - r.left), (1896, 1016, 480));
        assert_eq!(r.bottom - r.top - 2 * BORDER, 266);
    }

    #[test]
    fn a_vertical_video_stays_on_the_screen() {
        let r = fit(Some(Place { right: 1900, bottom: 1000, width: 900 }), 9.0 / 16.0, SCREEN);
        assert!(r.top >= 0 && r.right == 1900, "{r:?}");
    }

    #[test]
    fn the_border_resizes_and_the_rest_is_the_page() {
        assert_eq!(hit(200, 100, 480, 270), HTCLIENT);
        assert_eq!(hit(1, 1, 480, 270), HTTOPLEFT);
        assert_eq!(hit(479, 269, 480, 270), HTBOTTOMRIGHT);
        assert_eq!(hit(1, 100, 480, 270), HTLEFT);
        assert_eq!(hit(200, 269, 480, 270), HTBOTTOM);
    }
}
