//! The browser: owns the tabs and WebViews, reacts to UI and WebView2 events.
//!
//! Everything runs on the UI thread. UI callbacks and WebView2 event handlers only `post()` an
//! [`Event`]; the queue is drained from a zero-delay Slint timer, so `App::handle` is never
//! re-entered while it is already running.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};
use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Controller, ICoreWebView2Environment};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

use crate::adblock::Blocklist;
use crate::config::{Config, DevtoolsDock, VideoDecoding};
use crate::favicon::{self, FaviconCache};
use crate::import::{self, Profile};
use crate::logging::{self, debug, log, trace, Level};
use crate::memory;
use crate::paths::Paths;
use crate::platform::{self, MenuItem};
use crate::shortcuts::{self, Shortcut};
use crate::storage::{
    self, Bookmarks, FolderEntry, History, Session, SessionTab, SuggestionKind, WindowState, ZoomLevels, OTHER_FOLDER,
};
use crate::tabs::{self, Action, MemoryState, Policy, Residency, TabId, TabSnapshot};
use crate::i18n::{self, tr};
use crate::url_input;
use crate::webview::{self, DownloadState, EngineEvent, ExtensionChange, ExtensionInfo, NewWindowRequest, WebView};
use crate::{crx, devtools, mcp, update, win};

use bbrowser_ui::*;

mod address_bar;
mod anime_sama;
mod bookmarks;
mod commands;
mod dark_pages;
mod devtools_pane;
mod downloads;
mod extensions;
mod filter_lists;
mod hello;
mod history;
mod https_first;
mod import_opera;
mod import_page;
mod kept_tabs;
mod leaks;
mod mcp_calls;
mod memory_policy;
mod menus;
mod page_events;
mod passwords;
mod periodic;
mod picker;
mod pip;
mod refresh;
mod settings;
mod site_menu;
mod split_view;
mod startup;
mod strict_sites;
mod switches;
mod tab_menu;
mod tray_icon;
mod tab_list;
mod updates;
mod video_decoding;
mod views;

use commands::*;
use import_opera::*;
use import_page::*;
use mcp_calls::*;

const WEBVIEW2_DOWNLOAD: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

/// A page, its URL and its tab title.
type InternalPage = (Page, &'static str, fn() -> &'static str);

/// Internal pages are tabs whose URL names the page, so they open, switch and close like any other
/// tab (Chrome's chrome:// pages).
const INTERNAL_PAGES: [InternalPage; 6] = [
    (Page::Bookmarks, "bbrowser://bookmarks", || tr!("bookmarks")),
    (Page::History, "bbrowser://history", || tr!("history")),
    (Page::Extensions, "bbrowser://extensions", || "Extensions"),
    (Page::Settings, "bbrowser://settings", || tr!("settings")),
    (Page::Import, "bbrowser://import", || tr!("import_from_another_browser")),
    (Page::Passwords, "bbrowser://passwords", || tr!("passwords")),
];

/// The config's dock side as the UI names it, and back.
fn dock_side(dock: DevtoolsDock) -> DockSide {
    match dock {
        DevtoolsDock::Bottom => DockSide::Bottom,
        DevtoolsDock::Left => DockSide::Left,
        DevtoolsDock::Right => DockSide::Right,
    }
}

fn devtools_dock(side: DockSide) -> DevtoolsDock {
    match side {
        DockSide::Bottom => DevtoolsDock::Bottom,
        DockSide::Left => DevtoolsDock::Left,
        DockSide::Right => DevtoolsDock::Right,
    }
}

/// What a tab with this URL shows.
fn page_of(url: &str) -> Page {
    if url.is_empty() {
        return Page::NewTab;
    }
    INTERNAL_PAGES.iter().find(|p| p.1 == url).map_or(Page::Web, |p| p.0)
}

// ---------------------------------------------------------------------------------------------
// Event queue

