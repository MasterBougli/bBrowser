//! Extensions: listing, installing from the store, switching on and off.

use super::*;

impl App {
    pub(super) fn any_profile(&self) -> Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Profile7> {
        self.tabs.iter().filter_map(|t| t.view.as_ref()).chain(self.extension_host.as_ref()).find_map(WebView::profile)
    }

    /// Gives the extensions page a hidden WebView of its own when no tab has one (a fresh start,
    /// only the new tab page open), so extensions can be listed and installed right away.
    pub(super) fn ensure_extension_host(&mut self) {
        if self.extension_host.is_some() || self.extension_host_creating || self.any_profile().is_some() {
            return;
        }
        let (Some(env), Some(hwnd)) = (self.env.clone(), self.hwnd) else { return };
        match webview::create_controller(&env, hwnd, false, |result| post(Event::ExtensionHostCreated(result))) {
            Ok(()) => self.extension_host_creating = true,
            Err(e) => log!("extension host WebView failed: {e}"),
        }
    }

    pub(super) fn on_extension_host_created(&mut self, result: Result<ICoreWebView2Controller, String>) {
        self.extension_host_creating = false;
        let Some(env) = self.env.clone() else { return };
        // Tab id 0, like DevTools: no tab, so its events go nowhere. It stays hidden and blank.
        match result.and_then(|c| WebView::attach(c, &env, 0, Rc::default(), None).map_err(|e| e.message().to_string())) {
            // Left the page meanwhile: dropping the view closes it.
            Ok(_) if self.page() != Page::Extensions && self.cookies_from.is_none() && self.import_restart_tries == 0 => {}
            Ok(host) => {
                self.extension_host = Some(host);
                self.import_cookies();
                if !self.extensions_synced {
                    self.sync_extensions(false);
                }
                self.request_extension_list();
            }
            Err(e) => {
                log!("extension host WebView failed: {e}");
                self.ui.set_extensions_message(tr!("cannot_read_extensions", e = e).into());
            }
        }
    }

    /// Installs extension folders that were not installed yet (or all of them when `force`).
    pub(super) fn sync_extensions(&mut self, force: bool) {
        let Some(profile) = self.any_profile() else {
            self.ui.set_extensions_message(tr!("extensions_unavailable_webview2_not_ready").into());
            return;
        };
        self.extensions_synced = true;
        let Ok(entries) = std::fs::read_dir(self.paths.extensions_dir()) else { return };
        let mut folders: Vec<(String, PathBuf)> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter_map(|p| Some((p.file_name()?.to_string_lossy().into_owned(), crx::manifest_dir(&p)?)))
            .collect();
        folders.sort();
        let mut started = 0;
        for (name, path) in folders {
            if !force && self.installed_extensions.contains_key(&name) {
                continue;
            }
            started += 1;
            webview::add_extension(&profile, &path, move |result| {
                post(Event::ExtensionInstalled { folder: name, result });
            });
        }
        if force {
            self.ui.set_extensions_message(
                if started == 0 { tr!("no_extension_install_folder_takes") } else { tr!("installing") }.into(),
            );
            if started == 0 {
                self.request_extension_list();
            }
        }
    }

    pub(super) fn on_extension_installed(&mut self, folder: String, result: Result<ExtensionInfo, String>) {
        match result {
            Ok(info) => {
                log!("extension installed: {} ({})", info.name, info.id);
                self.ui.set_extensions_message(tr!("installed_reload_page_use", name = info.name).into());
                self.installed_extensions.insert(folder, info.id);
            }
            Err(e) => {
                log!("extension {folder} failed: {e}");
                self.ui.set_extensions_message(tr!("could_not_install", folder = folder, e = e).into());
                // Remember the failure too so it is not retried on every start; "Recharger" retries.
                self.installed_extensions.insert(folder, String::new());
            }
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(&self.installed_extensions) {
            let _ = crate::paths::write_atomic(&self.paths.root.join("extensions.json"), &bytes);
        }
        self.request_extension_list();
    }

    pub(super) fn request_extension_list(&mut self) {
        if self.page() != Page::Extensions {
            return;
        }
        match self.any_profile() {
            Some(profile) => webview::list_extensions(&profile, |result| post(Event::ExtensionsListed(result))),
            // The extension host lists them once it is up.
            None if self.extension_host_creating => {}
            None => {
                self.models.extensions.set_vec(Vec::new());
                self.ui.set_extensions_message(tr!("extensions_unavailable_webview2_not_ready").into());
            }
        }
    }

    pub(super) fn on_extensions_listed(&mut self, result: Result<Vec<ExtensionInfo>, String>) {
        match result {
            Ok(list) => {
                if list.is_empty() && self.ui.get_extensions_message().is_empty() {
                    self.ui.set_extensions_message(tr!("no_extensions_installed").into());
                }
                self.models.extensions.set_vec(
                    list.into_iter()
                        .map(|e| ExtensionData { id: e.id.into(), name: e.name.into(), enabled: e.enabled })
                        .collect::<Vec<_>>(),
                );
            }
            Err(e) => self.ui.set_extensions_message(tr!("cannot_read_extensions", e = e).into()),
        }
    }

    /// Downloads an extension from the Chrome or Edge store and installs what comes out of it.
    pub(super) fn install_from_store(&mut self, input: &str) {
        if self.extension_installing {
            return;
        }
        let Some((id, stores)) = crx::parse_store_url(input) else {
            self.ui.set_extensions_message(tr!("extension_id_not_found").into());
            return;
        };
        if self.any_profile().is_none() {
            self.ui.set_extensions_message(tr!("extensions_unavailable_webview2_not_ready").into());
            return;
        }
        self.extension_installing = true;
        self.ui.set_extension_installing(true);
        self.ui.set_extensions_message(tr!("downloading", id = id).into());

        let dir = self.paths.extensions_dir();
        std::thread::spawn(move || {
            let result = crx::install(&id, stores, &dir);
            // Events carry COM pointers, so one is only ever built on the UI thread.
            let _ = slint::invoke_from_event_loop(move || post(Event::ExtensionDownloaded(result)));
        });
    }

    pub(super) fn on_extension_downloaded(&mut self, result: Result<String, String>) {
        self.extension_installing = false;
        self.ui.set_extension_installing(false);
        let folder = match result {
            Ok(folder) => folder,
            Err(e) => {
                log!("store install failed: {e}");
                self.ui.set_extensions_message(tr!("download_failed_reason", e = e).into());
                return;
            }
        };
        let path = self.paths.extensions_dir().join(&folder);
        let name = crx::manifest_name(&path).unwrap_or_else(|| folder.clone());
        log!("downloaded extension {folder} ({name})");
        // Dropping the bookkeeping entry means a re-download reinstalls rather than being skipped,
        // here or, without a profile yet, at the next sync.
        self.installed_extensions.remove(&folder);
        let Some(profile) = self.any_profile() else {
            self.ui.set_extensions_message(tr!("downloaded_but_webview2_not_ready", name = name).into());
            return;
        };
        self.ui.set_extensions_message(tr!("downloaded_installing", name = name).into());
        webview::add_extension(&profile, &path, move |result| {
            post(Event::ExtensionInstalled { folder, result });
        });
    }

    pub(super) fn change_extension(&mut self, id: String, change: ExtensionChange) {
        match self.any_profile() {
            Some(profile) => {
                webview::change_extension(&profile, id, change, |result| post(Event::ExtensionChanged(result)))
            }
            None => self.ui.set_extensions_message(tr!("extensions_unavailable_webview2_not_ready").into()),
        }
    }
}
