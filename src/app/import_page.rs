//! The import page: bookmarks, history and password files from any browser.

use super::*;

/// Writes any CSV-exported passwords queued earlier into our own WebView2 store, before the
/// environment is created (WebView2 locks `Login Data` once it runs).
pub(super) fn apply_pending_password_imports(paths: &Paths) {
    let pending_path = paths.root.join("pending-import.json");
    let pending = import::PendingImport::load(&pending_path);
    if pending.password_csvs.is_empty() {
        return;
    }
    let login_data = login_data_path(paths);
    let Some(key) = webview_password_key(paths) else {
        log!("pending password import deferred: WebView2 key not available yet");
        return;
    };
    let mut logins = Vec::new();
    for csv in &pending.password_csvs {
        match import::csv::read_logins_file(csv) {
            Ok(mut found) => logins.append(&mut found),
            Err(e) => log!("password CSV {}: {e}", csv.display()),
        }
    }
    match import::login_db::apply(&login_data, &key, &logins) {
        Ok(applied) => {
            log!("imported {} passwords ({} already present)", applied.added, applied.skipped_existing);
            let _ = import::PendingImport::default().save(&pending_path);
        }
        Err(e) => log!("password import deferred: {e}"),
    }
}

/// WebView2's own saved-passwords database.
pub(super) fn login_data_path(paths: &Paths) -> PathBuf {
    paths.webview_data().join("EBWebView/Default/Login Data")
}

/// The AES key WebView2 encrypts our saved passwords with; `None` before WebView2's first run.
pub(super) fn webview_password_key(paths: &Paths) -> Option<import::crypto::Key> {
    let local_state = paths.webview_data().join("EBWebView/Local State");
    import::crypto::key_from_local_state(&local_state, &platform::dpapi_unprotect)
}

impl App {
    pub(super) fn refresh_import(&mut self) {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
        let roaming = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
        self.import_profiles = import::detect_profiles(&local, &roaming);
        // Opera GX comes first in that list. It has a card of its own.
        let opera = |p: &Profile| matches!(p.kind, import::BrowserKind::OperaGx | import::BrowserKind::Opera);
        self.opera_profile = self.import_profiles.iter().position(opera).map(|i| self.import_profiles.remove(i));
        self.ui.set_opera_name(self.opera_profile.as_ref().map(|p| p.kind.label()).unwrap_or_default().into());
        let rows: Vec<ImportProfileData> = self
            .import_profiles
            .iter()
            .enumerate()
            .map(|(i, p)| ImportProfileData { id: i as i32, label: p.label().into(), selected: true })
            .collect();
        self.models.import_profiles.set_vec(rows);
        if self.import_profiles.is_empty() {
            self.ui.set_import_message("".into());
        }
    }

    pub(super) fn run_import(&mut self, want_bookmarks: bool, want_history: bool) {
        let selected: Vec<usize> = self
            .models
            .import_profiles
            .iter()
            .filter(|r| r.selected)
            .map(|r| r.id as usize)
            .filter(|&i| i < self.import_profiles.len())
            .collect();
        if selected.is_empty() {
            self.ui.set_import_message(tr!("tick_least_one_profile").into());
            return;
        }
        let what = import::Selection { bookmarks: want_bookmarks, history: want_history };
        let profiles: Vec<Profile> = selected.into_iter().map(|i| self.import_profiles[i].clone()).collect();
        let (n_bm, n_hist, errors) = self.import_pages(&profiles, what);
        let mut msg = tr!("bookmarks_history_pages_imported", n_bm = n_bm, n_hist = n_hist);
        if !errors.is_empty() {
            msg.push('\n');
            msg.push_str(&errors.join("\n"));
        }
        self.ui.set_import_message(msg.into());
    }

    /// Imports bookmarks and history: how many of each are new, and what went wrong.
    pub(super) fn import_pages(&mut self, profiles: &[Profile], what: import::Selection) -> (usize, usize, Vec<String>) {
        let scratch = self.paths.root.join("import-tmp");
        let (mut n_bm, mut n_hist, mut errors, mut icons) = (0usize, 0usize, Vec::new(), Vec::new());
        let now = storage::now_secs();
        for profile in profiles {
            let data = import::read_profile(profile, what, &scratch);
            errors.extend(data.errors);
            icons.extend(data.icons);
            for b in data.bookmarks {
                if self.bookmarks.contains(&b.url) {
                    self.bookmarks.file_if_loose(&b.url, &b.folder);
                } else {
                    self.bookmarks.add(&b.url, &b.title, &b.folder);
                    n_bm += 1;
                }
            }
            n_hist += self.history.merge(data.history.into_iter().map(|v| storage::HistoryEntry {
                url: v.url,
                title: v.title,
                last_visit: if v.last_visit > 0 { v.last_visit } else { now },
                visits: v.visits,
            }));
        }
        let _ = std::fs::remove_dir_all(&scratch);
        // Icons for what is on screen right after the import (bookmarks, new-tab tiles), so they
        // don't stay globes until each site is visited. The rest arrive as sites are visited.
        let hosts: HashSet<String> = self
            .bookmarks
            .items()
            .iter()
            .map(|b| b.url.as_str())
            .chain(self.history.top_sites(8).into_iter().map(|h| h.url.as_str()))
            .filter_map(url_input::host_of)
            .collect();
        self.favicons.import(&icons, &hosts);
        self.bookmarks.save_if_dirty();
        self.history.save_if_dirty();
        self.refresh_bookmarks();
        self.refresh_top_sites();
        (n_bm, n_hist, errors)
    }

    pub(super) fn import_passwords_csv(&mut self) {
        let Some(hwnd) = self.hwnd else { return };
        let Some(path) = platform::open_csv_dialog(hwnd) else { return };
        // Validate the CSV now so the user gets immediate feedback.
        match import::csv::read_logins_file(&path) {
            Ok(logins) => {
                let pending_path = self.paths.root.join("pending-import.json");
                let mut pending = import::PendingImport::load(&pending_path);
                pending.add_csv(path);
                let _ = pending.save(&pending_path);
                self.ui.set_import_message(
                    tr!("passwords_waiting_restart_bbrowser_finish", count = logins.len()).into(),
                );
            }
            Err(e) => self.ui.set_import_message(tr!("cannot_read_csv", e = e).into()),
        }
    }
}
