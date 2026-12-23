//! Hiding a part of a page the ad blocker left: the user points at it, and it stays hidden on that site.

use super::*;
use crate::site_rules::is_selector;

impl App {
    /// Lets the user point at the part to hide in the active tab.
    pub(super) fn pick_element(&mut self) {
        let tab = &self.tabs[self.active];
        let Some(view) = tab.view.as_ref().filter(|_| self.page() == Page::Web) else {
            return self.set_status(tr!("picker_needs_page"));
        };
        if !self.cfg.adblock {
            return self.set_status(tr!("picker_needs_adblock"));
        }
        let Some(host) = url_input::host_of(&tab.url) else { return };
        let options = serde_json::json!({ "help": tr!("picker_help") });
        let script = format!("(options => {{\n{}\n}})({options})", include_str!("../../assets/picker/pick.js"));
        let id = tab.id;
        view.evaluate_as_user(&script, move |selector| post(Event::ElementPicked { tab: id, host, selector }));
        view.focus();
    }

    /// The page hid the part itself; from now on it is hidden from the start.
    pub(super) fn on_element_picked(&mut self, id: TabId, host: &str, selector: String) {
        // Empty when the user gave up, "error: …" when the page was left meanwhile.
        if selector.is_empty() || selector.starts_with("error: ") {
            return;
        }
        if !is_selector(&selector) {
            return self.set_status(tr!("picker_failed"));
        }
        // A private tab leaves no trace of the sites it saw.
        if self.index_of(id).is_none_or(|i| self.tabs[i].private) {
            return self.set_status(tr!("element_hidden_private"));
        }
        self.sites.change(host, |site| {
            if !site.hidden.contains(&selector) {
                site.hidden.push(selector);
            }
        });
        self.sites.save_if_dirty();
        self.refresh_scripts_of(host);
        self.set_status(tr!("element_hidden"));
    }

    pub(super) fn show_hidden_elements(&mut self, host: &str) {
        self.sites.change(host, |site| site.hidden.clear());
        self.sites.save_if_dirty();
        self.refresh_scripts_of(host);
        self.with_active_view(WebView::reload);
    }

    fn refresh_scripts_of(&self, host: &str) {
        for tab in self.tabs.iter().filter(|t| url_input::host_of(&t.url).as_deref() == Some(host)) {
            if let Some(view) = &tab.view {
                view.refresh_scripts();
            }
        }
    }
}
