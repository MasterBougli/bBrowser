//! Starting and stopping: the native window, WebView2's environment, saving and the session.

use super::*;
use crate::engine_exit::ClosingEngine;

impl App {
    pub(super) fn new(ui: AppWindow, paths: Paths, launch_url: Option<String>) -> Self {
        let (cfg, cfg_error) = match Config::load(&paths.config()) {
            Ok(cfg) => (cfg, None),
            Err(e) => (Config::default(), Some(e)),
        };
        logging::set_level(Level::from_name(&cfg.log_level));
        let models = Models {
            tabs: Rc::new(VecModel::default()),
            suggestions: Rc::new(VecModel::default()),
            bookmarks: Rc::new(VecModel::default()),
            bar: Rc::new(VecModel::default()),
            history: Rc::new(VecModel::default()),
            top_sites: Rc::new(VecModel::default()),
            extensions: Rc::new(VecModel::default()),
            import_profiles: Rc::new(VecModel::default()),
            passwords: Rc::new(VecModel::default()),
        };
        ui.set_tabs(ModelRc::from(models.tabs.clone()));
        ui.set_suggestions(ModelRc::from(models.suggestions.clone()));
        ui.set_bookmark_items(ModelRc::from(models.bookmarks.clone()));
        ui.set_bar_items(ModelRc::from(models.bar.clone()));
        ui.set_history_items(ModelRc::from(models.history.clone()));
        ui.set_top_sites(ModelRc::from(models.top_sites.clone()));
        ui.set_extensions(ModelRc::from(models.extensions.clone()));
        ui.set_import_profiles(ModelRc::from(models.import_profiles.clone()));
        ui.set_password_items(ModelRc::from(models.passwords.clone()));
        ui.set_languages(ModelRc::new(VecModel::from_iter(
            i18n::available().into_iter().map(|(code, name)| LanguageData { code: code.into(), name: name.into() }),
        )));
        set_texts(&ui.global::<T>(), i18n::text);
        ui.set_data_dir(paths.root.display().to_string().into());
        ui.set_app_version(env!("CARGO_PKG_VERSION").into());
        ui.set_search_hint(url_input::search_hint(&cfg.search_url).into());

        let installed_extensions = std::fs::read(paths.root.join("extensions.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();

        let favicons = FaviconCache::new(paths.root.join("favicons"));
        let animes = anime_sama::AnimeWatch::load(&paths);
        let mut app = Self {
            blocklist: Rc::new(Blocklist::load(&paths.blocklist())),
            filters: Rc::new(crate::filters::Filters::load(&paths.filters())),
            filters_checked_ms: None,
            guard: Rc::default(),
            sites: Rc::new(crate::site_rules::SiteRules::load(&paths.sites())),
            split: None,
            pip_asked: None,
            pip_window: None,
            bookmarks: Bookmarks::load(&paths.bookmarks()),
            history: History::load(&paths.history()),
            zoom: ZoomLevels::load(&paths.zoom()),
            favicons,
            ui,
            paths,
            cfg,
            models,
            hwnd: None,
            init_attempts: 0,
            env: None,
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            closed: Vec::new(),
            suggestions_open: false,
            address_focused: false,
            address_edited: false,
            history_query: String::new(),
            usage: memory::Usage::default(),
            started: Instant::now(),
            last_save_ms: 0,
            last_history_save_ms: 0,
            session_dirty: false,
            minimized: false,
            in_tray: false,
            notified: None,
            page_fullscreen: false,
            user_fullscreen: false,
            forget_session: false,
            installed_extensions,
            extensions_synced: false,
            extension_installing: false,
            status_message: String::new(),
            status_message_ms: 0,
            window_state: None,
            system_memory_free: 0,
            import_profiles: Vec::new(),
            opera_profile: None,
            cookies_from: None,
            import_report: Vec::new(),
            import_restart_tries: 0,
            engine_busy_tries: 0,
            saved_logins: Vec::new(),
            password_key: None,
            password_query: String::new(),
            hello_until_ms: 0,
            animes,
            leaks_checking: false,
            leaks_due_ms: 0,
            leaked_logins: HashMap::new(),
            devtools_view: None,
            devtools_creating: false,
            pending_devtools_url: None,
            devtools_tab: 0,
            devtools_tabs: HashSet::new(),
            bookmark_editor: None,
            editing_bookmark: None,
            extension_host: None,
            extension_host_creating: false,
            ending_engine: None,
            launch_url,
            mcp_url: String::new(),
            last_tick_ms: 0,
            logged_window_state: String::new(),
            restart: false,
            update_checking: false,
            update_due_ms: 0,
            update_blocked: None,
            update_told: String::new(),
            downloads_running: HashSet::new(),
            last_download: None,
        };
        app.guard.follow(&app.cfg);
        if let Some(e) = cfg_error {
            log!("{e}");
            app.ui.set_notice(e.into());
        }
        log!("{:?}; default browser: {}", app.cfg, platform::is_default_browser());

        let mut session = Session::load(&app.paths.session());
        app.window_state = session.window.take();
        app.restore_window();
        if !app.cfg.restore_session {
            session.tabs.clear();
        }
        for t in &session.tabs {
            let idx = app.push_tab(t.url.clone(), t.title.clone());
            app.tabs[idx].pinned = t.pinned;
            app.tabs[idx].kept = t.kept;
        }
        // A URL from the command line opens in a fresh foreground tab.
        if let Some(url) = app.launch_url.take().and_then(|u| url_input::to_url(&u, &app.cfg.search_url)) {
            let at = app.tabs.len();
            app.insert_tab(at, url, String::new(), None);
            session.active = at;
        }
        if app.tabs.is_empty() {
            app.push_tab(String::new(), String::new());
        }
        app.reorder_pinned_first();
        let active = session.active.min(app.tabs.len() - 1);
        app.ui.set_settings(app.settings_data());
        app.refresh_switches();
        app.sync_tray();
        app.ui.set_window_maximized(app.ui.window().is_maximized());
        app.refresh_bookmarks();
        app.activate(active);
        app
    }

    pub(super) fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    pub(super) fn handle(&mut self, event: Event) {
        match event {
            Event::Ui(e) => self.handle_ui(e),
            Event::Engine(tab, e) => self.handle_engine(tab, e),
            Event::InitNative => self.init_native(),
            Event::EnvironmentReady(result) => self.on_environment(result),
            Event::ViewCreated { tab, result, new_window } => self.on_view_created(tab, result, new_window),
            Event::ViewReady(tab) => self.on_view_ready(tab),
            Event::EngineBusy => self.on_engine_busy(),
            Event::StartEngine if self.env.is_none() => self.create_environment(),
            Event::StartEngine => {}
            Event::DevtoolsReady => self.on_devtools_ready(),
            Event::ExtensionsListed(result) => self.on_extensions_listed(result),
            Event::ExtensionInstalled { folder, result } => self.on_extension_installed(folder, result),
            Event::ExtensionDownloaded(result) => self.on_extension_downloaded(result),
            Event::ExtensionChanged(result) => {
                if let Err(e) = result {
                    self.ui.set_extensions_message(tr!("operation_failed", e = e).into());
                }
                self.request_extension_list();
            }
            Event::DevtoolsViewCreated(result) => self.on_devtools_view_created(result),
            Event::ExtensionHostCreated(result) => self.on_extension_host_created(result),
            Event::EngineProcesses(processes) => self.on_engine_processes(processes),
            Event::Download { id, state, path } => self.on_download(id, state, path),
            Event::Update(step) => self.on_update(step),
            Event::Pip { tab, result } => self.on_pip(tab, result),
            Event::PipViewCreated { result, request } => self.on_pip_view_created(result, request),
            Event::PipWindow(event) => self.on_pip_window(event),
            Event::SiteMenu { tab, x, y, permissions } => self.site_menu(tab, x, y, &permissions),
            Event::ElementPicked { tab, host, selector } => self.on_element_picked(tab, &host, selector),
            Event::Hello { what, answer } => self.on_hello(what, answer),
            Event::AnimeProfile(json) => self.on_anime_profile(&json),
            Event::AnimesChecked(result) => self.on_animes_checked(result),
            Event::LeaksChecked { by_user, result } => self.on_leaks_checked(by_user, result),
            Event::Tray(event) => self.on_tray(event),
            Event::FiltersUpdated(result) => self.on_filters_updated(result),
            Event::EngineEnded => self.on_engine_ended(),
            Event::RestartForImport => self.restart_for_import(),
            Event::CookiesImported { stored } => self.on_cookies_imported(stored),
            Event::RepaintAll => self.ui.set_repaint(!self.ui.get_repaint()),
            Event::Tick => self.tick(),
        }
    }

    pub(super) fn init_native(&mut self) {
        let Some(hwnd) = win::hwnd_of(self.ui.window()) else {
            // The native window appears after the first event loop iterations.
            self.init_attempts += 1;
            if self.init_attempts < 200 {
                slint::Timer::single_shot(Duration::from_millis(50), || post(Event::InitNative));
            } else {
                log!("no native window handle");
            }
            return;
        };
        self.hwnd = Some(hwnd);
        win::prepare_main_window(hwnd);
        win::own_later_windows(hwnd);
        platform::set_menu_owner(hwnd);
        self.create_environment();
    }

    pub(super) fn create_environment(&mut self) {
        let mut args = self.cfg.browser_args();
        if self.cfg.docked_devtools {
            args = format!("{args} {}", devtools::browser_switches());
        }
        self.write_strict_sites();
        log!("creating WebView2 environment with args: {args}");
        let result = webview::create_environment(&self.paths.webview_data(), args, |result| {
            post(Event::EnvironmentReady(result));
        });
        if let Err(e) = result {
            self.on_environment(Err(e));
        }
    }

    pub(super) fn on_environment(&mut self, result: Result<ICoreWebView2Environment, String>) {
        match result {
            Ok(env) => {
                log!("WebView2 environment ready, runtime {}", webview::browser_version(&env));
                self.env = Some(env);
                let active = self.active;
                self.activate(active);
                if self.cookies_from.is_some() {
                    // The cookies go in through a WebView, and there may be no page open yet.
                    self.ensure_extension_host();
                    self.import_cookies();
                }
            }
            Err(e) => {
                log!("WebView2 environment failed: {e}");
                self.ui.set_notice(
                    tr!("cannot_start_microsoft_edge_webview2", e = e, WEBVIEW2_DOWNLOAD = WEBVIEW2_DOWNLOAD)
                    .into(),
                );
            }
        }
    }

    pub(super) fn on_browser_gone(&mut self) {
        if self.env.is_none() {
            return; // already restarting
        }
        log!("WebView2 browser process exited; restarting");
        self.forget_engine();
        self.set_status(tr!("webview2_was_restarted"));
        self.create_environment();
    }

    /// Right after a crash, the engine of the earlier run can take a while to let go of the profile.
    /// Tries with a new environment until it has, for about half a minute.
    pub(super) fn on_engine_busy(&mut self) {
        if self.env.is_none() || self.tabs.iter().any(|t| t.view.is_some()) || self.engine_busy_tries >= 60 {
            return;
        }
        self.engine_busy_tries += 1;
        log!("the engine of an earlier run still holds the profile; try {}", self.engine_busy_tries);
        self.forget_engine();
        slint::Timer::single_shot(Duration::from_millis(500), || post(Event::StartEngine));
    }

    /// Lets go of every page and of all that lived in the browser process.
    pub(super) fn forget_engine(&mut self) {
        for tab in &mut self.tabs {
            tab.drop_view();
            tab.creating = false;
        }
        win::set_active_controller(None);
        self.env = None;
        // The browser process took its downloads with it.
        self.downloads_running.clear();
        self.ui.set_downloading(false);
        self.extensions_synced = false;
        self.extension_host = None;
        self.extension_host_creating = false;
    }

    /// The engine as long as it runs, to see it out once the pages are closed.
    pub(super) fn closing_engine(&self) -> Option<ClosingEngine> {
        ClosingEngine::open(&webview::process_ids(self.env.as_ref()?))
    }

    pub(super) fn shutdown(&mut self) {
        crate::tray::hide();
        // The process stays a moment longer than the window.
        if let Some(hwnd) = self.hwnd {
            win::hide(hwnd);
        }
        self.save_all();
        // Dropping the WebViews closes their controllers.
        self.devtools_view = None;
        self.tabs.clear();
        win::set_active_controller(None);
    }

    pub(super) fn save_all(&mut self) {
        self.bookmarks.save_if_dirty();
        self.history.save_if_dirty();
        self.zoom.save_if_dirty();
        self.save_session();
        self.last_save_ms = self.now_ms();
    }

    /// First start: maximized (VDI screens are small). Later: as the user left it.
    pub(super) fn restore_window(&self) {
        let window = self.ui.window();
        let (size, maximized) = match &self.window_state {
            Some(s) if s.width >= 400.0 && s.height >= 300.0 => ((s.width, s.height), s.maximized),
            Some(s) => ((1280.0, 820.0), s.maximized),
            None => ((1280.0, 820.0), true),
        };
        // Always give an explicit size: without one Slint resizes the window to its preferred
        // size when it is first shown, and that resize takes it out of the maximized state.
        window.set_size(slint::LogicalSize::new(size.0, size.1));
        window.set_maximized(maximized);
    }

    pub(super) fn capture_window_state(&mut self) {
        let window = self.ui.window();
        if window.is_minimized() {
            return;
        }
        let maximized = window.is_maximized();
        let (width, height) = match (&self.window_state, maximized) {
            (Some(old), true) => (old.width, old.height),
            (None, true) => (1280.0, 820.0),
            (_, false) => {
                let size = window.size().to_logical(window.scale_factor());
                (size.width, size.height)
            }
        };
        self.window_state = Some(WindowState { width, height, maximized });
    }

    pub(super) fn save_session(&mut self) {
        self.capture_window_state();
        // New tab pages come back too, like Chrome's; private tabs never do.
        let tabs: Vec<SessionTab> = self
            .tabs
            .iter()
            .filter(|t| !t.private)
            .map(|t| SessionTab { url: t.url.clone(), title: t.title.clone(), pinned: t.pinned, kept: t.kept })
            .collect();
        let active = self.tabs.iter().take(self.active).filter(|t| !t.private).count();
        let (tabs, active) = if self.forget_session { (Vec::new(), 0) } else { (tabs, active) };
        Session { tabs, active, window: self.window_state.clone() }.save(&self.paths.session());
        self.session_dirty = false;
    }

    /// Ends the event loop. The session is kept for next time unless `forget_session` is set.
    /// The reason goes to the log, so a browser that seems to have vanished can be explained.
    pub(super) fn quit(&mut self, reason: &str) {
        log!("quitting: {reason}");
        self.save_all();
        slint::quit_event_loop().ok();
    }
}
