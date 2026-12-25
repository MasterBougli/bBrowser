//! Thin wrapper over the WebView2 COM API.
//!
//! Every WebView2 event handler only posts an [`EngineEvent`] to the app's queue; all state
//! changes happen later in `App::handle`, so handlers never re-enter app state.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    take_pwstr, AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler, BrowserExtensionEnableCompletedHandler, BrowserProcessExitedEventHandler,
    CapturePreviewCompletedHandler,
    ContainsFullScreenElementChangedEventHandler, ContentLoadingEventHandler, FocusChangedEventHandler,
    GetNonDefaultPermissionSettingsCompletedHandler, SetPermissionStateCompletedHandler,
    ExecuteScriptCompletedHandler, GetProcessExtendedInfosCompletedHandler,
    BrowserExtensionRemoveCompletedHandler, CallDevToolsProtocolMethodCompletedHandler, CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DevToolsProtocolEventReceivedEventHandler,
    DocumentTitleChangedEventHandler, DownloadStartingEventHandler, FaviconChangedEventHandler,
    GetCookiesCompletedHandler, GetFaviconCompletedHandler, HistoryChangedEventHandler, IsDocumentPlayingAudioChangedEventHandler,
    NavigationCompletedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, ProcessFailedEventHandler,
    ProfileAddBrowserExtensionCompletedHandler, ProfileGetBrowserExtensionsCompletedHandler, SourceChangedEventHandler,
    StateChangedEventHandler,
    TrySuspendCompletedHandler, WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
    WindowCloseRequestedEventHandler, ZoomFactorChangedEventHandler,
};
use windows::core::{Interface, BOOL, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_BUSY, HWND, RECT};
use windows::Win32::System::Com::IStream;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};

use crate::adblock::Blocklist;
use crate::filters::{Filters, Verdict};
use crate::guard::{watch_permissions, Guard, Reroute};
use crate::app::{post, Event};
use crate::devtools;
use crate::import::opera::{Cookie, SameSite};
use crate::logging::{debug, log};
use crate::shortcuts::{self, Modifiers, Shortcut};
use crate::site_rules::SiteRules;
use crate::i18n::tr;
use crate::tabs::TabId;

thread_local! {
    static BLOCKED_REQUESTS: Cell<u64> = const { Cell::new(0) };
    /// True while the *browser* is full screen (F11), which is the only time Esc is taken from
    /// the page. A page's own full screen is left alone: it exits on Esc by itself.
    static BROWSER_FULLSCREEN: Cell<bool> = const { Cell::new(false) };
}

pub fn set_browser_fullscreen(on: bool) {
    BROWSER_FULLSCREEN.with(|flag| flag.set(on));
}

pub fn blocked_requests() -> u64 {
    BLOCKED_REQUESTS.with(Cell::get)
}

pub enum EngineEvent {
    TitleChanged(String),
    SourceChanged(String),
    /// A page starts to load; whether it is the next stop of one that already had.
    NavigationStarting { redirected: bool },
    /// The page was stopped before it started: it is to be loaded from there instead.
    Reroute(Reroute),
    /// The site answered, or the engine shows its own page to say that it did not.
    ContentLoading { error: bool },
    /// The page took the keyboard, as when it is clicked.
    Focused,
    /// Why the page did not load; None when it did, or when the navigation was superseded.
    NavigationCompleted(Option<String>),
    /// A WebView2 process this tab used went away: what, why, and the hosts of the frames it ran.
    ProcessFailed { detail: String, frame_hosts: Vec<String> },
    HistoryChanged { can_back: bool, can_forward: bool },
    NewWindow(NewWindowRequest),
    CloseRequested,
    RendererGone,
    BrowserGone,
    Shortcut(Shortcut),
    SuspendFinished(bool),
    /// PNG bytes of the page's favicon; empty when the page has none.
    Favicon(Vec<u8>),
    /// The page entered or left HTML5 full screen (a video player, a slide deck).
    FullScreen(bool),
    /// Sent as the page goes to the background: whether it holds text the user has not sent.
    UnsavedInput(bool),
    /// The strip over a page lent to the picture-in-picture window was used.
    PipStrip(PipStrip),
    /// The page started or stopped playing sound (true even while muted).
    Audible(bool),
    /// The page's zoom changed by Ctrl+±/wheel, or WebView2 dropped such a zoom on the next page.
    /// Never for `set_zoom`.
    Zoom(f64),
}

#[derive(Clone, Copy, Debug)]
pub enum PipStrip {
    Move,
    Back,
    Close,
}

/// Reports, each time the page is hidden, whether a field the user typed into since it loaded
/// still has text. Checking then — a page is only discarded while in the background — instead of
/// on every keystroke also catches editors that empty themselves after sending (Claude, ClickUp
/// comments), which fire no input event when they do.
// ponytail: main frame only (a frame's messages need a handler per frame), so typing into an
// editor inside an iframe goes unseen; add ICoreWebView2Frame handlers if one matters.
const UNSAVED_INPUT_SCRIPT: &str = r#"(() => {
  if (window !== window.top || !window.chrome || !window.chrome.webview) return;
  const typed = new Set();
  // Leftover text in these is not the user's work.
  const skip = /^(search|password|hidden|checkbox|radio|file|range|color|button|submit|reset|image)$/;
  addEventListener('input', (e) => {
    const el = e.composedPath()[0];
    if (!e.isTrusted || !(el instanceof HTMLElement) || /^(combobox|searchbox)$/.test(el.getAttribute('role') || '')) return;
    if (el.isContentEditable || el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !skip.test(el.type))) typed.add(el);
  }, true);
  addEventListener('submit', () => typed.clear(), true);
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState !== 'hidden') return;
    for (const el of typed) if (!el.isConnected) typed.delete(el);
    const unsaved = [...typed].some((el) => ('value' in el ? el.value : el.innerText).trim() !== '');
    chrome.webview.postMessage(unsaved ? 'lb:unsaved' : 'lb:saved');
  });
})();"#;

/// `window.open()` / target=_blank / "open in new window" from a page.
pub struct NewWindowRequest {
    pub uri: String,
    pub args: ICoreWebView2NewWindowRequestedEventArgs,
    pub deferral: ICoreWebView2Deferral,
    /// Ctrl/middle click: open in a background tab without loading it yet.
    pub background: bool,
    /// Width over height, when the page asks for a size.
    pub aspect: Option<f64>,
}

impl NewWindowRequest {
    /// Tells WebView2 we handled the request without creating a window.
    pub fn complete_handled(&self) {
        unsafe {
            let _ = self.args.SetHandled(true);
            let _ = self.deferral.Complete();
        }
    }
}

const MIN_RUNTIME_VERSION: &str = "100.0.1185.36";

/// Where a download stands. Downloads belong to the browser, not to the tab that started them:
/// they go on when that tab closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadState {
    InProgress,
    Completed,
    /// The user canceled it in the download list.
    Canceled,
    /// Failed (network, disk, blocked); a resumed download reports InProgress again.
    Interrupted,
}

/// Tells downloads apart.
static NEXT_DOWNLOAD: AtomicU64 = AtomicU64::new(1);

