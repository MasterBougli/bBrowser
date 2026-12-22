//! Pushing the state of tabs, toolbar and status bar to the UI.

use super::*;

impl App {
    pub(super) fn set_status(&mut self, message: &str) {
        self.status_message = message.to_string();
        self.status_message_ms = self.now_ms();
        self.refresh_status();
    }

    /// The same rule as the UI's dark look (app.slint): the setting, or a private tab in front.
    pub(super) fn dark_ui(&self) -> bool {
        self.cfg.dark_mode || self.tabs.get(self.active).is_some_and(|t| t.private)
    }

    pub(super) fn refresh_all(&mut self) {
        platform::set_dark_menus(self.dark_ui());
        self.ui.set_suggestions_open(self.suggestions_open);
        self.refresh_tabs();
        self.refresh_toolbar();
        self.refresh_title();
        self.sync_address();
        self.refresh_status();
    }

    pub(super) fn refresh_tabs(&self) {
        let data: Vec<TabData> = self
            .tabs
            .iter()
            .map(|t| TabData {
                title: t.title.clone().into(),
                url: t.url.clone().into(),
                loading: t.loading && (t.view.is_some() || t.creating),
                discarded: t.residency() == Residency::Discarded && page_of(&t.url) == Page::Web,
                suspended: t.suspended,
                pinned: t.pinned,
                favicon: t.favicon.clone(),
                private: t.private,
                audible: t.audible,
                muted: t.muted,
                page: page_of(&t.url),
            })
            .collect();
        // Rows are updated in place: resetting the model rebuilds every tab item, and a tab being
        // dragged would be dropped mid-drag by any title or loading change.
        if self.models.tabs.row_count() == data.len() {
            for (i, row) in data.into_iter().enumerate() {
                if self.models.tabs.row_data(i).as_ref() != Some(&row) {
                    self.models.tabs.set_row_data(i, row);
                }
            }
        } else {
            self.models.tabs.set_vec(data);
            self.ui.invoke_end_tab_drag();
        }
        self.ui.set_active_tab(self.active as i32);
        self.ui.set_pinned_count(self.tabs.iter().filter(|t| t.pinned).count() as i32);
    }

    pub(super) fn refresh_toolbar(&self) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let web = self.page() == Page::Web;
        self.ui.set_can_go_back(web && tab.view.is_some() && tab.can_back);
        self.ui.set_can_go_forward(web && tab.view.is_some() && tab.can_forward);
        self.ui.set_loading(web && tab.loading);
        self.ui.set_bookmarked(web && self.bookmarks.contains(&tab.url));
    }

    pub(super) fn refresh_title(&self) {
        let title = self.tabs.get(self.active).map(|t| t.title.as_str()).unwrap_or("");
        // App name first: with only our own process left (no WebView2 children), Win10's Task
        // Manager names the app after the window title, so it should still read "bBrowser".
        let title = if title.is_empty() { "bBrowser".to_string() } else { format!("{title} - bBrowser") };
        self.ui.set_window_title(title.into());
    }

    pub(super) fn refresh_status(&self) {
        let resident = self.tabs.iter().filter(|t| t.residency() != Residency::Discarded).count();
        let mut status = tr!("tabs_memory", tabs = self.tabs.len(), live = resident);
        let blocked = webview::blocked_requests();
        if blocked > 0 {
            status.push_str(&tr!("requests_blocked", blocked = blocked));
        }
        if !self.status_message.is_empty() {
            status.push_str(" · ");
            status.push_str(&self.status_message);
        }
        self.ui.set_status_text(status.into());

        if self.usage.bytes > 0 {
            let mb = self.usage.bytes / (1024 * 1024);
            let mut text = tr!("memory_mb_mb_processes", used = mb, limit = self.cfg.memory_budget_mb, processes = self.usage.processes);
            if self.system_memory_free > 0 {
                text.push_str(&tr!("free_pc_mb", mb = self.system_memory_free / (1024 * 1024)));
            }
            self.ui.set_memory_text(text.into());
            self.ui.set_memory_over(mb > self.cfg.memory_budget_mb);
        }
    }

    pub(super) fn refresh_top_sites(&mut self) {
        let mut top: Vec<(String, String)> =
            self.history.top_sites(8).into_iter().map(|h| (h.url.clone(), h.title.clone())).collect();
        // Until there is any history, the new tab page's tiles show the first bookmarks instead.
        if top.is_empty() {
            top = self.bookmarks.items().iter().take(8).map(|b| (b.url.clone(), b.title.clone())).collect();
        }
        let items: Vec<LinkData> = top
            .into_iter()
            .map(|(url, title)| LinkData {
                title: if title.is_empty() { url.clone().into() } else { title.into() },
                detail: SharedString::new(),
                favicon: self.favicons.get(&url).unwrap_or_default(),
                url: url.into(),
            })
            .collect();
        self.models.top_sites.set_vec(items);
    }

    pub(super) fn set_tab_favicon_from_cache(&mut self, idx: usize) {
        if let Some(tab) = self.tabs.get(idx) {
            let url = tab.url.clone();
            if let Some(image) = self.favicons.get(&url) {
                self.tabs[idx].favicon = image;
            }
        }
    }
}
