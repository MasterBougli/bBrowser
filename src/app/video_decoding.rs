//! Choosing what decodes videos, the graphics card or the processor, without restarting bBrowser.
//!
//! The engine reads that choice as it starts. So its process is let go, and once it has ended a new
//! one starts; pages load again as their tabs are shown.

use super::*;

/// How long the old engine may take to end before a new one is tried anyway.
const PATIENCE_MS: u64 = 10_000;

/// An engine that was told to end, and since when.
pub(super) struct EndingEngine {
    /// Kept until then: it is what tells that the process has ended.
    _env: ICoreWebView2Environment,
    since_ms: u64,
}

impl App {
    /// Puts the choice in the settings to use. Returns what to tell the user.
    pub(super) fn apply_video_decoding(&mut self) -> &'static str {
        let chosen = match self.cfg.video_decoding {
            VideoDecoding::Gpu => tr!("videos_now_on_gpu"),
            VideoDecoding::Cpu => tr!("videos_now_on_cpu"),
        };
        if self.end_engine("the choice of what decodes videos changed") {
            chosen
        } else {
            tr!("applies_after_restart")
        }
    }

    /// Has the engine start again, for what it only reads then. `false` when that has to wait for the
    /// next start of bBrowser.
    pub(super) fn end_engine(&mut self, why: &str) -> bool {
        if self.ending_engine.is_some() {
            return true; // The next engine has not read the settings yet.
        }
        let Some(env) = self.env.clone().filter(|_| !self.would_lose_something()) else { return false };
        if !webview::on_browser_exit(&env, || post(Event::EngineEnded)) {
            return false;
        }
        log!("ending the engine: {why}");
        self.ending_engine = Some(EndingEngine { _env: env, since_ms: self.now_ms() });
        let engine = self.closing_engine();
        self.close_devtools();
        self.forget_engine();
        if let Some(engine) = engine {
            std::thread::spawn(move || engine.see_out(|| {}));
        }
        self.drop_orphan_pip_window(None);
        self.refresh_tabs();
        true
    }

    /// Downloads, text not sent yet and private sessions end with the engine.
    fn would_lose_something(&self) -> bool {
        self.extension_host_creating
            || self.devtools_creating
            || !self.downloads_running.is_empty()
            || self.tabs.iter().any(|t| t.creating || t.unsaved || (t.private && t.view.is_some()))
    }

    pub(super) fn on_engine_ended(&mut self) {
        if self.ending_engine.take().is_some() {
            self.create_environment();
        }
    }

    /// Called every tick, in case the engine's end is never told.
    pub(super) fn hurry_ending_engine(&mut self) {
        if self.ending_engine.as_ref().is_some_and(|e| self.now_ms() - e.since_ms > PATIENCE_MS) {
            log!("the engine did not say it ended; starting another");
            self.on_engine_ended();
        }
    }
}
