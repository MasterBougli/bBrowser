//! The WebViews behind the tabs: creating them, placing them in the window, zoom.

use super::*;

/// Where a page waits in the picture-in-picture window: far beyond its right edge, with a usual size,
/// as the main window has none to give while it is minimized.
const PAGE_BESIDE_PIP: RECT = RECT { left: 16_000, top: 0, right: 17_280, bottom: 720 };

impl App {
    /// Creates the WebView for a tab that shows a web page but has none yet.
    pub(super) fn ensure_view(&mut self, idx: usize) {
        let Some(tab) = self.tabs.get(idx) else { return };
        if tab.view.is_some() || tab.creating || page_of(&tab.url) != Page::Web {
            return;
        }
        let id = tab.id;
        self.start_create_view(id, None);
    }

    pub(super) fn start_create_view(&mut self, id: TabId, new_window: Option<NewWindowRequest>) {
        let (Some(env), Some(hwnd), Some(idx)) = (self.env.clone(), self.hwnd, self.index_of(id)) else {
            if let Some(req) = new_window {
                req.complete_handled();
            }
            return;
        };
        self.tabs[idx].creating = true;
        self.tabs[idx].loading = true;
        let pending = Rc::new(RefCell::new(new_window));
        let pending_cb = pending.clone();
        let private = self.tabs[idx].private;
        let started = webview::create_controller(&env, hwnd, private, move |result| {
            let new_window = pending_cb.borrow_mut().take();
            post(Event::ViewCreated { tab: id, result, new_window });
        });
        if let Err(e) = started {
            log!("CreateCoreWebView2Controller failed: {e}");
            self.tabs[idx].creating = false;
            self.tabs[idx].loading = false;
            if let Some(req) = pending.borrow_mut().take() {
                req.complete_handled();
            }
            self.set_status(&tr!("cannot_create_page", e = e));
        }
    }

    pub(super) fn on_view_created(
        &mut self,
        id: TabId,
        result: Result<ICoreWebView2Controller, String>,
        new_window: Option<NewWindowRequest>,
    ) {
        let Some(idx) = self.index_of(id).filter(|&i| page_of(&self.tabs[i].url) == Page::Web) else {
            // Tab closed, or turned into an internal page, while its WebView was being created.
            if let Ok(controller) = result {
                unsafe {
                    let _ = controller.Close();
                }
            }
            if let Some(req) = new_window {
                req.complete_handled();
            }
            return;
        };
        self.tabs[idx].creating = false;
        let env = self.env.clone();
        let attached = match (result, env) {
            (Ok(controller), Some(env)) => {
                let blocker = self.cfg.adblock.then(|| webview::Blocker {
                    domains: self.blocklist.clone(),
                    filters: self.filters.clone(),
                    sites: self.sites.clone(),
                });
                WebView::attach(controller, &env, id, self.guard.clone(), blocker).map_err(|e| e.message().to_string())
            }
            (Err(e), _) => Err(e),
            (Ok(_), None) => Err(tr!("webview2_environment_closed").into()),
        };
        match attached {
            Ok(view) => {
                log!("tab {id}: page view created ({})", self.tabs[idx].site());
                self.engine_busy_tries = 0;
                if !self.tabs[idx].private {
                    view.watch_page_errors(id);
                    if logging::enabled(Level::Debug) {
                        view.set_page_log(true);
                    }
                }
                if self.tabs[idx].muted {
                    view.set_muted(true);
                }
                view.set_dark(self.cfg.dark_mode);
                let core = view.core.clone();
                view.add_startup_script(&self.cfg.youtube.startup_script(self.cfg.adblock, self.cfg.save_memory), move || match new_window {
                    // The page's window.open() gets this WebView, so window.opener keeps working.
                    Some(req) => unsafe {
                        let _ = req.args.SetNewWindow(&core);
                        let _ = req.deferral.Complete();
                    },
                    None => post(Event::ViewReady(id)),
                });
                let tab = &mut self.tabs[idx];
                tab.view = Some(view);
                tab.suspended = false;
                self.darken(idx);
                self.apply_zoom(idx);
                self.layout_views();
                // Focus the page unless the user has started typing a new address meanwhile.
                if idx == self.active && !self.address_edited {
                    self.with_active_view(WebView::focus);
                }
                if !self.extensions_synced {
                    self.sync_extensions(false);
                }
            }
            Err(e) => {
                log!("tab {id}: cannot create WebView: {e}");
                self.tabs[idx].loading = false;
                if let Some(req) = new_window {
                    req.complete_handled();
                }
                self.set_status(&tr!("cannot_create_page", e = e));
            }
        }
        self.refresh_all();
        self.apply_policy(None);
    }

    /// The scripts of a new view are in place: its page can load.
    pub(super) fn on_view_ready(&self, id: TabId) {
        let Some(tab) = self.index_of(id).map(|i| &self.tabs[i]).filter(|t| page_of(&t.url) == Page::Web) else { return };
        if let Some(view) = &tab.view {
            view.navigate(&tab.url);
        }
    }

    pub(super) fn web_shown(&self) -> bool {
        let warns = self.tabs.get(self.active).is_some_and(|t| t.http_warning.is_some());
        let lent = self.tabs.get(self.active).is_some_and(|t| self.lent_to(t.id).is_some());
        self.page() == Page::Web && !warns && !lent && !self.suggestions_open && !self.minimized && !self.in_tray
    }

