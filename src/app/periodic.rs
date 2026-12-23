//! Work done every two seconds: memory, status bar, saving.

use super::*;

impl App {
    /// Notices that the window was minimized or came back.
    pub(super) fn sync_minimized(&mut self) {
        let minimized = self.ui.window().is_minimized();
        if minimized == self.minimized {
            return;
        }
        self.minimized = minimized;
        // A minimized browser lets the visible page trim its memory too, unless its video goes on in
        // picture-in-picture.
        if let Some(tab) = self.tabs.get(self.active) {
            if let Some(view) = &tab.view {
                view.set_low_memory(minimized && !tab.pip && !tab.kept);
            }
        }
        self.layout_views();
        if !minimized {
            // The software renderer can come back from minimize with stale chrome (the toolbar
            // area goes blank), so force a full repaint.
            self.ui.window().request_redraw();
            if let Some(hwnd) = self.hwnd {
                win::repaint_all(hwnd);
                win::restore_page_focus(hwnd);
            }
        }
    }

    pub(super) fn tick(&mut self) {
        // Ticks come every 2 s; a long gap means the UI thread was stuck (or a menu was open, or
        // the PC slept). A stuck window is what Windows grays out or drops from its lists.
        let now = self.now_ms();
        if self.last_tick_ms > 0 && now - self.last_tick_ms > 10_000 {
            log!("no tick for {} s (UI thread busy, a menu open, or the PC asleep)", (now - self.last_tick_ms) / 1000);
        }
        self.last_tick_ms = now;
        self.update_filters_if_due();
        self.update_if_due();
        self.load_kept_tabs();
        self.give_up_on_https();
        self.watch_leaks_if_due();
        self.watch_animes_if_due();
        self.drop_orphan_pip_window(None);
        self.hurry_ending_engine();
        if let Some(hwnd) = self.hwnd {
            let state = win::window_state(hwnd);
            if state != self.logged_window_state {
                log!("window: {state}");
                self.logged_window_state = state;
            }
        }

        self.sync_minimized();

        let maximized = self.ui.window().is_maximized();
        if maximized != self.ui.get_window_maximized() {
            self.ui.set_window_maximized(maximized);
        }

        self.usage = memory::browser_usage();
        let sys = platform::system_memory();
        self.system_memory_free = sys.free_bytes;
        trace!(
            "memory: browser {} MB in {} processes, free {} MB; tabs {}",
            self.usage.bytes >> 20,
            self.usage.processes,
            sys.free_bytes >> 20,
            self.tabs.iter().map(|t| format!("{}:{:?}:{}MB", t.id, t.residency(), t.bytes >> 20)).collect::<Vec<_>>().join(" ")
        );
        self.apply_policy(Some(MemoryState { browser_bytes: self.usage.bytes, system_free_bytes: sys.free_bytes }));
        // Per-tab sizes for the next round's policy: the answer comes back asynchronously.
        if let Some(env) = &self.env {
            webview::engine_processes(env, |processes| post(Event::EngineProcesses(processes)));
        }
        // Every message is a one-off notice ("bookmark added", "private tab: …"); left up, it
        // goes on describing a tab or an action that is long gone.
        if !self.status_message.is_empty() && self.now_ms().saturating_sub(self.status_message_ms) > 8_000 {
            self.status_message.clear();
        }
        self.refresh_status();
        // The choice is made in Windows' Settings, so the page catches up when the user comes back.
        if self.page() == Page::Settings {
            self.ui.set_default_browser(platform::is_default_browser());
        }

        let now = self.now_ms();
        if now.saturating_sub(self.last_save_ms) > 30_000 {
            self.bookmarks.save_if_dirty();
            // The history is one file of several MB, so it is not rewritten as often as the rest.
            if now.saturating_sub(self.last_history_save_ms) > 300_000 {
                self.history.save_if_dirty();
                self.last_history_save_ms = now;
            }
            self.zoom.save_if_dirty();
            if self.session_dirty {
                self.save_session();
            }
            self.last_save_ms = now;
        }
    }
}