/// Posts where download `id` stands.
fn report_download(id: u64, download: &ICoreWebView2DownloadOperation) -> windows::core::Result<()> {
    let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
    let mut path = PWSTR::null();
    unsafe {
        download.State(&mut state)?;
        download.ResultFilePath(&mut path)?;
    }
    let state = match state {
        COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS => DownloadState::InProgress,
        COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => DownloadState::Completed,
        _ => {
            let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
            let _ = unsafe { download.InterruptReason(&mut reason) };
            if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED {
                DownloadState::Canceled
            } else {
                DownloadState::Interrupted
            }
        }
    };
    post(Event::Download { id, state, path: take_pwstr(path) });
    Ok(())
}

fn post_engine(tab: TabId, event: EngineEvent) {
    post(Event::Engine(tab, event));
}

/// Reads an `IStream` (e.g. a favicon PNG) fully into memory.
fn read_stream(stream: &IStream) -> Vec<u8> {
    let mut out = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let mut read = 0u32;
        let hr = unsafe { stream.Read(chunk.as_mut_ptr() as *mut _, chunk.len() as u32, Some(&mut read)) };
        if read > 0 {
            out.extend_from_slice(&chunk[..read as usize]);
        }
        // Stop at end of stream (0 bytes) or on a hard error; a favicon is never this large.
        if read == 0 || hr.is_err() || out.len() > 2 * 1024 * 1024 {
            break;
        }
    }
    out
}

fn key_down(vk: u16) -> bool {
    unsafe { GetKeyState(vk as i32) < 0 }
}

fn modifiers() -> Modifiers {
    Modifiers { ctrl: key_down(VK_CONTROL.0), shift: key_down(VK_SHIFT.0), alt: key_down(VK_MENU.0) }
}

fn hresult_message(e: &windows::core::Error) -> String {
    format!("{} (0x{:08X})", e.message(), e.code().0)
}

/// Why a navigation failed, for the log. None when it loaded, or when it was cancelled (the user
/// went elsewhere first), which is not a failure.
fn navigation_error(args: &ICoreWebView2NavigationCompletedEventArgs) -> Option<String> {
    let (mut ok, mut status) = (BOOL(0), COREWEBVIEW2_WEB_ERROR_STATUS::default());
    unsafe {
        args.IsSuccess(&mut ok).ok()?;
        args.WebErrorStatus(&mut status).ok()?;
    }
    if ok.as_bool() || status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
        return None;
    }
    let name = match status {
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT => "certificate name mismatch",
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED => "certificate expired",
        COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS => "client certificate error",
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED => "certificate revoked",
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => "certificate invalid",
        COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE => "server unreachable",
        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "timeout",
        COREWEBVIEW2_WEB_ERROR_STATUS_ERROR_HTTP_INVALID_SERVER_RESPONSE => "invalid server response",
        COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED => "connection aborted",
        COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => "connection reset",
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "disconnected",
        COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT => "cannot connect",
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "host name not resolved",
        COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED => "redirect failed",
        COREWEBVIEW2_WEB_ERROR_STATUS_UNEXPECTED_ERROR => "unexpected error",
        COREWEBVIEW2_WEB_ERROR_STATUS_VALID_AUTHENTICATION_CREDENTIALS_REQUIRED => "login required",
        COREWEBVIEW2_WEB_ERROR_STATUS_VALID_PROXY_AUTHENTICATION_REQUIRED => "proxy login required",
        _ => "unknown error",
    };
    let mut http = 0;
    if let Ok(args2) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
        let _ = unsafe { args2.HttpStatusCode(&mut http) };
    }
    Some(if http > 0 { format!("{name} (status {}, HTTP {http})", status.0) } else { format!("{name} (status {})", status.0) })
}

/// What failed and why, plus the hosts of the frames the process ran (an iframe's renderer can
/// die while the page lives on, leaving a blank box), for the log.
fn process_failure(kind: COREWEBVIEW2_PROCESS_FAILED_KIND, args: &ICoreWebView2ProcessFailedEventArgs) -> (String, Vec<String>) {
    let kind_name = match kind {
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => "browser process exited",
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => "page renderer exited",
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => "page renderer unresponsive",
        COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED => "iframe renderer exited",
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED => "GPU process exited",
        COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED => "utility process exited",
        _ => "process exited",
    };
    let mut detail = format!("{kind_name} (kind {})", kind.0);
    let mut hosts = Vec::new();
    // ICoreWebView2ProcessFailedEventArgs2: runtime 95+, so always there on our minimum.
    let Ok(args2) = args.cast::<ICoreWebView2ProcessFailedEventArgs2>() else { return (detail, hosts) };
    unsafe {
        let (mut reason, mut exit, mut desc) = (COREWEBVIEW2_PROCESS_FAILED_REASON::default(), 0, PWSTR::null());
        let _ = args2.Reason(&mut reason);
        let _ = args2.ExitCode(&mut exit);
        let _ = args2.ProcessDescription(&mut desc);
        let reason_name = match reason {
            COREWEBVIEW2_PROCESS_FAILED_REASON_UNRESPONSIVE => "unresponsive",
            COREWEBVIEW2_PROCESS_FAILED_REASON_TERMINATED => "terminated",
            COREWEBVIEW2_PROCESS_FAILED_REASON_CRASHED => "crashed",
            COREWEBVIEW2_PROCESS_FAILED_REASON_LAUNCH_FAILED => "launch failed",
            COREWEBVIEW2_PROCESS_FAILED_REASON_OUT_OF_MEMORY => "out of memory",
            COREWEBVIEW2_PROCESS_FAILED_REASON_PROFILE_DELETED => "profile deleted",
            _ => "unexpected",
        };
        detail.push_str(&format!(", reason {reason_name}, exit code {exit:#x}"));
        let desc = take_pwstr(desc);
        if !desc.is_empty() {
            detail.push_str(&format!(", {desc}"));
        }
        // Held while iterating, as in `read_renderers`: the iterator doesn't keep it alive.
        let frames = args2.FrameInfosForFailedProcess().ok();
        if let Some(iter) = frames.as_ref().and_then(|c| c.GetIterator().ok()) {
            let mut has = BOOL(0);
            while iter.HasCurrent(&mut has).is_ok() && has.as_bool() {
                if let Ok(frame) = iter.GetCurrent() {
                    let mut src = PWSTR::null();
                    if frame.Source(&mut src).is_ok() {
                        hosts.extend(crate::url_input::host_of(&take_pwstr(src)));
                    }
                }
                if iter.MoveNext(&mut has).is_err() {
                    break;
                }
            }
        }
    }
    (detail, hosts)
}

/// Starts creating the shared WebView2 environment (browser process). `done` runs on the UI
/// thread once it is ready. An immediate error usually means the WebView2 Runtime is missing.
pub fn create_environment(
    user_data: &Path,
    browser_args: String,
    done: impl FnOnce(Result<ICoreWebView2Environment, String>) + 'static,
) -> Result<(), String> {
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        // The crate defaults to the SDK version (Edge 145+). Company VDIs often lag behind, so
        // accept any runtime from 100 on; newer features are detected with `cast()` at use.
        options.set_target_compatible_browser_version(MIN_RUNTIME_VERSION.to_string());
        options.set_additional_browser_arguments(browser_args);
        options.set_are_browser_extensions_enabled(true);
    }
    let options = ICoreWebView2EnvironmentOptions::from(options);
    let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, env| {
        done(match (result, env) {
            (Ok(()), Some(env)) => Ok(env),
            (Err(e), _) => Err(hresult_message(&e)),
            (Ok(()), None) => Err(tr!("webview2_returned_no_environment").into()),
        });
        Ok(())
    }));
    let folder = HSTRING::from(user_data.as_os_str());
    unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &options, &handler) }
        .map_err(|e| hresult_message(&e))
}