pub enum Event {
    Ui(UiEvent),
    Engine(TabId, EngineEvent),
    InitNative,
    EnvironmentReady(Result<ICoreWebView2Environment, String>),
    /// The browser process ended after its last WebView was closed.
    EngineEnded,
    ViewCreated { tab: TabId, result: Result<ICoreWebView2Controller, String>, new_window: Option<NewWindowRequest> },
    /// The tab's new view runs our scripts from now on, so its page can load.
    ViewReady(TabId),
    ExtensionsListed(Result<Vec<ExtensionInfo>, String>),
    ExtensionInstalled { folder: String, result: Result<ExtensionInfo, String> },
    /// A store download finished; the payload is the unpacked folder name.
    ExtensionDownloaded(Result<String, String>),
    ExtensionChanged(Result<(), String>),
    /// The docked DevTools controller finished being created.
    DevtoolsViewCreated(Result<ICoreWebView2Controller, String>),
    /// The engine of an earlier run still holds the profile, so no page can be created yet.
    EngineBusy,
    /// Time to try again after `EngineBusy`.
    StartEngine,
    /// The same as `ViewReady`, for the docked DevTools.
    DevtoolsReady,
    /// The hidden WebView that gives the extensions page a profile finished being created.
    ExtensionHostCreated(Result<ICoreWebView2Controller, String>),
    /// Every WebView2 process, with the pages each renderer runs frames of.
    EngineProcesses(Vec<webview::EngineProcess>),
    /// A download started, finished, or moved between running and interrupted.
    Download { id: u64, state: DownloadState, path: String },
    /// Restart to finish an Opera import, once our own WebView2 profile exists to import into.
    RestartForImport,
    /// The imported cookies are in; how many WebView2 now holds.
    CookiesImported { stored: usize },
    /// What the page answered to a picture-in-picture request.
    Pip { tab: TabId, result: String },
    /// The permissions the site menu was waiting for, and where the menu goes, in logical pixels.
    SiteMenu { tab: TabId, x: f32, y: f32, permissions: Vec<webview::SitePermission> },
    /// The part of the page the user pointed at, as a CSS selector.
    ElementPicked { tab: TabId, host: String, selector: String },
    /// Windows Hello answered.
    Hello { what: hello::Guarded, answer: crate::hello::Answer },
    LeaksChecked { by_user: bool, result: Result<leaks::LeakReport, String> },
    /// The profile a page of Anime-Sama holds, as JSON.
    AnimeProfile(String),
    AnimesChecked(Result<crate::anime_sama::Listing, String>),
    Tray(crate::tray::TrayEvent),
    FiltersUpdated(Result<(), String>),
    PipViewCreated { result: Result<ICoreWebView2Controller, String>, request: NewWindowRequest },
    PipWindow(crate::pip_window::PipEvent),
    /// The background update check moved on.
    Update(UpdateStep),
    /// Windows asked to paint a part of the window that something had covered.
    RepaintAll,
    Tick,
}

pub enum UpdateStep {
    /// A newer release was found and is being downloaded: its version.
    Downloading(String),
    /// That release is staged for the next start.
    Ready(String),
    /// It cannot be installed without the user, and why.
    ByHand { version: String, reason: String },
    UpToDate,
    /// What went wrong, as the settings page shows it.
    Failed(String),
}

/// What the last Windows notification was about, so a click on it leads there.
enum Notified {
    Download(PathBuf),
    /// A version to install by hand.
    Release,
    /// New episodes on Anime-Sama.
    Animes,
}

