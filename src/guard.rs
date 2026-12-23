//! What a page is held to before it loads, shared with the handlers of every WebView: its address is
//! cleaned and asked for over https, and it may not ask for notifications if the user wants none.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{take_pwstr, PermissionRequestedEventHandler};
use windows::core::{Interface, BOOL, PWSTR};

use crate::config::Config;
use crate::{clean_links, https_first, url_input};

#[derive(Default)]
pub struct Guard {
    clean_links: Cell<bool>,
    https_first: Cell<bool>,
    refuse_notifications: Cell<bool>,
    /// Sites the user chose to see over http all the same, until bBrowser closes.
    http_allowed: RefCell<HashSet<String>>,
}

/// Where a page is to be loaded from instead.
#[derive(Debug, PartialEq)]
pub struct Reroute {
    pub url: String,
    /// The http address this is the https one of.
    pub from_http: Option<String>,
    /// A page that had already started to load sent here.
    pub redirected: bool,
}

impl Guard {
    pub fn follow(&self, cfg: &Config) {
        self.clean_links.set(cfg.clean_links);
        self.https_first.set(cfg.https_first);
        self.refuse_notifications.set(cfg.refuse_notifications);
    }

    pub fn allow_http(&self, url: &str) {
        self.http_allowed.borrow_mut().extend(url_input::host_of(url));
    }

    fn reroute(&self, url: &str, redirected: bool) -> Option<Reroute> {
        // A site that puts its trackers back would send the page round in circles.
        let cleaned = if self.clean_links.get() && !redirected { clean_links::clean(url) } else { None };
        let address = cleaned.as_deref().unwrap_or(url);
        let allowed = || url_input::host_of(url).is_some_and(|h| self.http_allowed.borrow().contains(&h));
        if self.https_first.get() && !allowed() {
            if let Some(https) = https_first::upgraded(address) {
                return Some(Reroute { url: https, from_http: Some(address.to_string()), redirected });
            }
        }
        cleaned.map(|url| Reroute { url, from_http: None, redirected })
    }

    /// Where to load the page that is about to start from instead, if anywhere.
    pub fn check(&self, args: &ICoreWebView2NavigationStartingEventArgs) -> Option<Reroute> {
        let (mut uri, mut redirected) = (PWSTR::null(), BOOL(0));
        unsafe {
            args.Uri(&mut uri).ok()?;
            args.IsRedirected(&mut redirected).ok()?;
        }
        let found = self.reroute(&take_pwstr(uri), redirected.as_bool())?;
        // Back, forward and reload show a page as it was. What a form sends would be lost on the way.
        let mut kind = COREWEBVIEW2_NAVIGATION_KIND_NEW_DOCUMENT;
        if let Ok(args) = args.cast::<ICoreWebView2NavigationStartingEventArgs3>() {
            let _ = unsafe { args.NavigationKind(&mut kind) };
        }
        let mut sends = BOOL(0);
        if let Ok(headers) = unsafe { args.RequestHeaders() } {
            let _ = unsafe { headers.Contains(windows::core::w!("Content-Type"), &mut sends) };
        }
        (kind == COREWEBVIEW2_NAVIGATION_KIND_NEW_DOCUMENT && !sends.as_bool()).then_some(found)
    }
}

/// Answers for the user where a setting already does; the engine asks about the rest.
pub fn watch_permissions(core: &ICoreWebView2, guard: std::rc::Rc<Guard>) -> windows::core::Result<()> {
    let handler = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
        unsafe {
            args.PermissionKind(&mut kind)?;
            if kind == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS && guard.refuse_notifications.get() {
                args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                // Not remembered, so that turning the setting off is enough to be asked again.
                if let Ok(args) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                    args.SetSavesInProfile(false)?;
                }
            }
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { core.add_PermissionRequested(&handler, &mut token) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_cleaned_then_asked_for_over_https() {
        let guard = Guard::default();
        assert_eq!(guard.reroute("http://a.fr/?utm_source=x", false), None);
        guard.follow(&Config::default());
        let found = guard.reroute("http://a.fr/?utm_source=x", false).unwrap();
        assert_eq!((found.url.as_str(), found.from_http.as_deref()), ("https://a.fr/", Some("http://a.fr/")));
        assert_eq!(guard.reroute("https://a.fr/?utm_source=x", false).unwrap().url, "https://a.fr/");
        assert_eq!(guard.reroute("https://a.fr/?utm_source=x", true), None);
        guard.allow_http("http://a.fr/");
        assert_eq!(guard.reroute("http://a.fr/", false), None);
        assert!(guard.reroute("http://b.fr/", false).is_some());
    }
}
