//! JavaScript without compilation, for the sites the user chose: slower, but out of reach of most
//! attacks on the engine. The engine only reads that choice as it starts.

use super::*;
use crate::engine_prefs;

impl App {
    /// Called before each start of the engine.
    pub(super) fn write_strict_sites(&self) {
        if let Err(e) = engine_prefs::set_strict_hosts(&self.paths.webview_data(), &self.sites.strict_hosts()) {
            log!("cannot write the sites without compiled scripts: {e}");
        }
    }

    pub(super) fn toggle_strict_site(&mut self, host: &str) {
        let on = !self.sites.get(host).strict;
        self.sites.change(host, |site| site.strict = on);
        self.sites.save_if_dirty();
        let restarted = self.end_engine("sites without compiled scripts changed");
        self.set_status(match (restarted, on) {
            (false, _) => tr!("applies_after_restart"),
            (true, true) => tr!("site_now_strict"),
            (true, false) => tr!("site_no_longer_strict"),
        });
    }
}