/// Has `done` run on the UI thread once the browser process has ended, which it does by itself after
/// its last WebView is closed. `false` when this runtime cannot tell.
pub fn on_browser_exit(env: &ICoreWebView2Environment, done: impl Fn() + 'static) -> bool {
    let Ok(env) = env.cast::<ICoreWebView2Environment5>() else { return false };
    let handler = BrowserProcessExitedEventHandler::create(Box::new(move |_, _| {
        done();
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { env.add_BrowserProcessExited(&handler, &mut token) }.is_ok()
}

/// The WebView2 Runtime's version, e.g. "141.0.3537.71".
pub fn browser_version(env: &ICoreWebView2Environment) -> String {
    let mut version = PWSTR::null();
    match unsafe { env.BrowserVersionString(&mut version) } {
        Ok(()) => take_pwstr(version),
        Err(e) => hresult_message(&e),
    }
}

/// The engine's processes, the main one first: it has to end before another engine can use the profile.
pub fn process_ids(env: &ICoreWebView2Environment) -> Vec<u32> {
    let mut ids = Vec::new();
    unsafe {
        let Some(infos) = env.cast::<ICoreWebView2Environment8>().ok().and_then(|env| env.GetProcessInfos().ok()) else {
            return ids;
        };
        let mut count = 0;
        let _ = infos.Count(&mut count);
        for info in (0..count).filter_map(|i| infos.GetValueAtIndex(i).ok()) {
            let (mut kind, mut id) = (COREWEBVIEW2_PROCESS_KIND::default(), 0);
            if info.Kind(&mut kind).is_err() || info.ProcessId(&mut id).is_err() {
                continue;
            }
            let at = if kind == COREWEBVIEW2_PROCESS_KIND_BROWSER { 0 } else { ids.len() };
            ids.insert(at, id as u32);
        }
    }
    ids
}

/// What WebView2 answers while an engine that was cut short (a crash, Task Manager) still holds the
/// profile. The environment is of no use after that, even once the profile is free.
const PROFILE_BUSY: HRESULT = ERROR_BUSY.to_hresult();

/// Starts creating a WebView2 controller as a child of `parent`.
pub fn create_controller(
    env: &ICoreWebView2Environment,
    parent: HWND,
    private: bool,
    done: impl FnOnce(Result<ICoreWebView2Controller, String>) + 'static,
) -> Result<(), String> {
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |result, controller| {
        let busy = matches!(&result, Err(e) if e.code() == PROFILE_BUSY);
        done(match (result, controller) {
            (Ok(()), Some(c)) => Ok(c),
            (Err(e), _) => Err(hresult_message(&e)),
            (Ok(()), None) => Err(tr!("webview2_returned_no_controller").into()),
        });
        if busy {
            post(Event::EngineBusy);
        }
        Ok(())
    }));
    unsafe {
        // A private tab gets a controller whose profile is in-memory: no cookies, cache or history
        // survive it. Needs ICoreWebView2Environment10; older runtimes simply get a normal tab.
        if private {
            if let Ok(env10) = env.cast::<ICoreWebView2Environment10>() {
                let options = env10.CreateCoreWebView2ControllerOptions().map_err(|e| hresult_message(&e))?;
                options.SetIsInPrivateModeEnabled(true).map_err(|e| hresult_message(&e))?;
                return env10
                    .CreateCoreWebView2ControllerWithOptions(parent, &options, &handler)
                    .map_err(|e| hresult_message(&e));
            }
            return Err(tr!("webview2_runtime_version_does_not").into());
        }
        env.CreateCoreWebView2Controller(parent, &handler).map_err(|e| hresult_message(&e))
    }
}

pub struct WebView {
    pub controller: ICoreWebView2Controller,
    pub core: ICoreWebView2,
    /// What its pages start with, when the ad blocker is on.
    scripts: Option<Rc<PageScripts>>,
}

impl Drop for WebView {
    fn drop(&mut self) {
        unsafe {
            let _ = self.controller.Close();
        }
    }
}

impl WebView {
    /// Configures a freshly created controller and hooks up all events for tab `tab`.
    pub fn attach(
        controller: ICoreWebView2Controller,
        env: &ICoreWebView2Environment,
        tab: TabId,
        guard: Rc<Guard>,
        blocker: Option<Blocker>,
    ) -> windows::core::Result<Self> {
        unsafe {
            controller.SetIsVisible(false)?;
            let core = controller.CoreWebView2()?;
            // From here on, an early `?` return drops `view`, which closes the controller.
            let mut view = Self { controller, core, scripts: None };
            let (controller, core) = (&view.controller, &view.core);

            let settings = core.Settings()?;
            settings.SetIsStatusBarEnabled(true)?;
            settings.SetAreDevToolsEnabled(true)?;
            settings.SetAreDefaultContextMenusEnabled(true)?;
            settings.SetIsZoomControlEnabled(true)?;
            if let Ok(s4) = settings.cast::<ICoreWebView2Settings4>() {
                let _ = s4.SetIsPasswordAutosaveEnabled(true);
                let _ = s4.SetIsGeneralAutofillEnabled(true);
            }

            let mut token = 0i64;
            watch_permissions(core, guard.clone())?;
            // The navigation last stopped to be started again elsewhere.
            let stopped = Rc::new(Cell::new(0u64));
            let stopped_id = stopped.clone();

            core.add_DocumentTitleChanged(
                &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(wv) = sender {
                        let mut title = PWSTR::null();
                        wv.DocumentTitle(&mut title)?;
                        post_engine(tab, EngineEvent::TitleChanged(take_pwstr(title)));
                    }
                    Ok(())
                })),
                &mut token,
            )?;

            core.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(wv) = sender {
                        let mut uri = PWSTR::null();
                        wv.Source(&mut uri)?;
                        post_engine(tab, EngineEvent::SourceChanged(take_pwstr(uri)));
                    }
                    Ok(())
                })),
                &mut token,
            )?;

            core.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    if let Some(elsewhere) = guard.check(&args) {
                        args.SetCancel(true)?;
                        let mut id = 0;
                        args.NavigationId(&mut id)?;
                        stopped.set(id);
                        post_engine(tab, EngineEvent::Reroute(elsewhere));
                        return Ok(());
                    }
                    let mut redirected = BOOL(0);
                    args.IsRedirected(&mut redirected)?;
                    post_engine(tab, EngineEvent::NavigationStarting { redirected: redirected.as_bool() });
                    Ok(())
                })),
                &mut token,
            )?;

            core.add_ContentLoading(
                &ContentLoadingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut error = BOOL(0);
                    args.IsErrorPage(&mut error)?;
                    post_engine(tab, EngineEvent::ContentLoading { error: error.as_bool() });
                    Ok(())
                })),
                &mut token,
            )?;

            controller.add_GotFocus(
                &FocusChangedEventHandler::create(Box::new(move |_, _| {
                    post_engine(tab, EngineEvent::Focused);
                    Ok(())
                })),
                &mut token,
            )?;

            core.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                    let mut id = 0;
                    if let Some(args) = &args {
                        args.NavigationId(&mut id)?;
                    }
                    if id == stopped_id.replace(0) && id != 0 {
                        return Ok(()); // The page goes on loading from its other address.
                    }
                    let error = args.as_ref().and_then(navigation_error);
                    post_engine(tab, EngineEvent::NavigationCompleted(error));
                    Ok(())
                })),
                &mut token,
            )?;

            core.add_HistoryChanged(
                &HistoryChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(wv) = sender {
                        let (mut back, mut fwd) = (BOOL(0), BOOL(0));
                        wv.CanGoBack(&mut back)?;
                        wv.CanGoForward(&mut fwd)?;
                        post_engine(
                            tab,
                            EngineEvent::HistoryChanged { can_back: back.as_bool(), can_forward: fwd.as_bool() },
                        );
                    }
                    Ok(())
                })),
                &mut token,
            )?;

            core.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut uri = PWSTR::null();
                    let (mut has_size, mut has_pos) = (BOOL(0), BOOL(0));
                    let (mut width, mut height) = (0, 0);
                    args.Uri(&mut uri)?;
                    if let Ok(features) = args.WindowFeatures() {
                        let _ = features.HasSize(&mut has_size);
                        let _ = features.HasPosition(&mut has_pos);
                        let _ = features.Width(&mut width);
                        let _ = features.Height(&mut height);
                    }
                    let deferral = args.GetDeferral()?;
                    // A sized/positioned window is a popup (e.g. a login dialog) that needs window.opener,
                    // so it always gets a live WebView. Ctrl/middle clicks become lazy background tabs.
                    let popup = has_size.as_bool() || has_pos.as_bool();
                    let background = !popup && (modifiers().ctrl || crate::win::page_background_click());
                    post_engine(
                        tab,
                        EngineEvent::NewWindow(NewWindowRequest {
                            uri: take_pwstr(uri),
                            args,
                            deferral,
                            background,
                            aspect: (width > 0 && height > 0).then(|| f64::from(width) / f64::from(height)),
                        }),
                    );
                    Ok(())
                })),
                &mut token,
            )?;

            core.add_ContainsFullScreenElementChanged(
                &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(wv) = sender {
                        let mut full = BOOL::from(false);
                        wv.ContainsFullScreenElement(&mut full)?;
                        post_engine(tab, EngineEvent::FullScreen(full.as_bool()));
                    }
                    Ok(())
                })),
                &mut token,
            )?;

            // Any page could send these, but all it gains is being frozen instead of discarded, or moving
            // the small window while it is in it.
            core.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut message = PWSTR::null();
                    if args.TryGetWebMessageAsString(&mut message).is_ok() {
                        match take_pwstr(message).as_str() {
                            "lb:unsaved" => post_engine(tab, EngineEvent::UnsavedInput(true)),
                            "lb:saved" => post_engine(tab, EngineEvent::UnsavedInput(false)),
                            "lb:pip-move" => post_engine(tab, EngineEvent::PipStrip(PipStrip::Move)),
                            "lb:pip-back" => post_engine(tab, EngineEvent::PipStrip(PipStrip::Back)),
                            "lb:pip-close" => post_engine(tab, EngineEvent::PipStrip(PipStrip::Close)),
                            _ => {}
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            // Optional: without it a tab can lose typed text when discarded, as before.
            let _ = core.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(UNSAVED_INPUT_SCRIPT),
                None::<&ICoreWebView2AddScriptToExecuteOnDocumentCreatedCompletedHandler>,
            );

            core.add_WindowCloseRequested(
                &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                    post_engine(tab, EngineEvent::CloseRequested);
                    Ok(())
                })),
                &mut token,
            )?;

            core.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    args.ProcessFailedKind(&mut kind)?;
                    let (detail, frame_hosts) = process_failure(kind, &args);
                    post_engine(tab, EngineEvent::ProcessFailed { detail, frame_hosts });
                    if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                        post_engine(tab, EngineEvent::BrowserGone);
                    } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                        post_engine(tab, EngineEvent::RendererGone);
                    }
                    Ok(())
                })),
                &mut token,
            )?;

            controller.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                    let mut vk = 0u32;
                    let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
                    args.KeyEventKind(&mut kind)?;
                    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                        return Ok(());
                    }
                    args.VirtualKey(&mut vk)?;
                    args.PhysicalKeyStatus(&mut status)?;
                    let shortcut = if BROWSER_FULLSCREEN.with(Cell::get) {
                        shortcuts::from_virtual_key_in_fullscreen(vk, modifiers())
                    } else {
                        shortcuts::from_virtual_key(vk, modifiers())
                    };
                    if let Some(shortcut) = shortcut {
                        args.SetHandled(true)?;
                        let repeat = status.WasKeyDown.as_bool();
                        if !repeat || matches!(shortcut, Shortcut::NextTab | Shortcut::PrevTab) {
                            post_engine(tab, EngineEvent::Shortcut(shortcut));
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;

            controller.add_ZoomFactorChanged(
                &ZoomFactorChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(controller) = sender {
                        let mut factor = 1.0;
                        controller.ZoomFactor(&mut factor)?;
                        post_engine(tab, EngineEvent::Zoom(factor));
                    }
                    Ok(())
                })),
                &mut token,
            )?;

            // Favicons: ICoreWebView2_15 (newer runtimes). Ignored on older ones.
            if let Ok(wv15) = core.cast::<ICoreWebView2_15>() {
                wv15.add_FaviconChanged(
                    &FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                        // The view comes from `sender`: the view holds this handler, so capturing
                        // the view would be a reference cycle it can never be freed from.
                        let Some(wv15) = sender.and_then(|s| s.cast::<ICoreWebView2_15>().ok()) else { return Ok(()) };
                        // A page without an icon has an empty FaviconUri; GetFavicon would still
                        // hand back WebView2's generic globe, which would then be cached as the
                        // site's icon and shadow one imported from another browser.
                        let mut uri = PWSTR::null();
                        wv15.FaviconUri(&mut uri)?;
                        if take_pwstr(uri).is_empty() {
                            post_engine(tab, EngineEvent::Favicon(Vec::new()));
                            return Ok(());
                        }
                        let handler = GetFaviconCompletedHandler::create(Box::new(move |result, stream| {
                            if result.is_ok() {
                                if let Some(stream) = stream {
                                    let bytes = read_stream(&stream);
                                    if !bytes.is_empty() {
                                        post_engine(tab, EngineEvent::Favicon(bytes));
                                    }
                                }
                            }
                            Ok(())
                        }));
                        let _ = wv15.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &handler);
                        Ok(())
                    })),
                    &mut token,
                )?;
            }

            // Sound: ICoreWebView2_8 (runtime 100 has it).
            if let Ok(wv8) = core.cast::<ICoreWebView2_8>() {
                wv8.add_IsDocumentPlayingAudioChanged(
                    &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |sender, _| {
                        if let Some(wv8) = sender.and_then(|s| s.cast::<ICoreWebView2_8>().ok()) {
                            let mut playing = BOOL(0);
                            wv8.IsDocumentPlayingAudio(&mut playing)?;
                            post_engine(tab, EngineEvent::Audible(playing.as_bool()));
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
            }

            // Downloads: watched for the toolbar's download button, but left to WebView2's own list.
            // Hiding that list (Handled = true) also hides SmartScreen's "keep this file?" prompt for
            // an .exe and the like: such a download then never finishes and keeps its file name
            // taken, so the next one is saved as "name (1)" even after the file is deleted.
            // ICoreWebView2_4 (runtime 92).
            if let Ok(wv4) = core.cast::<ICoreWebView2_4>() {
                wv4.add_DownloadStarting(
                    &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let download = args.DownloadOperation()?;
                        let id = NEXT_DOWNLOAD.fetch_add(1, Ordering::Relaxed);
                        let mut path = PWSTR::null();
                        args.ResultFilePath(&mut path)?;
                        debug!("download {id} starting: {}", take_pwstr(path));
                        // Always running first: the app lets only a running download finish, which
                        // is how it drops the repeats StateChanged sends.
                        post(Event::Download { id, state: DownloadState::InProgress, path: String::new() });
                        let mut token = 0i64;
                        download.add_StateChanged(
                            &StateChangedEventHandler::create(Box::new(move |sender, _| match sender {
                                Some(download) => report_download(id, &download),
                                None => Ok(()),
                            })),
                            &mut token,
                        )?;
                        // DownloadStarting can come when the file is nearly or fully done
                        // (WebView2Feedback#2890), and then no StateChanged ever follows; read where
                        // it stands now as well.
                        report_download(id, &download)
                    })),
                    &mut token,
                )?;
            }

            if let Some(blocker) = blocker {
                let scripts = install_blocker(core, env, tab, blocker)?;
                view.scripts = Some(scripts);
            }

            Ok(view)
        }
    }

    /// Runs `script` at the start of every document this view loads once `ready` is called. A page
    /// opened without waiting for that sometimes comes without the script.
    pub fn add_startup_script(&self, script: &str, ready: impl FnOnce() + 'static) {
        let ready = Rc::new(Cell::new(Some(ready)));
        let when_added = ready.clone();
        let handler = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |result, _| {
            if let Err(e) = result {
                log!("a startup script was refused: {}", hresult_message(&e));
            }
            if let Some(ready) = when_added.take() {
                ready();
            }
            Ok(())
        }));
        if let Err(e) = unsafe { self.core.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &handler) } {
            log!("cannot add a startup script: {}", hresult_message(&e));
            // Better the page without it than no page.
            if let Some(ready) = ready.take() {
                ready();
            }
        }
    }

    pub fn navigate(&self, url: &str) {
        if let Err(e) = unsafe { self.core.Navigate(&HSTRING::from(url)) } {
            // No URL in the log: it may be a private tab's.
            log!("navigate failed: {}", hresult_message(&e));
        }
    }

    /// Has the page start with what the user hides on its site as of now.
    pub fn refresh_scripts(&self) {
        if let Some(scripts) = &self.scripts {
            scripts.follow(&self.core, &self.source());
        }
    }

    /// The address of the page it shows.
    pub fn source(&self) -> String {
        let mut uri = PWSTR::null();
        unsafe { self.core.Source(&mut uri) }.map(|()| take_pwstr(uri)).unwrap_or_default()
    }

    pub fn go_back(&self) {
        unsafe {
            let _ = self.core.GoBack();
        }
    }

    pub fn go_forward(&self) {
        unsafe {
            let _ = self.core.GoForward();
        }
    }

    pub fn reload(&self) {
        unsafe {
            let _ = self.core.Reload();
        }
    }

    pub fn stop(&self) {
        unsafe {
            let _ = self.core.Stop();
        }
    }

    pub fn set_bounds(&self, bounds: RECT) {
        unsafe {
            let _ = self.controller.SetBounds(bounds);
        }
    }

    /// Puts the page in this window, if it is in another.
    pub fn set_parent(&self, window: HWND) {
        let mut current = HWND::default();
        unsafe {
            if self.controller.ParentWindow(&mut current).is_ok() && current != window {
                let _ = self.controller.SetParentWindow(window);
            }
        }
    }

    pub fn set_visible(&self, visible: bool) {
        unsafe {
            let _ = self.controller.SetIsVisible(visible);
        }
    }

    pub fn focus(&self) {
        unsafe {
            let _ = self.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }

    /// Freezes the page (must already be hidden). Falls back to the low memory target if the
    /// page refuses to suspend (e.g. it plays audio).
    pub fn try_suspend(&self, tab: TabId) {
        let Ok(wv3) = self.core.cast::<ICoreWebView2_3>() else { return };
        let handler = TrySuspendCompletedHandler::create(Box::new(move |result, ok| {
            post_engine(tab, EngineEvent::SuspendFinished(result.is_ok() && ok));
            Ok(())
        }));
        unsafe {
            if wv3.TrySuspend(&handler).is_err() {
                post_engine(tab, EngineEvent::SuspendFinished(false));
            }
        }
    }

    pub fn resume(&self) {
        if let Ok(wv3) = self.core.cast::<ICoreWebView2_3>() {
            unsafe {
                let _ = wv3.Resume();
            }
        }
    }

    pub fn set_low_memory(&self, low: bool) {
        if let Ok(wv19) = self.core.cast::<ICoreWebView2_19>() {
            let level =
                if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
            unsafe {
                let _ = wv19.SetMemoryUsageTargetLevel(level);
            }
        }
    }

    pub fn zoom(&self) -> f64 {
        let mut factor = 1.0;
        unsafe {
            let _ = self.controller.ZoomFactor(&mut factor);
        }
        factor
    }

    pub fn set_zoom(&self, factor: f64) {
        unsafe {
            let _ = self.controller.SetZoomFactor(factor);
        }
    }

    pub fn set_muted(&self, muted: bool) {
        if let Ok(wv8) = self.core.cast::<ICoreWebView2_8>() {
            unsafe {
                let _ = wv8.SetIsMuted(muted);
            }
        }
    }

    /// Runs JavaScript in the page. The result is the script's value encoded as JSON
    /// ("null" when it has none), matching WebView2's own ExecuteScript contract.
    pub fn execute_script(&self, script: &str, done: impl FnOnce(Result<String, String>) + 'static) {
        let handler = ExecuteScriptCompletedHandler::create(Box::new(move |result, json| {
            done(match result {
                Ok(()) => Ok(json),
                Err(e) => Err(hresult_message(&e)),
            });
            Ok(())
        }));
        if let Err(e) = unsafe { self.core.ExecuteScript(&HSTRING::from(script), &handler) } {
            log!("ExecuteScript failed: {}", hresult_message(&e));
        }
    }

    /// Captures the page as a PNG.
    /// Like [`WebView::execute_script`], but the script counts as a user's click (some features,
    /// like picture-in-picture, insist on one) and a promise is waited for. `done` gets the text it
    /// ends with, or "error: why".
    pub fn evaluate_as_user(&self, script: &str, done: impl FnOnce(String) + 'static) {
        let params = serde_json::json!({
            "expression": script, "userGesture": true, "awaitPromise": true, "returnByValue": true,
        });
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, json| {
            let answer = result.map_err(|e| hresult_message(&e)).and_then(|()| {
                let v: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
                v["result"]["value"].as_str().map(str::to_string).ok_or(json)
            });
            done(answer.unwrap_or_else(|e| format!("error: {e}")));
            Ok(())
        }));
        let (method, params) = (HSTRING::from("Runtime.evaluate"), HSTRING::from(params.to_string()));
        unsafe {
            let _ = self.core.CallDevToolsProtocolMethod(&method, &params, &handler);
        }
    }

    pub fn capture_png(&self, done: impl FnOnce(Result<Vec<u8>, String>) + 'static) {
        let Some(stream) = (unsafe { windows::Win32::UI::Shell::SHCreateMemStream(None) }) else {
            done(Err(tr!("cannot_create_image_buffer").into()));
            return;
        };
        let for_read = stream.clone();
        let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
            done(match result {
                Ok(()) => {
                    // Rewind before reading: CapturePreview leaves the stream at the end.
                    unsafe {
                        let _ = for_read.Seek(0, windows::Win32::System::Com::STREAM_SEEK_SET, None);
                    }
                    Ok(read_stream(&for_read))
                }
                Err(e) => Err(hresult_message(&e)),
            });
            Ok(())
        }));
        let started = unsafe {
            self.core.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &handler)
        };
        if let Err(e) = started {
            log!("CapturePreview failed: {}", hresult_message(&e));
        }
    }

    /// Opens WebView2's own DevTools window (fallback when docked DevTools can't be built).
    pub fn open_devtools_window(&self) {
        unsafe {
            let _ = self.core.OpenDevToolsWindow();
        }
    }

    pub fn open_downloads(&self) -> bool {
        match self.core.cast::<ICoreWebView2_9>() {
            Ok(wv9) => unsafe { wv9.OpenDefaultDownloadDialog().is_ok() },
            Err(_) => false,
        }
    }

    /// Dark asks pages for their dark look (prefers-color-scheme); off leaves it to Windows. The
    /// setting belongs to the tab's profile, which every normal tab shares.
    pub fn set_dark(&self, dark: bool) {
        let scheme = if dark { COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK } else { COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO };
        if let Ok(wv13) = self.core.cast::<ICoreWebView2_13>() {
            unsafe {
                if let Ok(profile) = wv13.Profile() {
                    let _ = profile.SetPreferredColorScheme(scheme);
                }
            }
        }
    }

    /// Darkens the page whatever its site thinks of it, or stops doing so.
    pub fn force_dark(&self, on: bool) {
        let params = if on { r#"{"enabled":true}"# } else { "{}" };
        unsafe {
            let _ = self.core.CallDevToolsProtocolMethod(
                windows::core::w!("Emulation.setAutoDarkModeOverride"),
                &HSTRING::from(params),
                None::<&ICoreWebView2CallDevToolsProtocolMethodCompletedHandler>,
            );
        }
    }

    /// What the user already answered this site, or chose for it. Without an answer from the engine
    /// `done` gets an empty list.
    pub fn permissions(&self, origin: &str, done: impl FnOnce(Vec<SitePermission>) + 'static) {
        let origin = origin.to_string();
        let done = Rc::new(Cell::new(Some(done)));
        let when_read = done.clone();
        let handler = GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |_, list| {
            if let Some(done) = when_read.take() {
                done(list.map(|list| unsafe { read_permissions(&list, &origin) }).unwrap_or_default());
            }
            Ok(())
        }));
        let asked = self.profile().is_some_and(|p| unsafe { p.GetNonDefaultPermissionSettings(&handler) }.is_ok());
        // Looked at only now: the engine answers later, and its answer needs `done`.
        if !asked {
            if let Some(done) = done.take() {
                done(Vec::new());
            }
        }
    }

    pub fn set_permission(&self, origin: &str, permission: SitePermission) {
        let Some(profile) = self.profile() else { return };
        let handler = SetPermissionStateCompletedHandler::create(Box::new(|result| {
            if let Err(e) = result {
                log!("cannot change a site's permission: {}", hresult_message(&e));
            }
            Ok(())
        }));
        let (kind, state) = (COREWEBVIEW2_PERMISSION_KIND(permission.kind), COREWEBVIEW2_PERMISSION_STATE(permission.state));
        if let Err(e) = unsafe { profile.SetPermissionState(kind, &HSTRING::from(origin), state, &handler) } {
            log!("cannot change a site's permission: {}", hresult_message(&e));
        }
    }

    pub fn profile(&self) -> Option<ICoreWebView2Profile7> {
        let wv13 = self.core.cast::<ICoreWebView2_13>().ok()?;
        unsafe { wv13.Profile().ok()?.cast::<ICoreWebView2Profile7>().ok() }
    }

    /// Adds cookies to this WebView's profile. Returns how many WebView2 took.
    pub fn add_cookies(&self, cookies: &[Cookie]) -> windows::core::Result<usize> {
        let mut added = 0;
        unsafe {
            let manager = self.core.cast::<ICoreWebView2_2>()?.CookieManager()?;
            for c in cookies {
                let (name, value) = (HSTRING::from(&c.name), HSTRING::from(&c.value));
                let (domain, path) = (HSTRING::from(&c.domain), HSTRING::from(&c.path));
                let Ok(cookie) = manager.CreateCookie(&name, &value, &domain, &path) else { continue };
                if let Some(expires) = c.expires {
                    cookie.SetExpires(expires)?;
                }
                cookie.SetIsSecure(c.secure)?;
                cookie.SetIsHttpOnly(c.http_only)?;
                cookie.SetSameSite(match c.same_site {
                    SameSite::None => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE,
                    SameSite::Lax => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX,
                    SameSite::Strict => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT,
                })?;
                added += usize::from(manager.AddOrUpdateCookie(&cookie).is_ok());
            }
        }
        Ok(added)
    }

    /// Asks how many cookies this WebView's profile holds.
    pub fn count_cookies(&self, done: impl FnOnce(usize) + 'static) -> windows::core::Result<()> {
        let handler = GetCookiesCompletedHandler::create(Box::new(move |result, list| {
            let mut count = 0u32;
            if let (Ok(()), Some(list)) = (result, list) {
                unsafe { list.Count(&mut count)? };
            }
            done(count as usize);
            Ok(())
        }));
        unsafe { self.core.cast::<ICoreWebView2_2>()?.CookieManager()?.GetCookies(PCWSTR::null(), &handler) }
    }

    /// Logs what the page reports about itself (see [`devtools::page_error`]) at debug level.
    /// This only listens; [`WebView::set_page_log`] makes the page report.
    pub fn watch_page_errors(&self, tab: TabId) {
        for event in devtools::PAGE_ERROR_EVENTS {
            let Ok(receiver) = (unsafe { self.core.GetDevToolsProtocolEventReceiver(&HSTRING::from(event)) }) else {
                continue;
            };
            let handler = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut json = PWSTR::null();
                unsafe { args.ParameterObjectAsJson(&mut json)? };
                if let Some(line) = devtools::page_error(event, &take_pwstr(json)) {
                    debug!("tab {tab}: page {line}");
                }
                Ok(())
            }));
            let mut token = 0i64;
            unsafe {
                let _ = receiver.add_DevToolsProtocolEventReceived(&handler, &mut token);
            }
        }
    }

    /// Starts or stops the page's error reports. Off unless the log is at debug level: with the
    /// Runtime domain on, every console call crosses to us and what it logged stays alive.
    pub fn set_page_log(&self, on: bool) {
        for domain in ["Runtime", "Log"] {
            let method = format!("{domain}.{}", if on { "enable" } else { "disable" });
            unsafe {
                let _ = self.core.CallDevToolsProtocolMethod(
                    &HSTRING::from(method),
                    &HSTRING::from("{}"),
                    None::<&ICoreWebView2CallDevToolsProtocolMethodCompletedHandler>,
                );
            }
        }
    }

    /// The main frame's id, the same kind of id [`renderer_frames`] reports. Needs ICoreWebView2_20.
    pub fn frame_id(&self) -> Option<u32> {
        let wv20 = self.core.cast::<ICoreWebView2_20>().ok()?;
        let mut id = 0;
        unsafe { wv20.FrameId(&mut id) }.ok()?;
        Some(id)
    }
}

