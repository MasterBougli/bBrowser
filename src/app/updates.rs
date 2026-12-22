//! Checking for a new version of bBrowser.

use super::*;

impl App {
    /// Looks for a newer release in the background and stages it for the next start: at startup
    /// when auto_update is on, and whenever the settings page asks.
    pub(super) fn check_for_update(&mut self) {
        // One at a time; and once a build is staged, the next step is a restart, not another download.
        if self.update_checking || !self.ui.get_update_downloaded().is_empty() {
            return;
        }
        self.update_checking = true;
        self.ui.set_update_checking(true);
        self.ui.set_update_status(tr!("checking").into());
        let root = self.paths.root.clone();
        std::thread::spawn(move || {
            let report = |step: UpdateStep| {
                let _ = slint::invoke_from_event_loop(move || post(Event::Update(step)));
            };
            match update::check(env!("CARGO_PKG_VERSION")) {
                Ok(Some(release)) => {
                    log!("update available: {}", release.version);
                    report(UpdateStep::Downloading(release.version.clone()));
                    match update::download(&release, &root) {
                        Ok(()) => {
                            log!("update {} downloaded", release.version);
                            report(UpdateStep::Ready(release.version));
                        }
                        Err(e) => {
                            log!("update download failed: {e}");
                            report(UpdateStep::Failed(tr!("download_failed_reason", e = e)));
                        }
                    }
                }
                Ok(None) => {
                    log!("no update available");
                    report(UpdateStep::UpToDate);
                }
                Err(e) => {
                    log!("update check failed: {e}");
                    report(UpdateStep::Failed(tr!("check_failed", e = e)));
                }
            }
        });
    }

    pub(super) fn on_update(&mut self, step: UpdateStep) {
        let status = match step {
            UpdateStep::Downloading(version) => {
                self.ui.set_update_status(tr!("downloading_version", version = version).into());
                return;
            }
            UpdateStep::Ready(version) => {
                self.ui.set_notice(tr!("version_downloaded_restart_bbrowser_install", version = version).into());
                self.ui.set_update_ready(true);
                self.ui.set_update_downloaded(version.clone().into());
                tr!("downloaded_restart_install", version = version)
            }
            UpdateStep::UpToDate => tr!("you_have_latest_version").to_string(),
            UpdateStep::Failed(e) => e,
        };
        self.ui.set_update_status(status.into());
        self.update_checking = false;
        self.ui.set_update_checking(false);
    }
}
