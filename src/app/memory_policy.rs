//! Freeing memory: freezing and discarding background tabs, and measuring what each one uses.

use super::*;

impl App {
    pub(super) fn discard(&mut self, id: TabId) {
        let Some(idx) = self.index_of(id) else { return };
        let tab = &self.tabs[idx];
        if idx == self.active || self.companion() == Some(idx) || tab.creating || tab.view.is_none() {
            return;
        }
        // Enough to tell which rule fired: idle time, the tab cap, the budget or low free memory.
        let idle_s = self.now_ms().saturating_sub(tab.last_active_ms) / 1000;
        let resident = self.tabs.iter().filter(|t| t.residency() != Residency::Discarded).count();
        let tab = &mut self.tabs[idx];
        log!(
            "tab {id}: discarded ({}, {} MB, idle {idle_s}s; {resident} tabs hold pages, browser {} MB, {} MB free)",
            tab.site(),
            tab.bytes >> 20,
            self.usage.bytes >> 20,
            self.system_memory_free >> 20
        );
        tab.drop_view();
    }

    pub(super) fn suspend(&mut self, id: TabId) {
        let Some(idx) = self.index_of(id) else { return };
        let tab = &mut self.tabs[idx];
        if idx == self.active || tab.suspended {
            return;
        }
        if let Some(view) = &tab.view {
            log!("tab {id}: frozen ({})", tab.site());
            view.set_visible(false);
            view.try_suspend(id);
            tab.suspended = true;
        }
    }

    pub(super) fn on_engine_processes(&mut self, processes: Vec<webview::EngineProcess>) {
        let bytes: HashMap<u32, u64> = processes.iter().map(|p| (p.pid, memory::private_memory(p.pid))).collect();
        let frames: Vec<Option<u32>> = self.tabs.iter().map(|t| t.view.as_ref().and_then(WebView::frame_id)).collect();
        let renderers: Vec<(u32, Vec<u32>)> =
            processes.iter().filter(|p| p.kind == "renderer").map(|p| (p.pid, p.pages.clone())).collect();
        let size = |pid: u32| bytes.get(&pid).copied().unwrap_or(0);
        for (tab, bytes) in self.tabs.iter_mut().zip(memory::per_tab(&frames, &renderers, size)) {
            tab.bytes = bytes;
        }
        // What the browser holds besides its tabs, so a log can tell a leak (a renderer no tab
        // owns) from the shared processes every page needs.
        if logging::enabled(Level::Trace) {
            let rows: Vec<_> = processes.iter().map(|p| (p.kind, p.pages.as_slice(), size(p.pid))).collect();
            trace!(
                "memory by process: app {} MB, {}",
                memory::private_memory(std::process::id()) >> 20,
                memory::by_kind(&rows, &frames)
            );
        }
    }

    pub(super) fn apply_policy(&mut self, memory: Option<MemoryState>) {
        let beside = self.companion();
        let snapshots: Vec<TabSnapshot> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| TabSnapshot {
                id: t.id,
                residency: t.residency(),
                active: i == self.active || beside == Some(i),
                pinned: t.pinned,
                unsaved: t.unsaved,
                // Muting is how the user says the sound may go.
                audible: t.audible && !t.muted,
                kept: t.kept,
                last_active_ms: t.last_active_ms,
                bytes: t.bytes,
            })
            .collect();
        let actions = tabs::plan(&snapshots, self.now_ms(), memory, &Policy::from_config(&self.cfg));
        if actions.is_empty() {
            return;
        }
        for action in actions {
            match action {
                Action::Suspend(id) | Action::Discard(id) if self.holds_pip(id) => {}
                Action::Suspend(id) => self.suspend(id),
                Action::Discard(id) => self.discard(id),
            }
        }
        self.refresh_tabs();
        self.refresh_status();
    }
}
