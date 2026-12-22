//! Moving a whole Opera GX profile over (the reading itself is in `import::opera`).

use super::*;

/// Moves what an Opera import left for this start: everything WebView2 locks once it runs. Returns
/// the profile whose cookies are still to be handed to WebView2, and a line per result.
pub(super) fn apply_pending_opera_import(paths: &Paths) -> (Option<PathBuf>, Vec<String>) {
    let pending_path = paths.root.join("pending-import.json");
    let mut pending = import::PendingImport::load(&pending_path);
    let Some(job) = pending.opera.take() else { return (None, Vec::new()) };
    // Whatever happens below is reported once and not tried again at every start.
    let _ = pending.save(&pending_path);
    let own_profile = paths.webview_data().join("EBWebView/Default");
    let scratch = paths.root.join("import-tmp");
    let mut report = Vec::new();
    if job.passwords {
        let keys = import::crypto::key_from_local_state(&job.local_state(), &platform::dpapi_unprotect)
            .ok_or(tr!("opera_key_cannot_be_read").to_string())
            .and_then(|theirs| webview_password_key(paths).map(|ours| (theirs, ours)).ok_or(tr!("webview2_key_missing").into()));
        let result = keys.and_then(|(theirs, ours)| {
            let (logins, failed) = import::opera::read_logins(&job.profile, &theirs, &scratch)?;
            let applied = import::login_db::apply(&login_data_path(paths), &ours, &logins)?;
            Ok((applied, failed))
        });
        report.push(match result {
            Ok((applied, failed)) => {
                let mut line = tr!("passwords_imported", count = applied.added);
                if applied.skipped_existing > 0 {
                    line.push_str(&tr!("already_there", count = applied.skipped_existing));
                }
                if failed > 0 {
                    line.push_str(&tr!("unreadable", failed = failed));
                }
                line
            }
            Err(e) => tr!("passwords_failed", e = e),
        });
    }
    if job.site_data {
        report.push(match import::opera::copy_site_data(&job.profile, &own_profile, &paths.root.join("import-backup")) {
            Ok(sites) => tr!("site_data_local_storage_databases", sites = sites),
            Err(e) => tr!("site_data_failed", e = e),
        });
    }
    if job.autofill {
        report.push(match import::opera::copy_autofill(&job.profile, &own_profile.join("Web Data"), &scratch) {
            Ok(n) => tr!("autofill_entries_added", n = n),
            Err(e) => tr!("autofill_failed", e = e),
        });
    }
    // The copies hold passwords, encrypted; don't leave them lying around.
    let _ = std::fs::remove_dir_all(&scratch);
    for line in &report {
        log!("opera import: {line}");
    }
    (job.cookies.then_some(job.profile), report)
}

impl App {
    /// Moves the chosen parts of the Opera profile over. Bookmarks, history and tabs are done at
    /// once; the rest needs WebView2 stopped, so it is queued and bBrowser restarts itself.
    pub(super) fn import_opera(&mut self, what: OperaImport) {
        let Some(profile) = self.opera_profile.clone() else { return };
        let name = profile.kind.label();
        let needs_closed = what.passwords || what.cookies || what.site_data || what.autofill || what.tabs;
        if needs_closed && !import::opera::is_closed(&profile.dir) {
            self.set_import_report(vec![tr!("still_open_locks_data_close", name = name)]);
            return;
        }
        let mut report = Vec::new();
        if what.bookmarks || what.history {
            let selection = import::Selection { bookmarks: what.bookmarks, history: what.history };
            let (bookmarks, history, errors) = self.import_pages(std::slice::from_ref(&profile), selection);
            report.push(tr!("bookmarks_added_history_pages_added", bookmarks = bookmarks, history = history));
            report.extend(errors);
        }
        if what.tabs {
            let open: HashSet<String> = self.tabs.iter().map(|t| t.url.clone()).collect();
            let tabs: Vec<_> =
                import::opera::read_open_tabs(&profile.dir).into_iter().filter(|t| !open.contains(&t.url)).collect();
            report.push(tr!("tabs_reopened_each_loads_only", count = tabs.len()));
            for t in tabs {
                let idx = self.push_tab(t.url, t.title);
                self.tabs[idx].pinned = t.pinned;
            }
            self.reorder_pinned_first();
            self.refresh_all();
        }
        for line in &report {
            log!("opera import: {line}");
        }
        let job = import::opera::Job {
            profile: profile.dir,
            passwords: what.passwords,
            cookies: what.cookies,
            site_data: what.site_data,
            autofill: what.autofill,
        };
        if !job.is_empty() {
            let pending_path = self.paths.root.join("pending-import.json");
            let mut pending = import::PendingImport::load(&pending_path);
            pending.opera = Some(job);
            match pending.save(&pending_path) {
                Ok(()) => {
                    report.push(tr!("restarting_bbrowser_finish_import").into());
                    self.import_restart_tries = 0;
                    post(Event::RestartForImport);
                }
                Err(e) => report.push(tr!("cannot_prepare_rest_import", e = e)),
            }
        }
        self.set_import_report(report);
    }

