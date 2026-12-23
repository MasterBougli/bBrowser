//! The tab list: opening, activating, closing, loading and moving tabs.

use super::*;

impl App {
    pub(super) fn push_tab(&mut self, url: String, title: String) -> usize {
        let at = self.tabs.len();
        self.insert_tab(at, url, title, None)
    }

    pub(super) fn insert_tab(&mut self, at: usize, url: String, title: String, opener: Option<TabId>) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let mut tab = Tab::new(id, url, title);
        tab.opener = opener;
        tab.last_active_ms = self.now_ms();
        tab.favicon = self.favicons.get(&tab.url).unwrap_or_default();
        let at = at.min(self.tabs.len());
        self.tabs.insert(at, tab);
        if at <= self.active && self.tabs.len() > 1 {
            self.active += 1;
        }
        self.session_dirty = true;
        at
    }

    pub(super) fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    /// What the active tab shows.
    pub(super) fn page(&self) -> Page {
        self.tabs.get(self.active).map_or(Page::NewTab, |t| page_of(&t.url))
    }

    pub(super) fn activate(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let now = self.now_ms();
        if idx != self.active {
            if let Some(old) = self.tabs.get_mut(self.active) {
                old.last_active_ms = now;
            }
            self.active = idx;
            log!("tab {}: switched to ({}, {} tabs)", self.tabs[idx].id, self.tabs[idx].site(), self.tabs.len());
            // A video that was playing full screen is no longer the tab on screen.
            if self.page_fullscreen {
                self.page_fullscreen = false;
                self.apply_fullscreen();
            }
        }
        let page = self.page();
        // Docked DevTools inspect one tab's page; left open they would show it over another tab.
        let inspected = self.tabs[idx].id == self.devtools_tab && page == Page::Web;
        if !inspected && (self.devtools_view.is_some() || self.devtools_creating) {
            self.close_devtools();
        }
        self.suggestions_open = false;
        self.address_edited = false;
        let tab = &mut self.tabs[idx];
        tab.last_active_ms = now;
        if let Some(view) = &tab.view {
            if tab.suspended {
                view.resume();
                tab.suspended = false;
            }
            view.set_low_memory(false);
        }
        if page == Page::Extensions {
            self.ensure_extension_host();
        } else {
            self.extension_host = None;
        }
        // An internal page loads its data as it comes on screen, when its fields start out empty.
        if page != self.ui.get_page() {
            if self.ui.get_page() == Page::Passwords {
                self.forget_passwords();
            }
            self.ui.set_page(page);
            match page {
                Page::Bookmarks => self.refresh_bookmarks(),
                Page::History => {
                    self.history_query.clear();
                    self.refresh_history();
                }
                Page::Extensions => {
                    self.ui.set_extensions_message(SharedString::new());
                    self.request_extension_list();
                }
                Page::Settings => {
                    self.ui.set_settings(self.settings_data());
                    self.ui.set_default_browser(platform::is_default_browser());
                }
                Page::Import => {
                    if self.import_profiles.is_empty() {
                        self.refresh_import();
                    }
                }
                Page::Passwords => self.load_passwords(),
                Page::NewTab | Page::Web => {}
            }
        }
        self.ensure_view(idx);
        self.show_split();
        match page {
            Page::NewTab => {
                self.refresh_top_sites();
                self.focus_address();
            }
            Page::Web => self.with_active_view(WebView::focus),
            // Keys belong to the page on screen, not to a WebView hidden behind it.
            _ => {
                if let Some(hwnd) = self.hwnd {
                    win::focus_main_window(hwnd);
                }
                self.ui.invoke_focus_shortcuts();
            }
        }
        self.reopen_devtools();
        self.session_dirty = true;
        self.refresh_all();
        self.apply_policy(None);
    }

    pub(super) fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        // Closing the last tab closes the browser (like Chrome). Quitting this way means the user
        // finished with those tabs, so the next start is blank; closing the window with X restores.
        if self.tabs.len() == 1 {
            self.forget_session = true;
            self.quit("the last tab was closed");
            return;
        }
        let tab = self.tabs.remove(idx);
        log!("tab {}: closed ({})", tab.id, tab.site());
        if !tab.url.is_empty() && !tab.private {
            self.closed.push(SessionTab { url: tab.url.clone(), title: tab.title.clone(), pinned: tab.pinned, kept: tab.kept });
            if self.closed.len() > 25 {
                self.closed.remove(0);
            }
        }
        let opener = tab.opener;
        self.forget_split_of(tab.id);
        drop(tab); // closes its WebView
        self.drop_orphan_pip_window(None);
        self.session_dirty = true;

        if idx < self.active {
            self.active -= 1;
        } else if idx == self.active {
            // Back to the page that opened it (e.g. after a login popup), else the neighbour.
            self.active = opener.and_then(|id| self.index_of(id)).unwrap_or(idx.min(self.tabs.len() - 1));
        }
        let active = self.active;
        self.activate(active);
    }

    pub(super) fn navigate_active(&mut self, url: String) {
        let idx = self.active;
        self.load(idx, url);
        self.activate(idx);
    }

    /// Opens a URL from the bookmarks bar, a suggestion or an internal page, in the active tab like
    /// Chrome's history and bookmarks pages do.
    pub(super) fn open_url(&mut self, url: String) {
        self.navigate_active(url);
    }

    /// Points a tab at `url`. A web page loads in the tab's WebView; an internal page lets go of it.
    pub(super) fn load(&mut self, idx: usize, url: String) {
        let page = page_of(&url);
        let tab = &mut self.tabs[idx];
        // An internal page's title is not the web page's, which brings its own once it loads.
        if page_of(&tab.url) != Page::Web {
            tab.title.clear();
        }
        tab.url = url;
        tab.http_warning = None;
        self.session_dirty = true;
        if page != Page::Web {
            tab.title = INTERNAL_PAGES.iter().find(|p| p.0 == page).map_or("", |p| (p.2)()).to_string();
            tab.favicon = Image::default();
            tab.drop_view();
            // A WebView still on its way is closed when it arrives (on_view_created).
            tab.creating = false;
            return;
        }
        tab.loading = true;
        match &tab.view {
            Some(view) => view.navigate(&tab.url),
            None => self.ensure_view(idx),
        }
    }

    pub(super) fn toggle_pin(&mut self, idx: usize) {
        let Some(tab) = self.tabs.get_mut(idx) else { return };
        tab.pinned = !tab.pinned;
        self.reorder_pinned_first();
        self.session_dirty = true;
        let active = self.active;
        self.activate(active);
    }

    pub(super) fn duplicate_tab(&mut self, idx: usize) {
        let Some(tab) = self.tabs.get(idx) else { return };
        let (url, title) = (tab.url.clone(), tab.title.clone());
        if url.is_empty() {
            return;
        }
        let private = tab.private;
        let at = idx + 1;
        let new_idx = self.insert_tab(at, url, title, None);
        self.tabs[new_idx].private = private;
        self.activate(new_idx);
    }

    pub(super) fn move_tab(&mut self, from: usize, to: usize) {
        if from >= self.tabs.len() || to >= self.tabs.len() || from == to {
            return;
        }
        // Don't let a move cross the pinned/unpinned boundary.
        if self.tabs[from].pinned != self.tabs[to].pinned {
            return;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active = self.index_of_active_after_move(from, to);
        self.session_dirty = true;
        self.refresh_tabs();
    }

    pub(super) fn index_of_active_after_move(&self, from: usize, to: usize) -> usize {
        // Recompute the active index after moving an element from `from` to `to`.
        let a = self.active;
        if a == from {
            to
        } else if from < a && a <= to {
            a - 1
        } else if to <= a && a < from {
            a + 1
        } else {
            a
        }
    }

    pub(super) fn close_other_tabs(&mut self, keep: usize) {
        let Some(keep_id) = self.tabs.get(keep).map(|t| t.id) else { return };
        let ids: Vec<TabId> = self.tabs.iter().filter(|t| t.id != keep_id && !t.pinned).map(|t| t.id).collect();
        for id in ids {
            if let Some(i) = self.index_of(id) {
                self.close_tab(i);
            }
        }
    }

    pub(super) fn close_tabs_to_right(&mut self, from: usize) {
        let ids: Vec<TabId> =
            self.tabs.iter().skip(from + 1).filter(|t| !t.pinned).map(|t| t.id).collect();
        for id in ids {
            if let Some(i) = self.index_of(id) {
                self.close_tab(i);
            }
        }
    }

    /// Keeps pinned tabs as the first entries (stable within each group), tracking the active tab.
    pub(super) fn reorder_pinned_first(&mut self) {
        let active_id = self.tabs.get(self.active).map(|t| t.id);
        self.tabs.sort_by_key(|t| !t.pinned); // false (pinned) sorts before true
        if let Some(id) = active_id {
            self.active = self.index_of(id).unwrap_or(0);
        }
    }

    pub(super) fn toggle_mute(&mut self, idx: usize) {
        let Some(tab) = self.tabs.get_mut(idx) else { return };
        tab.muted = !tab.muted;
        if let Some(view) = &tab.view {
            view.set_muted(tab.muted);
        }
        self.refresh_tabs();
    }
}