/// One of the things a site may be allowed, in WebView2's own numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SitePermission {
    /// A `COREWEBVIEW2_PERMISSION_KIND`.
    pub kind: i32,
    /// A `COREWEBVIEW2_PERMISSION_STATE`: 0 ask, 1 allow, 2 refuse.
    pub state: i32,
}

unsafe fn read_permissions(list: &ICoreWebView2PermissionSettingCollectionView, origin: &str) -> Vec<SitePermission> {
    let mut count = 0;
    let _ = list.Count(&mut count);
    let mut found = Vec::new();
    for setting in (0..count).filter_map(|i| list.GetValueAtIndex(i).ok()) {
        let (mut kind, mut state, mut of) = (COREWEBVIEW2_PERMISSION_KIND::default(), COREWEBVIEW2_PERMISSION_STATE::default(), PWSTR::null());
        let read = setting.PermissionKind(&mut kind).and_then(|()| setting.PermissionState(&mut state)).and_then(|()| setting.PermissionOrigin(&mut of));
        if read.is_ok() && take_pwstr(of).trim_end_matches('/') == origin {
            found.push(SitePermission { kind: kind.0, state: state.0 });
        }
    }
    found
}

/// One WebView2 process. For a renderer, `pages` holds the main-frame id of every page it runs a
/// frame of: a cross-site iframe in a renderer of its own (ads, embeds, Polymarket's widgets)
/// counts toward the page that embeds it, which is what goes when that page is discarded.
pub struct EngineProcess {
    pub pid: u32,
    pub kind: &'static str,
    pub pages: Vec<u32>,
}

