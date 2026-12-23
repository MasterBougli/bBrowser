//! DevTools: their window, or the pane docked in ours.

use super::*;

impl App {
    pub(super) fn toggle_devtools(&mut self) {
        let Some(id) = self.tabs.get(self.active).map(|t| t.id) else { return };
        if self.devtools_view.is_some() || self.devtools_creating {
            self.devtools_tabs.remove(&id);
            self.close_devtools();
            return;
        }
        match self.page() {
            // The new-tab page is drawn by us, with nothing to inspect: give the tab a blank page
            // (as Chrome does for about:blank) and let it open once that page has loaded.
            Page::NewTab => {
                self.devtools_tabs.insert(id);
                self.navigate_active("about:blank".into());
            }
            Page::Web => {
                self.devtools_tabs.insert(id);
                // A page still being created opens it when it has loaded (reopen_devtools).
                if self.tabs[self.active].view.is_some() {
                    self.open_devtools();
                }
            }
            _ => self.set_status(tr!("open_web_page_before_using")),
        }
    }

    /// Brings back the DevTools the active tab had open, once its page is there to attach to (a
    /// released tab gets its page back only after it loads again).
    pub(super) fn reopen_devtools(&mut self) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let ready = tab.view.is_some() && !tab.loading && page_of(&tab.url) == Page::Web;
        if ready && self.devtools_tabs.contains(&tab.id) && self.devtools_view.is_none() && !self.devtools_creating {
            self.open_devtools();
        }
    }

    pub(super) fn open_devtools(&mut self) {
        let (Some(env), Some(hwnd)) = (self.env.clone(), self.hwnd) else { return };
        let id = self.tabs[self.active].id;
        if !self.cfg.docked_devtools {
            // A window of its own does not come and go with the tab.
            self.devtools_tabs.remove(&id);
            self.with_active_view(WebView::open_devtools_window);
            return;
        }
        let page_url = self.tabs[self.active].url.clone();
        let frontend = match self.devtools_frontend_url(&page_url) {
            Ok(url) => url,
            Err(e) => {
                log!("docked devtools unavailable ({e}); opening a window instead");
                // A window of its own does not come and go with the tab.
                self.devtools_tabs.remove(&id);
                self.with_active_view(WebView::open_devtools_window);
                return;
            }
        };
        let started =
            webview::create_controller(&env, hwnd, false, |result| post(Event::DevtoolsViewCreated(result)));
        if let Err(e) = started {
            log!("devtools controller failed: {e}");
            self.devtools_tabs.remove(&id);
            self.with_active_view(WebView::open_devtools_window);
            return;
        }
        self.devtools_creating = true;
        self.devtools_tab = id;
        self.pending_devtools_url = Some(frontend);
        self.ui.set_devtools_open(true);
    }

    pub(super) fn devtools_frontend_url(&self, page_url: &str) -> Result<String, String> {
        let port = devtools::read_active_port(&self.paths.webview_data().join("EBWebView"))
            .or_else(|| devtools::read_active_port(&self.paths.webview_data()))
            .ok_or(tr!("no_devtools_port_found"))?;
        let targets = devtools::fetch_targets(port)?;
        let target = devtools::pick_target(&targets, page_url).ok_or(tr!("no_page_inspect"))?;
        devtools::frontend_url(port, target).ok_or_else(|| tr!("cannot_build_devtools_address").to_string())
    }

    pub(super) fn on_devtools_view_created(&mut self, result: Result<ICoreWebView2Controller, String>) {
        self.devtools_creating = false;
        // The user may have toggled DevTools off while the controller was being created.
        if !self.ui.get_devtools_open() {
            if let Ok(controller) = result {
                unsafe {
                    let _ = controller.Close();
                }
            }
            return;
        }
        let Some(env) = self.env.clone() else { return };
        // DevTools gets a dummy tab id (0) — it never participates in the memory policy.
        match result.and_then(|c| WebView::attach(c, &env, 0, Rc::default(), None).map_err(|e| e.message().to_string())) {
            Ok(view) => {
                view.add_startup_script(devtools::FRONTEND_DEFAULTS_SCRIPT, || post(Event::DevtoolsReady));
                self.devtools_view = Some(view);
                self.layout_views();
            }
            Err(e) => {
                log!("devtools attach failed: {e}");
                self.devtools_tabs.remove(&self.devtools_tab);
                self.ui.set_devtools_open(false);
                self.with_active_view(WebView::open_devtools_window);
            }
        }
    }

    /// The script of the DevTools view is in place: its page can load.
    pub(super) fn on_devtools_ready(&mut self) {
        if let (Some(view), Some(url)) = (&self.devtools_view, self.pending_devtools_url.take()) {
            view.navigate(&url);
        }
    }

    pub(super) fn set_devtools_side(&mut self, dock: DevtoolsDock) {
        if self.cfg.devtools_dock == dock {
            return;
        }
        self.cfg.devtools_dock = dock;
        let _ = self.cfg.save(&self.paths.config());
        self.ui.set_settings(self.settings_data());
        self.layout_views();
    }

    pub(super) fn close_devtools(&mut self) {
        self.devtools_view = None; // dropping the WebView closes its controller
        self.devtools_creating = false;
        self.pending_devtools_url = None;
        self.ui.set_devtools_open(false);
        self.layout_views();
    }
}
