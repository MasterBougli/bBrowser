//! Picture-in-picture: the video of the active tab in a small window that stays on top.
//!
//! The full window is ours (`pip_window`) and holds the site's whole player, subtitles included.
//! Where a site or a video does not allow that, the engine's own window shows the picture alone.
//! A player that comes from another site, in a frame, takes its whole tab along: the page itself goes
//! in our window, with the player spread over it.

use super::*;
use crate::pip_window::{PipEvent, PipWindow};
use crate::webview::PipStrip;

/// The full window, and the tab whose player it shows.
pub(super) struct FullPip {
    tab: TabId,
    window: PipWindow,
    aspect: f64,
    /// The tab's own page is in the window.
    lent: bool,
}

const CLOSE: &str = "window.documentPictureInPicture?.window?.close()";
const FRAME_BACK: &str = include_str!("../../assets/pip/frame_back.js");

fn toggle_script(full: bool, lower_quality: bool) -> String {
    let options = serde_json::json!({ "full": full, "lowerQuality": lower_quality, "back": tr!("pip_back"), "close": tr!("pip_close") });
    format!("(async options => {{\n{}\n}})({options})", include_str!("../../assets/pip/toggle.js"))
}

impl App {
    pub(super) fn toggle_pip(&mut self) {
        // Wherever the user is, the shortcut first closes what is already open.
        if let Some(tab) = self.pip_window.as_ref().map(|p| p.tab) {
            self.close_pip_window(tab);
            return;
        }
        self.ask_for_pip(self.active, self.cfg.pip_full);
    }

    fn ask_for_pip(&mut self, idx: usize, full: bool) {
        let Some(tab) = self.tabs.get(idx) else { return };
        let Some(view) = tab.view.as_ref() else {
            self.set_status(tr!("open_page_with_video_use"));
            return;
        };
        let id = tab.id;
        self.pip_asked = full.then_some(id);
        view.evaluate_as_user(&toggle_script(full, self.cfg.pip_lower_quality), move |result| post(Event::Pip { tab: id, result }));
    }

    pub(super) fn on_pip(&mut self, id: TabId, result: String) {
        self.pip_asked = None;
        let Some(idx) = self.index_of(id) else { return };
        if let Some(aspect) = result.strip_prefix("frame:") {
            return self.lend_page(idx, aspect.parse().unwrap_or(16.0 / 9.0));
        }
        self.tabs[idx].pip = result == "on";
        match result.as_str() {
            "on" => self.set_status(tr!("picture_picture_switch_tabs_freely")),
            "off" => {}
            "none" => self.set_status(tr!("no_video_found_page")),
            other => {
                log!("tab {id}: picture-in-picture failed: {other}");
                if other.starts_with("plain:") {
                    self.drop_pip_window();
                    self.ask_for_pip(idx, false);
                } else {
                    self.set_status(tr!("picture_picture_could_not_open"));
                }
            }
        }
    }

    /// Puts the tab's page itself in the small window: its player already covers it.
    fn lend_page(&mut self, idx: usize, aspect: f64) {
        let (Some(main), Some(view)) = (self.hwnd, &self.tabs[idx].view) else { return };
        let window = match PipWindow::new(|event| post(Event::PipWindow(event))) {
            Ok(window) => window,
            Err(e) => {
                log!("cannot create the picture-in-picture window: {e}");
                view.execute_script(FRAME_BACK, |_| {});
                return self.set_status(tr!("picture_picture_could_not_open"));
            }
        };
        window.borrow_page(view.controller.clone());
        let id = self.tabs[idx].id;
        self.tabs[idx].pip = true;
        self.pip_window = Some(FullPip { tab: id, window, aspect, lent: true });
        self.layout_views();
        if let Some(pip) = &self.pip_window {
            pip.window.show(self.cfg.pip_place, aspect, main);
        }
        self.set_status(tr!("picture_picture_switch_tabs_freely"));
    }

    /// The small window, if it holds this tab's own page.
    pub(super) fn lent_to(&self, id: TabId) -> Option<&PipWindow> {
        self.pip_window.as_ref().filter(|p| p.lent && p.tab == id).map(|p| &p.window)
    }

    pub(super) fn on_pip_strip(&mut self, id: TabId, used: PipStrip) {
        let Some(window) = self.lent_to(id) else { return };
        match used {
            PipStrip::Move => window.start_move(),
            PipStrip::Close => self.close_pip_window(id),
            PipStrip::Back => {
                self.close_pip_window(id);
                self.on_pip_back(id);
            }
        }
    }

    fn on_pip_back(&mut self, id: TabId) {
        self.show_window();
        if let Some(idx) = self.index_of(id) {
            self.activate(idx);
        }
    }

    /// Whether this new window is the one `toggle_pip` made the page ask for.
    pub(super) fn is_pip_window(&self, opener: TabId, req: &NewWindowRequest) -> bool {
        self.pip_asked == Some(opener) && (req.uri.is_empty() || req.uri == "about:blank")
    }