/// Every WebView2 process but crashpad, for per-tab memory and the trace log's breakdown. Needs
/// ICoreWebView2Environment13; older runtimes never call `done`.
pub fn engine_processes(env: &ICoreWebView2Environment, done: impl FnOnce(Vec<EngineProcess>) + 'static) {
    let Ok(env13) = env.cast::<ICoreWebView2Environment13>() else { return };
    let handler = GetProcessExtendedInfosCompletedHandler::create(Box::new(move |result, infos| {
        if let (Ok(()), Some(infos)) = (result, infos) {
            done(unsafe { read_processes(&infos) });
        }
        Ok(())
    }));
    unsafe {
        let _ = env13.GetProcessExtendedInfos(&handler);
    }
}

unsafe fn read_processes(infos: &ICoreWebView2ProcessExtendedInfoCollection) -> Vec<EngineProcess> {
    let mut out = Vec::new();
    let mut count = 0;
    let _ = infos.Count(&mut count);
    for i in 0..count {
        let Ok(info) = infos.GetValueAtIndex(i) else { continue };
        let Ok(process) = info.ProcessInfo() else { continue };
        let (mut kind, mut pid) = (COREWEBVIEW2_PROCESS_KIND::default(), 0);
        if process.Kind(&mut kind).is_err() || process.ProcessId(&mut pid).is_err() {
            continue;
        }
        let kind = match kind {
            COREWEBVIEW2_PROCESS_KIND_BROWSER => "browser",
            COREWEBVIEW2_PROCESS_KIND_RENDERER => "renderer",
            COREWEBVIEW2_PROCESS_KIND_GPU => "gpu",
            COREWEBVIEW2_PROCESS_KIND_UTILITY => "utility",
            _ => "other",
        };
        let mut pages = Vec::new();
        // Keep the collection alive while iterating: WebView2 154's iterator doesn't hold a
        // reference to it, and iterating after dropping it crashed in EmbeddedBrowserWebView.dll.
        let collection = if kind == "renderer" { info.AssociatedFrameInfos().ok() } else { None };
        if let Some(iter) = collection.as_ref().and_then(|c| c.GetIterator().ok()) {
            let mut has = BOOL(0);
            while iter.HasCurrent(&mut has).is_ok() && has.as_bool() {
                if let Some(page) = iter.GetCurrent().ok().and_then(|f| main_frame_id(f)) {
                    if !pages.contains(&page) {
                        pages.push(page);
                    }
                }
                if iter.MoveNext(&mut has).is_err() {
                    break;
                }
            }
        }
        out.push(EngineProcess { pid: pid as u32, kind, pages });
    }
    out
}

