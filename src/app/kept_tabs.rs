//! Tabs the user wants running at all times: never frozen nor unloaded, and loaded again by themselves
//! when bBrowser starts or their page stops.

use super::*;

/// How long to wait before loading a tab again, so that a page that crashes at once is not in a loop.
const RELOAD_AFTER_MS: u64 = 60 * 1000;

impl App {
    pub(super) fn toggle_kept(&mut self, id: TabId) {
        let Some(tab) = self.index_of(id).map(|idx| &mut self.tabs[idx]) else { return };
        tab.kept = !tab.kept;
        tab.kept_loaded_ms = None;
        log!("tab {id}: {} ({})", if tab.kept { "kept running" } else { "no longer kept running" }, tab.site());
        if let Some(view) = tab.view.as_ref().filter(|_| tab.kept) {
            if tab.suspended {
                view.resume();
                tab.suspended = false;
            }
            view.set_low_memory(false);
        }
        // Its idle time starts now: turning this off should not unload the tab at once.
        tab.last_active_ms = self.started.elapsed().as_millis() as u64;
        self.session_dirty = true;
        self.load_kept_tabs();
        self.refresh_tabs();
        self.refresh_status();
    }

    /// Loads the kept tabs that hold no page, once the tab on screen has loaded. Called every tick.
    pub(super) fn load_kept_tabs(&mut self) {
        let now = self.now_ms();
        if self.env.is_none() || self.tabs.get(self.active).is_some_and(|t| t.creating || t.loading) {
            return;
        }
        for idx in 0..self.tabs.len() {
            let tab = &mut self.tabs[idx];
            let waits = tab.kept_loaded_ms.is_some_and(|at| now - at < RELOAD_AFTER_MS);
            if tab.kept && !waits && tab.residency() == Residency::Discarded && page_of(&tab.url) == Page::Web {
                tab.kept_loaded_ms = Some(now);
                log!("tab {}: loaded in the background, as it is kept running ({})", tab.id, tab.site());
                self.ensure_view(idx);
            }
        }
    }
}
