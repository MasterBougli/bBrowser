//! Asking for http pages over https first, and warning before opening one that has none.

use super::*;
use crate::guard::Reroute;

/// How long a site may take to answer over https.
const PATIENCE_MS: u64 = 8_000;
/// How many http addresses in a row a site may send to before that counts as having no https.
const MAX_HOPS: u32 = 5;

/// A page that was http and is being asked for over https.
pub(super) struct HttpsTry {
    http: String,
    since_ms: u64,
    hops: u32,
    /// The engine has started on it: the next page to start is another one.
    started: bool,
}

/// The page the user is asked about, and whether the engine already shows its own error for it.
pub(super) struct HttpWarning {
    url: String,
    failed: bool,
}

impl App {
    /// A page was stopped before it started, to be loaded from a better address.
    pub(super) fn on_reroute(&mut self, idx: usize, to: Reroute) {
        let now = self.now_ms();
        let tab = &mut self.tabs[idx];
        let before = tab.https_try.take();
        if let Some(http) = to.from_http {
            let host = url_input::host_of(&http);
            let hops = before.as_ref().filter(|_| to.redirected).map_or(0, |t| t.hops + 1);
            let sent_back = to.redirected && before.is_some_and(|t| url_input::host_of(&t.http) == host);
            if sent_back || hops > MAX_HOPS {
                return self.warn_about_http(idx, http, false);
            }
            tab.https_try = Some(HttpsTry { http, since_ms: now, hops, started: false });
        }
        tab.loading = true;
        if let Some(view) = &tab.view {
            view.navigate(&to.url);
        }
    }

    pub(super) fn on_page_starting(&mut self, idx: usize, redirected: bool) {
        let tab = &mut self.tabs[idx];
        if !redirected {
            if tab.https_try.as_ref().is_some_and(|t| t.started) {
                tab.https_try = None;
            } else if let Some(t) = &mut tab.https_try {
                t.started = true;
            }
        }
        if tab.http_warning.take().is_some() {
            self.layout_views();
        }
    }

    /// The page did not load: without https, unless it could not have loaded over http either.
    pub(super) fn on_page_failed(&mut self, idx: usize, error: &str) {
        let Some(tried) = self.tabs[idx].https_try.take() else { return };
        if !["host name", "disconnected"].iter().any(|e| error.starts_with(e)) {
            self.warn_about_http(idx, tried.http, true);
        }
    }

    /// Gives up on the sites that do not even refuse. Called every tick.
    pub(super) fn give_up_on_https(&mut self) {
        let now = self.now_ms();
        for idx in 0..self.tabs.len() {
            let tab = &mut self.tabs[idx];
            let Some(tried) = tab.https_try.take_if(|t| now - t.since_ms > PATIENCE_MS) else { continue };
            if let Some(view) = &tab.view {
                view.stop();
            }
            self.warn_about_http(idx, tried.http, false);
        }
    }

    fn warn_about_http(&mut self, idx: usize, url: String, failed: bool) {
        let tab = &mut self.tabs[idx];
        debug!("tab {}: no https ({})", tab.id, tab.site());
        tab.url = url.clone();
        tab.loading = false;
        tab.http_warning = Some(HttpWarning { url, failed });
        self.layout_views();
        self.refresh_all();
    }

    /// The site the active tab warns about, or nothing.
    pub(super) fn sync_http_warning(&self) {
        let warning = self.tabs.get(self.active).and_then(|t| t.http_warning.as_ref());
        self.ui.set_http_warning(warning.and_then(|w| url_input::host_of(&w.url)).unwrap_or_default().into());
    }

    /// The user wants the page all the same.
    pub(super) fn open_over_http(&mut self) {
        let idx = self.active;
        let Some(warning) = self.tabs[idx].http_warning.take() else { return };
        self.guard.allow_http(&warning.url);
        self.load(idx, warning.url);
        self.activate(idx);
    }

    /// Back to where the user was before that page.
    pub(super) fn leave_http_warning(&mut self) {
        let idx = self.active;
        let tab = &mut self.tabs[idx];
        let Some(warning) = tab.http_warning.take() else { return };
        let shown = tab.view.as_ref().map(WebView::source).unwrap_or_default();
        if warning.failed && tab.can_back {
            self.with_active_view(WebView::go_back);
        } else if warning.failed || !storage::is_recordable(&shown) {
            self.load(idx, String::new());
        } else {
            tab.url = shown;
        }
        self.activate(idx);
    }
}