/// The id of the main frame above `frame` (itself if it is one); None if a link has no id. The
/// parents are a snapshot taken with the process list, so they agree with it.
unsafe fn main_frame_id(frame: ICoreWebView2FrameInfo) -> Option<u32> {
    let mut frame = frame.cast::<ICoreWebView2FrameInfo2>().ok()?;
    // A depth cap, so a malformed chain can't spin the UI thread.
    for _ in 0..32 {
        match frame.ParentFrameInfo().ok().and_then(|p| p.cast::<ICoreWebView2FrameInfo2>().ok()) {
            Some(parent) => frame = parent,
            None => break,
        }
    }
    let mut id = 0;
    (frame.FrameId(&mut id).is_ok() && id != 0).then_some(id)
}

/// What decides which requests go out: the user's own domains, and the filter lists.
#[derive(Clone)]
pub struct Blocker {
    pub domains: Rc<Blocklist>,
    pub filters: Rc<Filters>,
    /// What the user hid by hand.
    pub sites: Rc<SiteRules>,
}

/// The scripts the pages of one view start with, as they stand now.
struct PageScripts {
    blocker: Blocker,
    given: RefCell<Vec<Rc<PageScript>>>,
}

struct PageScript {
    text: String,
    /// What the engine calls it, once it has taken it.
    id: RefCell<Option<String>>,
    dropped: Cell<bool>,
}

