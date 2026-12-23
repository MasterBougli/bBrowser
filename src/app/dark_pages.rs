//! Forced dark: the engine darkens the sites that have no dark look of their own.

use super::*;

impl App {
    /// Darkens the tab's page or stops doing so, as the settings and its site ask.
    pub(super) fn darken(&mut self, idx: usize) {
        let tab = &mut self.tabs[idx];
        let kept = url_input::host_of(&tab.url).is_some_and(|host| self.sites.get(&host).keep_colors);
        let on = self.cfg.force_dark && !kept;
        // Nothing is asked of the engine as long as the setting is off.
        if let Some(view) = tab.view.as_ref().filter(|_| tab.darkened != on) {
            view.force_dark(on);
            tab.darkened = on;
        }
    }

    pub(super) fn darken_all(&mut self) {
        for idx in 0..self.tabs.len() {
            self.darken(idx);
        }
    }

    pub(super) fn toggle_site_colors(&mut self, host: &str) {
        self.sites.change(host, |site| site.keep_colors = !site.keep_colors);
        self.sites.save_if_dirty();
        self.darken_all();
    }
}