    /// Shows the active tab's WebView over the page area (or hides it when a Slint page or the
    /// suggestion list needs that space), hides the others, and positions the DevTools view.
    pub(super) fn layout_views(&mut self) {
        let show = self.web_shown();
        self.sync_http_warning();
        self.ui.set_pip_elsewhere(self.tabs.get(self.active).is_some_and(|t| self.lent_to(t.id).is_some()));
        let (bounds, beside) = self.split_bounds();
        let mut active_controller = None;
        let window_gone = self.minimized || self.in_tray;
        for (i, tab) in self.tabs.iter().enumerate() {
            let Some(view) = &tab.view else { continue };
            if let Some(pip) = self.lent_to(tab.id) {
                view.set_parent(pip.hwnd);
                pip.lay_out();
                view.set_visible(true);
                continue;
            }
            // The engine takes a page for hidden when its window is minimized, and stops drawing the
            // video. The page whose player is in the small window waits there instead, out of sight.
            if let Some(pip) = self.pip_window_of(tab.id).filter(|_| window_gone) {
                view.set_parent(pip);
                view.set_bounds(PAGE_BESIDE_PIP);
                view.set_visible(true);
                continue;
            }
            if let Some(main) = self.hwnd {
                view.set_parent(main);
            }
            if i == self.active {
                trace!("layout: tab {} at {:?}, shown={show}", tab.id, (bounds.left, bounds.top, bounds.right, bounds.bottom));
                view.set_bounds(bounds);
                view.set_visible(show || self.shows_in_pip_window(tab.id));
                active_controller = Some(view.controller.clone());
            } else if let Some((_, bounds)) = beside.filter(|(idx, _)| *idx == i) {
                view.set_bounds(bounds);
                view.set_visible(show || self.shows_in_pip_window(tab.id));
            } else if self.shows_in_pip_window(tab.id) {
                // The player is in the small window but still run by this page, which a hidden page
                // would slow down. It goes on out of sight instead, beside the window.
                let width = bounds.right - bounds.left;
                view.set_bounds(RECT { left: bounds.right + width, right: bounds.right + 2 * width, ..bounds });
                view.set_visible(true);
            } else {
                view.set_visible(false);
            }
        }
        win::set_active_controller(active_controller);

        if let Some(view) = &self.devtools_view {
            view.set_bounds(self.devtools_bounds());
            view.set_visible(show);
        }
    }

    /// Hides every piece of chrome and gives the page the whole window, or puts it all back.
    pub(super) fn apply_fullscreen(&mut self) {
        let on = self.page_fullscreen || self.user_fullscreen;
        if on == self.ui.get_fullscreen() {
            return;
        }
        self.ui.set_fullscreen(on);
        self.ui.window().set_fullscreen(on);
        // The omnibox is hidden now; if it had the focus, F11 would no longer reach us.
        if on {
            self.ui.invoke_focus_shortcuts();
        }
        // Esc is only taken from the page while *we* are the ones holding full screen; a page's
        // own full screen leaves on Esc by itself.
        webview::set_browser_fullscreen(self.user_fullscreen);
        // The chrome is gone, so `web-slot` has grown. Slint reports that through
        // `content-geometry-changed`, but move the native views now so there is no blank frame.
        self.layout_views();
        if let Some(hwnd) = self.hwnd {
            win::repaint_all(hwnd);
        }
    }

    pub(super) fn rect_from(&self, x: f32, y: f32, w: f32, h: f32) -> RECT {
        let scale = self.ui.window().scale_factor();
        let (x, y, w, h) = (x * scale, y * scale, w * scale, h * scale);
        RECT { left: x.round() as i32, top: y.round() as i32, right: (x + w).round() as i32, bottom: (y + h).round() as i32 }
    }

    pub(super) fn web_view_bounds(&self) -> RECT {
        self.rect_from(
            self.ui.get_web_view_x(),
            self.ui.get_web_view_y(),
            self.ui.get_web_view_width(),
            self.ui.get_web_view_height(),
        )
    }

    pub(super) fn devtools_bounds(&self) -> RECT {
        self.rect_from(
            self.ui.get_devtools_x(),
            self.ui.get_devtools_y(),
            self.ui.get_devtools_width(),
            self.ui.get_devtools_height(),
        )
    }

    /// Puts the tab's page at the zoom its site was last left at.
    pub(super) fn apply_zoom(&self, idx: usize) {
        let Some(view) = self.tabs.get(idx).and_then(|t| t.view.as_ref()) else { return };
        let target = url_input::host_of(&self.tabs[idx].url).map_or(1.0, |host| self.zoom.get(&host));
        if (view.zoom() - target).abs() > 0.001 {
            view.set_zoom(target);
        }
    }

    /// Makes `factor` the zoom of the tab's site: remembered, and the site's other tabs follow,
    /// like Chrome.
    pub(super) fn set_site_zoom(&mut self, idx: usize, factor: f64) {
        let tab = &self.tabs[idx];
        // WebView2 keeps a zoom we set across the tab's navigations, but drops one made with
        // Ctrl+± or the wheel on the next page and reports that drop as a change, which would
        // forget the site's zoom. Setting it ourselves makes it stick. Our own sets raise no
        // ZoomFactorChanged, so this does not come back here.
        if let Some(view) = &tab.view {
            view.set_zoom(factor);
        }
        // A private tab follows the sites' zoom but leaves no record of its visits.
        let Some(host) = url_input::host_of(&tab.url).filter(|_| !tab.private) else { return };
        self.zoom.set(&host, factor);
        for i in 0..self.tabs.len() {
            if i != idx && url_input::host_of(&self.tabs[i].url).as_deref() == Some(host.as_str()) {
                self.apply_zoom(i);
            }
        }
    }
}