impl PageScripts {
    /// Gives the engine what this page needs. A script that stays is left alone: the engine takes a new
    /// one a little later, and a page that loads fast would start without it.
    fn follow(&self, core: &ICoreWebView2, url: &str) {
        let wanted: Vec<String> = [self.blocker.filters.page_script(url), self.blocker.sites.hide_script(url)].into_iter().flatten().collect();
        let mut given = self.given.borrow_mut();
        given.retain(|script| {
            let keep = wanted.contains(&script.text);
            if !keep {
                script.dropped.set(true);
                if let Some(id) = script.id.take() {
                    let _ = unsafe { core.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(id)) };
                }
            }
            keep
        });
        for text in wanted {
            if given.iter().any(|script| script.text == text) {
                continue;
            }
            let script = Rc::new(PageScript { text, id: RefCell::default(), dropped: Cell::new(false) });
            let (taken, engine) = (script.clone(), core.clone());
            let handler = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |result, id| {
                if result.is_ok() && taken.dropped.get() {
                    let _ = unsafe { engine.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(id)) };
                } else if result.is_ok() {
                    *taken.id.borrow_mut() = Some(id);
                }
                Ok(())
            }));
            let _ = unsafe { core.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(&script.text), &handler) };
            given.push(script);
        }
    }
}

impl Blocker {
    fn check(&self, url: &str, page: &str, kind: &str) -> Verdict {
        if self.domains.is_blocked_url(url) && !self.filters.is_ready() || self.domains.is_users(url) {
            return Verdict::Block;
        }
        self.filters.check(url, page, kind)
    }
}

/// The filter lists' name for a kind of request; `None` for the page itself, which is never blocked.
fn request_kind(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT, is_page: bool) -> Option<&'static str> {
    Some(match context {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT if is_page => return None,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "sub_frame",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xhr",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        _ => "other",
    })
}