#[derive(Debug)]
pub enum UiEvent {
    Command(Shortcut),
    SelectTab(usize),
    /// A tab was dragged from one slot to another.
    MoveTab(usize, usize),
    CloseTab(usize),
    Navigate(String),
    OpenUrl(String),
    OpenUrlNewTab(String),
    /// An open tab was picked from the address bar's suggestions.
    SwitchToTab(TabId),
    Back,
    Forward,
    Reload,
    Stop,
    AddressEdited(String),
    AddressFocus(bool),
    CloseSuggestions,
    ShowPage(Page),
    RemoveBookmark(usize),
    SaveBookmark { index: usize, title: String, url: String, folder: String },
    BookmarkMenu(usize),
    /// A bookmarks-bar folder: its path and the chip's bottom-left corner, logical pixels.
    BookmarkFolderMenu(String, f32, f32),
    /// The bookmarks bar's » button: the first chip that did not fit, and the button's
    /// bottom-right corner, logical pixels.
    BookmarkOverflowMenu(usize, f32, f32),
    /// Right-click on a bookmarks-bar folder: its path.
    BookmarkFolderContextMenu(String),
    /// A bookmarks-bar chip was dragged from its place to a gap between chips (0 = first).
    MoveBarItem(usize, usize),
    /// The bookmark editor window's buttons (its fields are read from the window).
    BookmarkEditor(EditorAction),
    HistorySearch(String),
    RemoveHistory(String),
    ClearHistory,
    InstallExtension(String),
    ToggleExtension(String, bool),
    RemoveExtension(String),
    OpenExtensionsFolder,
    ReloadExtensions,
    OpenDataFolder,
    OpenLogFile,
    EditBlocklist,
    MakeDefaultBrowser,
    /// The notice's or the settings page's 立即重新啟動 after an update was downloaded.
    RestartToUpdate,
    /// The settings page's 檢查更新.
    CheckUpdate,
    /// See the page of a version that has to be installed by hand.
    OpenRelease,
    SaveSettings(SettingsData),
    SetSwitch(String, bool),
    DismissNotice,
    OpenAnimeNews,
    GeometryChanged,
    TabContextMenu(usize),
    /// The tab's speaker icon was clicked.
    ToggleMute(usize),
    /// The ⋮ button was clicked; its bottom-right corner in logical window coordinates.
    MainMenu(f32, f32),
    AddressMenu,
    /// The icon left of the address was clicked; where its menu goes, in logical window coordinates.
    SiteMenu(f32, f32),
    /// The buttons of the page that warns about a site without https.
    OpenOverHttp,
    LeaveHttpWarning,
    ToggleDevtools,
    /// A dock button on the DevTools strip.
    DockDevtools(DockSide),
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseWindow,
    RefreshImport,
    ImportRun { bookmarks: bool, history: bool },
    ImportPasswordsCsv,
    ImportOpera(OperaImport),
    PasswordSearch(String),
    /// A row's eye button on the passwords page, by index into the saved logins.
    TogglePassword(usize),
    CopyPassword(usize),
    CheckLeaks,
    /// A second launch asked this instance to open a URL.
    OpenUrlFromOtherInstance(String),
}

#[derive(Clone, Copy, Debug)]
pub enum EditorAction {
    Save,
    Cancel,
    Remove,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static QUEUE: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    static SCHEDULED: Cell<bool> = const { Cell::new(false) };
}

pub fn post(event: Event) {
    QUEUE.with(|q| q.borrow_mut().push_back(event));
    schedule(Duration::ZERO);
}

fn schedule(delay: Duration) {
    if !SCHEDULED.with(|s| s.replace(true)) {
        slint::Timer::single_shot(delay, process_queue);
    }
}

