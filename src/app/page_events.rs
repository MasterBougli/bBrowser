//! What WebView2 reports about a page: titles, navigation, new windows.

use super::*;

impl App {
    pub(super) fn handle_engine(&mut self, id: TabId, event: EngineEvent) {
        let Some(idx) = self.index_of(id) else {
            match event {
                EngineEvent::NewWindow(req) => req.complete_handled(),
                // The docked DevTools view is not a tab (id 0), but its keys still drive the
                // browser — F12 there must close it.
                EngineEvent::Shortcut(s) => self.run_shortcut(s),
                EngineEvent::ProcessFailed { detail, .. } => log!("view {id} (not a tab): WebView2 {detail}"),
                _ => {}
            }
            return;
        };
        let is_active = idx == self.active;
        match event {
            EngineEvent::TitleChanged(title) => {
                trace!("tab {id}: title changed");
                let tab = &mut self.tabs[idx];
                tab.title = title;
                if !tab.private {
                    self.history.update_title(&tab.url, &tab.title);
                }
                self.session_dirty = true;
                self.refresh_tabs();
                if is_active {
                    self.refresh_title();
                }
            }
            EngineEvent::SourceChanged(url) => {
                let tab = &mut self.tabs[idx];
                if tab.url != url {
                    tab.url = url;
                    debug!("tab {id}: now on {}", tab.site());
                    tab.favicon = Image::default();
                    self.session_dirty = true;
                    // Show a cached icon immediately; a fresh one may arrive via FaviconChanged.
                    self.set_tab_favicon_from_cache(idx);
                }
                // The page's zoom carries across navigations, so each site gets its own here. On
                // every change, not only when the URL differs: the omnibox and MCP set the tab's
                // URL before the page loads.
                self.apply_zoom(idx);
                self.darken(idx);
                let tab = &mut self.tabs[idx];
                if tab.recorded_url != tab.url && !tab.private {
                    tab.recorded_url = tab.url.clone();
                    self.history.record(&tab.url, &tab.title, storage::now_secs());
                }
                self.refresh_tabs();
                if is_active {
                    self.sync_address();
                    self.refresh_toolbar();
                }
            }
            EngineEvent::Reroute(to) => self.on_reroute(idx, to),
            EngineEvent::ContentLoading { error } => {
                if !error {
                    self.tabs[idx].https_try = None;
                }
            }
            EngineEvent::Focused => self.on_page_focused(idx),
            EngineEvent::NavigationStarting { redirected } => {
                debug!("tab {id}: navigation starting");
                self.on_page_starting(idx, redirected);
                self.close_pip_window(id);
                self.tabs[idx].loading = true;
                // The new document starts without the old one's typing.
                self.tabs[idx].unsaved = false;
                self.refresh_tabs();
                if is_active {
                    self.refresh_toolbar();
                }
            }
            EngineEvent::NavigationCompleted(error) => {
                self.drop_orphan_pip_window(Some(id));
                if let Some(error) = &error {
                    if self.follow_anime_site(idx, error) {
                        return;
                    }
                    self.on_page_failed(idx, error);
                }
                match error {
                    Some(error) => log!("tab {id}: page failed to load ({}): {error}", self.tabs[idx].site()),
                    None => {
                        debug!("tab {id}: page loaded ({})", self.tabs[idx].site());
                        self.on_anime_page(idx);
                    }
                }
                self.tabs[idx].loading = false;
                self.refresh_tabs();
                if is_active {
                    self.refresh_toolbar();
                    self.reopen_devtools();
                }
            }
            EngineEvent::HistoryChanged { can_back, can_forward } => {
                trace!("tab {id}: history back={can_back} forward={can_forward}");
                self.tabs[idx].can_back = can_back;
                self.tabs[idx].can_forward = can_forward;
                if is_active {
                    self.refresh_toolbar();
                }
            }
            EngineEvent::NewWindow(req) => {
                debug!("tab {id}: the page opens a window{}", if req.background { " (background tab)" } else { "" });
                self.on_new_window(idx, req)
            }
            EngineEvent::CloseRequested => {
                log!("tab {id}: the page closed itself (window.close)");
                self.close_tab(idx);
            }
            EngineEvent::ProcessFailed { detail, mut frame_hosts } => {
                let tab = &self.tabs[idx];
                let frames = if tab.private || frame_hosts.is_empty() {
                    String::new()
                } else {
                    // A page with ten diagrams has ten frames from one host.
                    frame_hosts.sort();
                    let hosts: Vec<String> = frame_hosts
                        .chunk_by(|a, b| a == b)
                        .map(|same| if same.len() > 1 { format!("{} ×{}", same[0], same.len()) } else { same[0].clone() })
                        .collect();
                    format!("; frames: {}", hosts.join(", "))
                };
                log!("tab {id} ({}): WebView2 {detail}{frames}", tab.site());
            }
            EngineEvent::RendererGone => {
                log!("tab {id}: page renderer gone; {}", if is_active { "reloading" } else { "discarded" });
                self.tabs[idx].drop_view();
                if is_active {
                    self.set_status(tr!("tab_page_stopped_was_loaded"));
                    self.ensure_view(idx);
                }
                self.refresh_all();
            }
            EngineEvent::BrowserGone => self.on_browser_gone(),
            EngineEvent::Shortcut(s) => {
                debug!("tab {id}: shortcut {s:?}");
                self.run_shortcut(s)
            }
            EngineEvent::SuspendFinished(ok) => {
                debug!("tab {id}: {}", if ok { "frozen" } else { "refused to freeze; asked to trim memory" });
                if !ok {
                    // Could not freeze (e.g. audio playing); at least ask it to trim memory.
                    if let Some(view) = &self.tabs[idx].view {
                        view.set_low_memory(true);
                    }
                }
                self.refresh_tabs();
            }
            EngineEvent::UnsavedInput(unsaved) => {
                // Explains in the log why a tab stays loaded past its discard time.
                if self.tabs[idx].unsaved != unsaved {
                    log!("tab {id}: {}", if unsaved { "holds unsent input" } else { "unsent input gone" });
                }
                self.tabs[idx].unsaved = unsaved;
            }
            EngineEvent::Audible(playing) => {
                trace!("tab {id}: audible={playing}");
                self.tabs[idx].audible = playing;
                self.refresh_tabs();
            }
            EngineEvent::PipStrip(used) => self.on_pip_strip(id, used),
            EngineEvent::Zoom(factor) => {
                trace!("tab {id}: zoom {factor}");
                self.set_site_zoom(idx, factor);
            }
            EngineEvent::FullScreen(on) => {
                debug!("tab {id}: page full screen {on}");
                // A background tab's video must not take over the window.
                // Nor must one that fills the small window.
                if idx == self.active && (!on || self.lent_to(id).is_none()) {
                    self.page_fullscreen = on;
                    self.apply_fullscreen();
                }
            }
            EngineEvent::Favicon(bytes) => {
                trace!("tab {id}: favicon, {} bytes", bytes.len());
                // The new page has no icon: drop the previous page's from the tab, cache nothing.
                if bytes.is_empty() {
                    self.tabs[idx].favicon = Image::default();
                    self.refresh_tabs();
                    return;
                }
                let url = self.tabs[idx].url.clone();
                // The disk cache would record a private visit, so a private tab's icon lives
                // only on that tab.
                if self.tabs[idx].private {
                    if let Some(image) = favicon::decode_png(&bytes) {
                        self.tabs[idx].favicon = image;
                        self.refresh_tabs();
                    }
                    return;
                }
                if let Some(image) = self.favicons.store(&url, &bytes) {
                    // Apply to every tab on the same host.
                    let host = url_input::host_of(&url);
                    for tab in &mut self.tabs {
                        if url_input::host_of(&tab.url) == host {
                            tab.favicon = image.clone();
                        }
                    }
                    self.refresh_tabs();
                    // The bookmarks bar is always on screen, so it cannot wait for a page switch.
                    if self.bookmarks.items().iter().any(|b| url_input::host_of(&b.url) == host) {
                        self.refresh_bookmarks();
                    }
                    if matches!(self.page(), Page::History | Page::NewTab) {
                        self.refresh_history();
                        self.refresh_top_sites();
                    }
                }
            }
        }
    }

    pub(super) fn on_new_window(&mut self, opener_idx: usize, req: NewWindowRequest) {
        let opener = self.tabs[opener_idx].id;
        if self.is_pip_window(opener, &req) {
            return self.open_pip_window(opener, req);
        }
        let lazy_url = !req.uri.is_empty() && req.uri != "about:blank";
        if req.background && lazy_url {
            // Ctrl/middle click: a discarded tab that loads when first opened. Costs no memory.
            req.complete_handled();
            self.insert_tab(opener_idx + 1, req.uri, String::new(), Some(opener));
            self.refresh_all();
            return;
        }
        // window.open() without a URL: the opener fills the page in; show it as a web page anyway.
        let url = if req.uri.is_empty() { "about:blank".to_string() } else { req.uri.clone() };
        let idx = self.insert_tab(opener_idx + 1, url, String::new(), Some(opener));
        let id = self.tabs[idx].id;
        self.start_create_view(id, Some(req));
        self.activate(idx);
    }
}