/// Blocks what the lists block, with an empty 403 or a harmless stand-in, and gives each page the
/// script that hides the rest.
fn install_blocker(
    core: &ICoreWebView2,
    env: &ICoreWebView2Environment,
    tab: TabId,
    blocker: Blocker,
) -> windows::core::Result<Rc<PageScripts>> {
    let page_scripts = Rc::new(PageScripts { blocker: blocker.clone(), given: RefCell::default() });
    let page = Rc::new(RefCell::new(String::new()));
    let mut token = 0i64;
    unsafe {
        let (scripts, address) = (page_scripts.clone(), page.clone());
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |core, args| {
                let (Some(core), Some(args)) = (core, args) else { return Ok(()) };
                let mut uri = PWSTR::null();
                args.Uri(&mut uri)?;
                let uri = take_pwstr(uri);
                scripts.follow(&core, &uri);
                *address.borrow_mut() = uri;
                Ok(())
            })),
            &mut token,
        )?;
        // For a page that was faster than the engine took its script. Hiding twice does no harm.
        let (sites, address) = (blocker.sites.clone(), page.clone());
        core.add_ContentLoading(
            &ContentLoadingEventHandler::create(Box::new(move |core, _| {
                if let (Some(core), Some(script)) = (core, sites.hide_script(&address.borrow())) {
                    let _ = core.ExecuteScript(&HSTRING::from(script), None::<&ICoreWebView2ExecuteScriptCompletedHandler>);
                }
                Ok(())
            })),
            &mut token,
        )?;

        let everything = HSTRING::from("*");
        match core.cast::<ICoreWebView2_22>() {
            // Also covers service workers, which the legacy filter misses.
            Ok(wv22) => wv22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                &everything,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?,
            Err(_) => core.AddWebResourceRequestedFilter(&everything, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?,
        }
        let env = env.clone();
        core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let request = args.Request()?;
                let mut uri = PWSTR::null();
                request.Uri(&mut uri)?;
                let uri = take_pwstr(uri);
                let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                args.ResourceContext(&mut context)?;
                let page = page.borrow();
                let is_page = page.split('#').next() == uri.split('#').next();
                let Some(kind) = request_kind(context, is_page) else { return Ok(()) };
                // The frame that asks is told by the referrer; the page itself will do without one.
                let mut referrer = PWSTR::null();
                let asked = request.Headers()?.GetHeader(windows::core::w!("Referer"), &mut referrer);
                let referrer = if asked.is_ok() { take_pwstr(referrer) } else { String::new() };
                let from = if referrer.is_empty() { page.as_str() } else { &referrer };
                let response = match blocker.check(&uri, from, kind) {
                    Verdict::Allow => return Ok(()),
                    Verdict::Block => env.CreateWebResourceResponse(None::<&IStream>, 403, &HSTRING::from("Blocked"), &HSTRING::new())?,
                    Verdict::Replace { mime, body } => {
                        let headers = HSTRING::from(format!("Content-Type: {mime}\r\n{}", crate::filters::allowed_reader(kind, &referrer)));
                        let body = windows::Win32::UI::Shell::SHCreateMemStream(Some(&body));
                        env.CreateWebResourceResponse(body.as_ref(), 200, &HSTRING::from("OK"), &headers)?
                    }
                };
                args.SetResponse(&response)?;
                BLOCKED_REQUESTS.with(|c| c.set(c.get() + 1));
                // A site that half works often needs something the lists block.
                debug!("tab {tab}: blocked a request to {}", crate::url_input::host_of(&uri).unwrap_or_default());
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(page_scripts)
}

// ---------------------------------------------------------------------------------------------
// Extensions

#[derive(Clone, Debug)]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

fn extension_info(ext: &ICoreWebView2BrowserExtension) -> windows::core::Result<ExtensionInfo> {
    let (mut id, mut name, mut enabled) = (PWSTR::null(), PWSTR::null(), BOOL(0));
    unsafe {
        ext.Id(&mut id)?;
        ext.Name(&mut name)?;
        ext.IsEnabled(&mut enabled)?;
    }
    Ok(ExtensionInfo { id: take_pwstr(id), name: take_pwstr(name), enabled: enabled.as_bool() })
}

fn with_extension_list(
    profile: &ICoreWebView2Profile7,
    done: impl FnOnce(Result<Vec<ICoreWebView2BrowserExtension>, String>) + 'static,
) {
    let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |result, list| {
        let extensions = (|| -> windows::core::Result<Vec<ICoreWebView2BrowserExtension>> {
            result?;
            let mut out = Vec::new();
            if let Some(list) = list {
                let mut count = 0u32;
                unsafe {
                    list.Count(&mut count)?;
                    for i in 0..count {
                        out.push(list.GetValueAtIndex(i)?);
                    }
                }
            }
            Ok(out)
        })();
        done(extensions.map_err(|e| hresult_message(&e)));
        Ok(())
    }));
    if let Err(e) = unsafe { profile.GetBrowserExtensions(&handler) } {
        log!("GetBrowserExtensions failed: {}", hresult_message(&e));
    }
}

pub fn list_extensions(profile: &ICoreWebView2Profile7, done: impl FnOnce(Result<Vec<ExtensionInfo>, String>) + 'static) {
    with_extension_list(profile, move |result| {
        done(result.map(|list| list.iter().filter_map(|e| extension_info(e).ok()).collect()));
    });
}

/// Installs an unpacked extension folder; returns its id and name.
pub fn add_extension(
    profile: &ICoreWebView2Profile7,
    folder: &Path,
    done: impl FnOnce(Result<ExtensionInfo, String>) + 'static,
) {
    let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |result, ext| {
        done(match (result, ext) {
            (Ok(()), Some(ext)) => extension_info(&ext).map_err(|e| hresult_message(&e)),
            (Err(e), _) => Err(hresult_message(&e)),
            (Ok(()), None) => Err(tr!("no_extension_returned").into()),
        });
        Ok(())
    }));
    let path = HSTRING::from(folder.as_os_str());
    if let Err(e) = unsafe { profile.AddBrowserExtension(&path, &handler) } {
        log!("AddBrowserExtension failed: {}", hresult_message(&e));
    }
}

pub enum ExtensionChange {
    Enable(bool),
    Remove,
}

pub fn change_extension(
    profile: &ICoreWebView2Profile7,
    id: String,
    change: ExtensionChange,
    done: impl FnOnce(Result<(), String>) + 'static,
) {
    with_extension_list(profile, move |result| {
        let ext = match result {
            Ok(list) => list.into_iter().find(|e| extension_info(e).is_ok_and(|i| i.id == id)),
            Err(e) => return done(Err(e)),
        };
        let Some(ext) = ext else { return done(Err(tr!("extension_not_found").into())) };
        let outcome = unsafe {
            match change {
                ExtensionChange::Enable(enabled) => {
                    let handler = BrowserExtensionEnableCompletedHandler::create(Box::new(move |result| {
                        done(result.map_err(|e| hresult_message(&e)));
                        Ok(())
                    }));
                    ext.Enable(enabled, &handler)
                }
                ExtensionChange::Remove => {
                    let handler = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |result| {
                        done(result.map_err(|e| hresult_message(&e)));
                        Ok(())
                    }));
                    ext.Remove(&handler)
                }
            }
        };
        if let Err(e) = outcome {
            log!("extension change failed: {}", hresult_message(&e));
        }
    });
}
