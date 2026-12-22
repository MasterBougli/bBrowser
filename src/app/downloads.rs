//! Downloads.

use super::*;

impl App {
    pub(super) fn on_download(&mut self, id: u64, state: DownloadState, path: String) {
        match state {
            DownloadState::InProgress => {
                if !self.downloads_running.insert(id) {
                    return;
                }
            }
            // StateChanged can repeat; only a running download can finish.
            DownloadState::Completed | DownloadState::Canceled | DownloadState::Interrupted => {
                if !self.downloads_running.remove(&id) {
                    return;
                }
            }
        }
        debug!("download {id}: {state:?} {path}");
        // The button's colour and dot are easy to miss; say it in words, with the file's name.
        let path = PathBuf::from(path);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match state {
            DownloadState::Completed => {
                self.set_status(&tr!("downloaded", name = name));
                self.notified = Some(Notified::Download(path.clone()));
                self.notify(tr!("download_finished"), &name);
                self.last_download = Some(path);
                self.ui.set_download_done(true);
            }
            DownloadState::Interrupted => self.set_status(&tr!("download_failed", name = name)),
            DownloadState::InProgress | DownloadState::Canceled => {}
        }
        self.ui.set_downloads_visible(true);
        self.ui.set_downloading(!self.downloads_running.is_empty());
    }
}
