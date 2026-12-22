//! Keeping the ad blocker's lists up to date.

use super::*;
use crate::filters;

/// How long to leave the lists alone after a download that failed.
const RETRY_MS: u64 = 3600 * 1000;

impl App {
    /// Downloads the lists again once they are a few days old. Called every tick: cheap when not due.
    pub(super) fn update_filters_if_due(&mut self) {
        let now = self.now_ms();
        if !self.cfg.adblock || self.filters_checked_ms.is_some_and(|at| now - at < RETRY_MS) {
            return;
        }
        self.filters_checked_ms = Some(now);
        if !self.filters.needs_update() {
            return;
        }
        let dir = self.paths.filters();
        std::thread::spawn(move || {
            let result = filters::update(&dir);
            let _ = slint::invoke_from_event_loop(move || post(Event::FiltersUpdated(result)));
        });
    }

    pub(super) fn on_filters_updated(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => {
                self.filters.reload();
                log!("ad filter lists updated");
            }
            Err(e) => log!("cannot update the ad filter lists: {e}"),
        }
    }
}
