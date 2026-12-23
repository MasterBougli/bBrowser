//! Keeping bBrowser up to date: a new version is downloaded by itself and installed at the next start.
//! When that cannot be done, the user is told and led to the page to download it from.

use super::*;

/// How often to look for a new version while bBrowser stays open.
const CHECK_EVERY_MS: u64 = 6 * 3600 * 1000;
/// How soon to try again when GitHub could not be reached, as on a PC that has just started.
const RETRY_MS: u64 = 30 * 60 * 1000;

/// Finds and downloads a version newer than the running one, or than the one already waiting for a
/// restart (`waiting`), which it then replaces. `report` is told how it goes. `blocked` is why the last one could not
/// be installed: then nothing is downloaded, as it would only fail again.
fn update_from_github(root: &Path, waiting: Option<&str>, blocked: Option<String>, report: impl Fn(UpdateStep)) {
    let release = match update::check(waiting.unwrap_or(env!("CARGO_PKG_VERSION"))) {
        Ok(Some(release)) => release,
        Ok(None) => {
            log!("no update available");
            return report(UpdateStep::UpToDate);
        }
        Err(e) => {
            log!("update check failed: {e}");
            return report(UpdateStep::Failed(tr!("check_failed", e = e)));
        }
    };
    let version = release.version.trim_start_matches('v').to_string();
    log!("update available: {version}");
    if update::waits_for_signature(&release) {
        log!("update {version} is not signed yet");
        return report(UpdateStep::Failed(tr!("update_not_signed_yet", version = version)));
    }
    let replaceable = match blocked {
        Some(reason) => Err(reason),
        None => std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| update::can_replace(&exe)),
    };
    let downloaded = replaceable.and_then(|()| {
        report(UpdateStep::Downloading(version.clone()));
        update::download(&release, root).map_err(|e| tr!("download_failed_reason", e = e))
    });
    match downloaded {
        Ok(()) => {
            log!("update {version} downloaded");
            report(UpdateStep::Ready(version));
        }
        // Not something to have people install by hand.
        Err(reason) if reason.contains(tr!("update_badly_signed")) => {
            log!("update {version} REFUSED: its signature is wrong");
            report(UpdateStep::Failed(reason));
        }
        // The one already waiting can still be installed, and this one be tried again later.
        Err(reason) if waiting.is_some() => {
            log!("update {version} not downloaded, keeping the one that waits: {reason}");
            report(UpdateStep::Failed(reason));
        }
        Err(reason) => {
            log!("update {version} has to be installed by hand: {reason}");
            report(UpdateStep::ByHand { version, reason });
        }
    }
}

impl App {
    /// Looks for a new version now and then, if the user lets bBrowser do so. Called every tick.
    pub(super) fn update_if_due(&mut self) {
        if self.cfg.auto_update && self.now_ms() >= self.update_due_ms {
            self.check_for_update();
        }
    }

    /// Looks for a newer release in the background and stages it for the next start.
    pub(super) fn check_for_update(&mut self) {
        if self.update_checking {
            return;
        }
        self.update_due_ms = self.now_ms() + CHECK_EVERY_MS;
        self.update_checking = true;
        self.ui.set_update_checking(true);
        self.ui.set_update_status(tr!("checking").into());
        let (root, blocked) = (self.paths.root.clone(), self.update_blocked.clone());
        let waiting = self.waiting_update();
        std::thread::spawn(move || {
            update_from_github(&root, waiting.as_deref(), blocked, |step| {
                let _ = slint::invoke_from_event_loop(move || post(Event::Update(step)));
            });
        });
    }

    /// The version already downloaded, that a restart installs.
    fn waiting_update(&self) -> Option<String> {
        Some(self.ui.get_update_downloaded().to_string()).filter(|version| !version.is_empty())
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
                self.ui.set_notice_by_hand(false);
                self.ui.set_notice_animes(false);
                self.ui.set_update_by_hand(false);
                self.ui.set_update_downloaded(version.clone().into());
                tr!("downloaded_restart_install", version = version)
            }
            UpdateStep::ByHand { version, reason } => {
                let text = tr!("version_to_install_by_hand", version = version);
                self.ui.set_update_by_hand(true);
                // Once per version: the check comes back every few hours.
                if self.update_told != version {
                    self.ui.set_notice(text.clone().into());
                    self.ui.set_notice_by_hand(true);
                    self.ui.set_notice_animes(false);
                    self.notified = Some(Notified::Release);
                    self.notify(tr!("new_bbrowser_version"), &text);
                    self.update_told = version;
                }
                format!("{text} {reason}")
            }
            UpdateStep::UpToDate => match self.waiting_update() {
                Some(version) => tr!("downloaded_is_latest", version = version),
                None => tr!("you_have_latest_version").to_string(),
            },
            UpdateStep::Failed(e) => {
                self.update_due_ms = self.now_ms() + RETRY_MS;
                e
            }
        };
        self.ui.set_update_status(status.into());
        self.update_checking = false;
        self.ui.set_update_checking(false);
    }

    /// Opens the page the new version can be downloaded from.
    pub(super) fn open_release_page(&mut self) {
        let at = self.active + 1;
        let idx = self.insert_tab(at, update::RELEASES_PAGE.into(), String::new(), None);
        self.activate(idx);
        self.refresh_all();
    }
}