    pub(super) fn open_pip_window(&mut self, tab: TabId, req: NewWindowRequest) {
        self.pip_asked = None;
        let (Some(env), Some(idx)) = (self.env.clone(), self.index_of(tab)) else { return req.complete_handled() };
        let window = match PipWindow::new(|event| post(Event::PipWindow(event))) {
            Ok(window) => window,
            Err(e) => {
                log!("cannot create the picture-in-picture window: {e}");
                return req.complete_handled();
            }
        };
        let hwnd = window.hwnd;
        self.pip_window = Some(FullPip { tab, window, aspect: req.aspect.unwrap_or(16.0 / 9.0), lent: false });
        let pending = Rc::new(RefCell::new(Some(req)));
        let request = pending.clone();
        let started = webview::create_controller(&env, hwnd, self.tabs[idx].private, move |result| {
            if let Some(request) = request.borrow_mut().take() {
                post(Event::PipViewCreated { result, request });
            }
        });
        if let Err(e) = started {
            log!("cannot create the picture-in-picture page: {e}");
            self.pip_window = None;
            if let Some(req) = pending.borrow_mut().take() {
                req.complete_handled();
            }
        }
    }

    pub(super) fn on_pip_view_created(&mut self, result: Result<ICoreWebView2Controller, String>, req: NewWindowRequest) {
        let (Some(pip), Some(main)) = (&self.pip_window, self.hwnd) else { return req.complete_handled() };
        let hosted = result.and_then(|c| pip.window.host(c).map_err(|e| e.message().to_string()));
        match hosted {
            Ok(core) => {
                unsafe {
                    let _ = req.args.SetNewWindow(&core);
                    let _ = req.deferral.Complete();
                }
                pip.window.show(self.cfg.pip_place, pip.aspect, main);
            }
            Err(e) => {
                log!("cannot show the picture-in-picture window: {e}");
                self.drop_pip_window();
                req.complete_handled();
            }
        }
    }

    pub(super) fn on_pip_window(&mut self, event: PipEvent) {
        let Some(tab) = self.pip_window.as_ref().map(|p| p.tab) else { return };
        match event {
            PipEvent::CloseAsked => self.close_pip_window(tab),
            PipEvent::Closed => self.forget_pip_window(),
            PipEvent::Back => self.on_pip_back(tab),
        }
    }

    /// Has the page take its player back and close the full window, if it is this tab's.
    pub(super) fn close_pip_window(&mut self, id: TabId) {
        if self.pip_window.as_ref().is_none_or(|p| p.tab != id) {
            return;
        }
        let lent = self.lent_to(id).is_some();
        match self.index_of(id).and_then(|i| self.tabs[i].view.as_ref()) {
            Some(view) if lent => {
                view.execute_script(FRAME_BACK, |_| {});
                self.forget_pip_window();
            }
            Some(view) => view.execute_script(CLOSE, |_| {}),
            None => self.forget_pip_window(),
        }
    }

    /// Drops the full window once the page it came from is gone.
    pub(super) fn drop_orphan_pip_window(&mut self, left_page: Option<TabId>) {
        let Some(tab) = self.pip_window.as_ref().map(|p| p.tab) else { return };
        let has_page = self.index_of(tab).is_some_and(|i| self.tabs[i].view.is_some());
        if !has_page || left_page == Some(tab) {
            self.forget_pip_window();
        }
    }

    fn forget_pip_window(&mut self) {
        let Some(pip) = &self.pip_window else { return };
        self.cfg.pip_place = pip.window.place().or(self.cfg.pip_place);
        let _ = self.cfg.save(&self.paths.config());
        if let Some(idx) = self.index_of(pip.tab) {
            self.tabs[idx].pip = false;
        }
        self.drop_pip_window();
    }

    fn drop_pip_window(&mut self) {
        let pip = self.pip_window.take();
        // The page may be waiting in that window, and would be destroyed with it: it leaves first.
        self.layout_views();
        drop(pip);
    }

    /// The full window, if it shows this tab's player.
    pub(super) fn pip_window_of(&self, id: TabId) -> Option<HWND> {
        self.pip_window.as_ref().filter(|p| p.tab == id).map(|p| p.window.hwnd)
    }

    /// Whether the full window shows this tab's player: its page must then keep running as if seen.
    pub(super) fn shows_in_pip_window(&self, id: TabId) -> bool {
        self.pip_window_of(id).is_some()
    }

    /// Whether the tab must be left running because its video plays in picture-in-picture. The
    /// engine's window has its own close button, so the page is asked each time.
    pub(super) fn holds_pip(&self, id: TabId) -> bool {
        if self.shows_in_pip_window(id) {
            return true;
        }
        let Some(tab) = self.index_of(id).map(|i| &self.tabs[i]).filter(|t| t.pip) else { return false };
        if let Some(view) = &tab.view {
            view.execute_script("!!document.pictureInPictureElement", move |r| {
                if r.as_deref() == Ok("false") {
                    post(Event::Pip { tab: id, result: "off".into() });
                }
            });
        }
        tab.view.is_some()
    }
}