    pub(super) fn set_import_report(&mut self, report: Vec<String>) {
        self.ui.set_opera_message(report.join("\n").into());
        self.import_report = report;
    }

    /// Restarts once WebView2 has created our own profile, which the import writes into. A
    /// browser that has not shown a single page yet has none, so a hidden page creates it.
    pub(super) fn restart_for_import(&mut self) {
        if login_data_path(&self.paths).is_file() && webview_password_key(&self.paths).is_some() {
            self.restart = true;
            self.quit("restarting to finish the Opera import");
            return;
        }
        self.import_restart_tries += 1;
        if self.import_restart_tries > 60 {
            self.import_restart_tries = 0;
            self.set_import_report(vec![
                tr!("webview2_has_not_created_profile").into(),
            ]);
            return;
        }
        self.ensure_extension_host();
        slint::Timer::single_shot(Duration::from_millis(500), || post(Event::RestartForImport));
    }

    /// Hands Opera's cookies to WebView2, through whichever WebView there is.
    pub(super) fn import_cookies(&mut self) {
        let Some(view) = self.tabs.iter().filter(|t| !t.private).filter_map(|t| t.view.as_ref()).chain(self.extension_host.as_ref()).next()
        else {
            return;
        };
        let Some(profile) = self.cookies_from.take() else { return };
        let local_state = profile.parent().unwrap_or(&profile).join("Local State");
        let scratch = self.paths.root.join("import-tmp");
        let result = import::crypto::key_from_local_state(&local_state, &platform::dpapi_unprotect)
            .ok_or(tr!("opera_key_cannot_be_read").to_string())
            .and_then(|key| import::opera::read_cookies(&profile, &key, &scratch, storage::now_secs()))
            .and_then(|cookies| view.add_cookies(&cookies.items).map(|n| (n, cookies)).map_err(|e| e.message().to_string()));
        let _ = std::fs::remove_dir_all(&scratch);
        let line = match result {
            Ok((added, cookies)) => {
                let _ = view.count_cookies(|stored| post(Event::CookiesImported { stored }));
                let mut line = tr!("sign_ins_cookies_imported_out", added = added, total = cookies.items.len());
                if cookies.partitioned > 0 {
                    line.push_str(&tr!("embedded_content_cookies_skipped", count = cookies.partitioned));
                }
                if cookies.failed > 0 {
                    line.push_str(&tr!("unreadable", failed = cookies.failed));
                }
                line
            }
            Err(e) => tr!("sign_ins_failed", e = e),
        };
        log!("opera import: {line}");
        let mut report = std::mem::take(&mut self.import_report);
        report.push(line);
        self.set_import_report(report);
    }

    pub(super) fn on_cookies_imported(&mut self, stored: usize) {
        log!("opera import: WebView2 now holds {stored} cookies");
        let mut report = std::mem::take(&mut self.import_report);
        report.push(tr!("import_finished_cookies_active_bbrowser", stored = stored));
        self.set_import_report(report);
        if self.page() != Page::Extensions {
            self.extension_host = None;
        }
    }
}