fn process_queue() {
    SCHEDULED.with(|s| s.set(false));
    while let Some(event) = QUEUE.with(|q| q.borrow_mut().pop_front()) {
        let leftover = APP.with(move |cell| match cell.try_borrow_mut() {
            Ok(mut app) => {
                if let Some(app) = app.as_mut() {
                    app.handle(event);
                }
                None
            }
            Err(_) => Some(event),
        });
        if let Some(event) = leftover {
            QUEUE.with(|q| q.borrow_mut().push_front(event));
            schedule(Duration::from_millis(1));
            return;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Entry point

pub fn run() {
    let paths = Paths::detect();
    logging::init(&paths.log());
    log!("bBrowser {} starting; data dir {}", env!("CARGO_PKG_VERSION"), paths.root.display());
    log!(
        "pid {}, exe {}, {}",
        std::process::id(),
        std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
        platform::os_version()
    );

    // A URL passed on the command line (e.g. from "open with" or a second launch's forwarding).
    let launch_url = std::env::args().skip(1).find(|a| !a.starts_with('-'));

    // Single instance: a second launch forwards its URL to the first and exits.
    let instance = match platform::acquire_single_instance(launch_url.as_deref()) {
        Ok(guard) => Some(guard),
        Err(()) => {
            log!("another instance is running; forwarded URL and exiting");
            return;
        }
    };

    for error in i18n::load(&paths.root.join("lang")) {
        log!("cannot read a language file: {error}");
    }
    let language = Config::load(&paths.config()).unwrap_or_default().language;
    i18n::select(&language, &platform::ui_language());

    // Install a build downloaded last time, before any window or WebView2 exists.
    let mut update_blocked = None;
    if let Ok(exe) = std::env::current_exe() {
        match update::apply_staged(&paths.root, &exe) {
            update::Applied::Replaced => {
                log!("installed a staged update; relaunching");
                // Let go of the single-instance mutex first: if the new build got there while we
                // still held it, it would take itself for a second launch and exit.
                drop(instance);
                // The address this start was asked to open goes along.
                let _ = std::process::Command::new(&exe).args(std::env::args_os().skip(1)).spawn();
                return;
            }
            update::Applied::Failed(e) => {
                log!("update not installed: {e}");
                update_blocked = Some(e);
            }
            update::Applied::Nothing => {}
        }
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    // Apply queued imports before WebView2 locks its own databases.
    apply_pending_password_imports(&paths);
    let (cookies_from, import_report) = apply_pending_opera_import(&paths);

    platform::create_singleton_window(|url| post(Event::Ui(UiEvent::OpenUrlFromOtherInstance(url))));

    if let Err(e) = win::select_backend() {
        log!("cannot start the UI backend: {e}");
        return;
    }
    let ui = match AppWindow::new() {
        Ok(ui) => ui,
        Err(e) => {
            log!("cannot create window: {e}");
            return;
        }
    };
    wire_callbacks(&ui);
    // Alt+F4, or "close window" from the taskbar or Task Manager. Our own ways out (the close
    // button, 結束, the last tab) log themselves in `App::quit`.
    ui.window().on_close_requested(|| {
        log!("quitting: the window was closed by the system (Alt+F4, taskbar or Task Manager)");
        slint::CloseRequestResponse::HideWindow
    });

    let mut app = App::new(ui.clone_strong(), paths, launch_url);
    app.cookies_from = cookies_from;
    app.update_blocked = update_blocked;
    app.set_import_report(import_report);
    APP.with(|cell| *cell.borrow_mut() = Some(app));

    start_mcp_server();

    let tick = slint::Timer::default();
    tick.start(slint::TimerMode::Repeated, Duration::from_secs(2), || post(Event::Tick));
    slint::Timer::single_shot(Duration::from_millis(20), || post(Event::InitNative));

    if let Err(e) = ui.run() {
        log!("event loop error: {e}");
    }

    tick.stop();
    let mut restart = false;
    let mut engine = None;
    if let Some(mut app) = APP.with(|cell| cell.borrow_mut().take()) {
        engine = app.closing_engine();
        app.shutdown();
        restart = app.restart;
    }
    platform::destroy_singleton_window();
    log!("bBrowser exited");
    // From here on, bBrowser can be opened again: the next one must find the mutex free, as above.
    drop(instance);
    if restart {
        // The new process installs the staged update.
        if let Err(e) = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).spawn()) {
            log!("cannot restart: {e}");
        }
    }
    if let Some(engine) = engine {
        engine.see_out(win::handle_waiting_messages);
    }
}

// ---------------------------------------------------------------------------------------------
// MCP bridge
//
// The MCP server runs on its own thread, but WebView2 may only be touched on the UI thread, so
// every call hops across with `invoke_from_event_loop` and waits for the answer on a channel.

// ---------------------------------------------------------------------------------------------
// App state

struct Tab {
    id: TabId,
    url: String,
    title: String,
    pinned: bool,
    last_active_ms: u64,
    loading: bool,
    can_back: bool,
    can_forward: bool,
    view: Option<WebView>,
    /// A controller is being created for this tab.
    creating: bool,
    /// Frozen with TrySuspend (or asked to be).
    suspended: bool,
    /// The tab whose page opened this one (window.open / target=_blank).
    opener: Option<TabId>,
    /// Last URL written to history, so a reload or repeated event is not counted twice.
    recorded_url: String,
    /// The site icon, if known (empty image otherwise).
    favicon: Image,
    /// A private tab: in-memory profile, and nothing is written to history or the session.
    private: bool,
    /// Memory of the renderers running this tab, from the last measurement; 0 when unknown.
    bytes: u64,
    /// The page last reported, when it went to the background, that it holds text the user
    /// has not sent.
    unsaved: bool,
    /// The page plays sound (even while muted).
    audible: bool,
    /// Its video was put in picture-in-picture.
    pip: bool,
    /// The user muted the tab; outlives its WebView, like its URL.
    muted: bool,
    /// The user wants it running at all times: never frozen nor unloaded.
    kept: bool,
    /// When it was last loaded for that reason alone.
    kept_loaded_ms: Option<u64>,
    /// Its page was http and is being asked for over https.
    https_try: Option<https_first::HttpsTry>,
    /// Its page has no https, and the user has not said yet whether to open it.
    http_warning: Option<https_first::HttpWarning>,
    /// The engine was told to darken its page.
    darkened: bool,
}

impl Tab {
    fn new(id: TabId, url: String, title: String) -> Self {
        Self {
            id,
            url,
            title,
            pinned: false,
            last_active_ms: 0,
            loading: false,
            can_back: false,
            can_forward: false,
            view: None,
            creating: false,
            suspended: false,
            opener: None,
            recorded_url: String::new(),
            favicon: Image::default(),
            private: false,
            bytes: 0,
            unsaved: false,
            audible: false,
            pip: false,
            muted: false,
            kept: false,
            kept_loaded_ms: None,
            https_try: None,
            http_warning: None,
            darkened: false,
        }
    }

    /// Lets go of the WebView and of everything that only lived in its page.
    fn drop_view(&mut self) {
        self.view = None;
        self.suspended = false;
        self.loading = false;
        self.bytes = 0;
        self.unsaved = false;
        self.audible = false;
        self.pip = false;
        self.https_try = None;
        self.http_warning = None;
        self.darkened = false;
    }

    /// Which site the tab shows, for the log: the host only, and nothing of a private tab's.
    fn site(&self) -> String {
        if self.private {
            "private".into()
        } else if self.url.is_empty() {
            "new tab".into()
        } else if page_of(&self.url) != Page::Web {
            self.url.clone()
        } else {
            url_input::host_of(&self.url).unwrap_or_else(|| self.url.split(':').next().unwrap_or("").to_string())
        }
    }

    fn residency(&self) -> Residency {
        if self.view.is_none() && !self.creating {
            Residency::Discarded
        } else if self.suspended {
            Residency::Suspended
        } else {
            Residency::Live
        }
    }
}

struct Models {
    tabs: Rc<VecModel<TabData>>,
    suggestions: Rc<VecModel<SuggestionData>>,
    bookmarks: Rc<VecModel<LinkData>>,
    bar: Rc<VecModel<BarItemData>>,
    history: Rc<VecModel<LinkData>>,
    top_sites: Rc<VecModel<LinkData>>,
    extensions: Rc<VecModel<ExtensionData>>,
    import_profiles: Rc<VecModel<ImportProfileData>>,
    passwords: Rc<VecModel<PasswordData>>,
}

struct App {
    ui: AppWindow,
    paths: Paths,
    cfg: Config,
    models: Models,
    hwnd: Option<HWND>,
    init_attempts: u32,
    env: Option<ICoreWebView2Environment>,
    blocklist: Rc<Blocklist>,
    filters: Rc<crate::filters::Filters>,
    /// What pages are held to before they load.
    guard: Rc<crate::guard::Guard>,
    /// What the user chose for single sites.
    sites: Rc<crate::site_rules::SiteRules>,
    split: Option<split_view::Split>,
    /// When the age of the filter lists was last looked at.
    filters_checked_ms: Option<u64>,
    /// The tab whose page was just told to open the full picture-in-picture window.
    pip_asked: Option<TabId>,
    pip_window: Option<pip::FullPip>,
    tabs: Vec<Tab>,
    active: usize,
    next_id: TabId,
    closed: Vec<SessionTab>,
    bookmarks: Bookmarks,
    history: History,
    zoom: ZoomLevels,
    suggestions_open: bool,
    address_focused: bool,
    /// The user typed into the address bar since it last showed the tab's URL.
    address_edited: bool,
    history_query: String,
    usage: memory::Usage,
    started: Instant,
    last_save_ms: u64,
    last_history_save_ms: u64,
    session_dirty: bool,
    minimized: bool,
    /// The window is closed; only the icon near the clock is left.
    in_tray: bool,
    notified: Option<Notified>,
    /// The active page asked for full screen (a video player).
    page_fullscreen: bool,
    /// The user pressed F11.
    user_fullscreen: bool,
    /// Set when the browser is quitting because its last tab was closed: the next start is blank.
    forget_session: bool,
    /// Extension folder name → installed extension id.
    installed_extensions: BTreeMap<String, String>,
    extensions_synced: bool,
    /// A store download is in flight; the install button stays disabled until it lands.
    extension_installing: bool,
    status_message: String,
    status_message_ms: u64,
    window_state: Option<WindowState>,
    favicons: FaviconCache,
    system_memory_free: u64,
    /// Detected browser profiles for the import page, in UI order.
    import_profiles: Vec<Profile>,
    /// The Opera GX (or Opera) profile the import page offers to move over.
    opera_profile: Option<Profile>,
    /// Opera profile whose cookies are still to be handed to WebView2.
    cookies_from: Option<PathBuf>,
    /// What the import did so far, one line per kind of data.
    import_report: Vec<String>,
    /// How often [`App::restart_for_import`] has looked for our WebView2 profile.
    import_restart_tries: u32,
    /// How often in a row the engine was found busy.
    engine_busy_tries: u32,
    /// The passwords page's logins and the key to decrypt them, held only while the page shows.
    saved_logins: Vec<import::login_db::SavedLogin>,
    password_key: Option<import::crypto::Key>,
    password_query: String,
    /// Until then, passwords are shown without asking Windows Hello again.
    hello_until_ms: u64,
    animes: anime_sama::AnimeWatch,
    leaks_checking: bool,
    leaks_due_ms: u64,
    /// How often each login's password was found in leaks, as of the last check.
    leaked_logins: HashMap<leaks::Login, u64>,
    /// The docked DevTools WebView, once attached.
    devtools_view: Option<WebView>,
    devtools_creating: bool,
    pending_devtools_url: Option<String>,
    /// The tab the docked DevTools inspect.
    devtools_tab: TabId,
    /// Tabs whose DevTools the user left open. Like Chrome they come back with the tab, but only
    /// the tab in front has a DevTools WebView: one per tab would cost a renderer each.
    devtools_tabs: HashSet<TabId>,
    /// The bookmark editor window, made on first use and kept, hidden, for the next one.
    bookmark_editor: Option<BookmarkEditor>,
    /// The bookmark the editor shows: its index and URL as it opened, in case the list changed.
    editing_bookmark: Option<(usize, String)>,
    /// A hidden WebView for the extensions page while no tab has one: extensions live in the
    /// WebView2 profile, and only a WebView leads to it.
    extension_host: Option<WebView>,
    extension_host_creating: bool,
    ending_engine: Option<video_decoding::EndingEngine>,
    launch_url: Option<String>,
    /// The MCP endpoint URL, when the server is running.
    mcp_url: String,
    last_tick_ms: u64,
    /// The main window's state as last logged; a new line goes out only when it changes.
    logged_window_state: String,
    /// Start again once the event loop ends, so a downloaded update gets installed.
    restart: bool,
    /// An update check (and download) is running in the background.
    update_checking: bool,
    /// When to look for a new version next.
    update_due_ms: u64,
    /// Why the version downloaded last time could not be installed as bBrowser started.
    update_blocked: Option<String>,
    /// The version the user was told to install by hand.
    update_told: String,
    /// Page downloads still running, by id.
    downloads_running: HashSet<u64>,
    /// Where the last finished download was saved.
    last_download: Option<PathBuf>,
}
