//! What the user asked for: UI events and keyboard shortcuts, handed to the feature they belong to.

use super::*;

pub(super) fn wire_callbacks(ui: &AppWindow) {
    fn ui_post(event: UiEvent) {
        post(Event::Ui(event));
    }
    ui.on_command(|name| {
        if let Some(s) = shortcuts::from_name(&name) {
            ui_post(UiEvent::Command(s));
        }
    });
    ui.on_select_tab(|i| ui_post(UiEvent::SelectTab(i.max(0) as usize)));
    ui.on_move_tab(|from, to| ui_post(UiEvent::MoveTab(from.max(0) as usize, to.max(0) as usize)));
    ui.on_close_tab(|i| ui_post(UiEvent::CloseTab(i.max(0) as usize)));
    ui.on_tab_context_menu(|i| ui_post(UiEvent::TabContextMenu(i.max(0) as usize)));
    ui.on_toggle_tab_mute(|i| ui_post(UiEvent::ToggleMute(i.max(0) as usize)));
    ui.on_main_menu(|x, y| ui_post(UiEvent::MainMenu(x, y)));
    ui.on_site_menu(|x, y| ui_post(UiEvent::SiteMenu(x, y)));
    ui.on_open_over_http(|| ui_post(UiEvent::OpenOverHttp));
    ui.on_leave_http_warning(|| ui_post(UiEvent::LeaveHttpWarning));
    ui.on_check_leaks(|| ui_post(UiEvent::CheckLeaks));
    ui.on_address_menu(|| ui_post(UiEvent::AddressMenu));
    ui.on_navigate(|text| ui_post(UiEvent::Navigate(text.into())));
    ui.on_open_url(|url| ui_post(UiEvent::OpenUrl(url.into())));
    ui.on_open_url_new_tab(|url| ui_post(UiEvent::OpenUrlNewTab(url.into())));
    ui.on_switch_to_tab(|id| ui_post(UiEvent::SwitchToTab(id.max(0) as TabId)));
    ui.on_go_back(|| ui_post(UiEvent::Back));
    ui.on_go_forward(|| ui_post(UiEvent::Forward));
    ui.on_reload(|| ui_post(UiEvent::Reload));
    ui.on_stop(|| ui_post(UiEvent::Stop));
    ui.on_address_edited(|text| ui_post(UiEvent::AddressEdited(text.into())));
    ui.on_address_focus_changed(|focused| ui_post(UiEvent::AddressFocus(focused)));
    ui.on_close_suggestions(|| ui_post(UiEvent::CloseSuggestions));
    ui.on_show_page(|page| ui_post(UiEvent::ShowPage(page)));
    ui.on_remove_bookmark(|i| ui_post(UiEvent::RemoveBookmark(i.max(0) as usize)));
    ui.on_save_bookmark(|i, title, url, folder| {
        ui_post(UiEvent::SaveBookmark { index: i.max(0) as usize, title: title.into(), url: url.into(), folder: folder.into() })
    });
    ui.on_bookmark_menu(|i| ui_post(UiEvent::BookmarkMenu(i.max(0) as usize)));
    ui.on_bookmark_folder_menu(|path, x, y| ui_post(UiEvent::BookmarkFolderMenu(path.into(), x, y)));
    ui.on_bookmark_overflow_menu(|first, x, y| ui_post(UiEvent::BookmarkOverflowMenu(first.max(0) as usize, x, y)));
    ui.on_bookmark_folder_context_menu(|path| ui_post(UiEvent::BookmarkFolderContextMenu(path.into())));
    ui.on_move_bar_item(|from, to| ui_post(UiEvent::MoveBarItem(from.max(0) as usize, to.max(0) as usize)));
    ui.on_history_search(|q| ui_post(UiEvent::HistorySearch(q.into())));
    ui.on_remove_history(|url| ui_post(UiEvent::RemoveHistory(url.into())));
    ui.on_clear_history(|| ui_post(UiEvent::ClearHistory));
    ui.on_install_extension(|url| ui_post(UiEvent::InstallExtension(url.into())));
    ui.on_toggle_extension(|id, enabled| ui_post(UiEvent::ToggleExtension(id.into(), enabled)));
    ui.on_remove_extension(|id| ui_post(UiEvent::RemoveExtension(id.into())));
    ui.on_open_extensions_folder(|| ui_post(UiEvent::OpenExtensionsFolder));
    ui.on_reload_extensions(|| ui_post(UiEvent::ReloadExtensions));
    ui.on_open_data_folder(|| ui_post(UiEvent::OpenDataFolder));
    ui.on_open_log_file(|| ui_post(UiEvent::OpenLogFile));
    ui.on_edit_blocklist(|| ui_post(UiEvent::EditBlocklist));
    ui.on_make_default_browser(|| ui_post(UiEvent::MakeDefaultBrowser));
    ui.on_restart_to_update(|| ui_post(UiEvent::RestartToUpdate));
    ui.on_check_update(|| ui_post(UiEvent::CheckUpdate));
    ui.on_open_release(|| ui_post(UiEvent::OpenRelease));
    ui.on_save_settings(|s| ui_post(UiEvent::SaveSettings(s)));
    ui.on_set_switch(|key, on| ui_post(UiEvent::SetSwitch(key.to_string(), on)));
    ui.on_open_anime_news(|| ui_post(UiEvent::OpenAnimeNews));
    ui.on_dismiss_notice(|| ui_post(UiEvent::DismissNotice));
    ui.on_content_geometry_changed(|| ui_post(UiEvent::GeometryChanged));
    ui.on_toggle_devtools(|| ui_post(UiEvent::ToggleDevtools));
    ui.on_devtools_dock_to(|side| ui_post(UiEvent::DockDevtools(side)));
    ui.on_minimize_window(|| ui_post(UiEvent::MinimizeWindow));
    ui.on_toggle_maximize_window(|| ui_post(UiEvent::ToggleMaximizeWindow));
    ui.on_close_window(|| ui_post(UiEvent::CloseWindow));
    ui.on_refresh_import(|| ui_post(UiEvent::RefreshImport));
    ui.on_import_run(|bookmarks, history| ui_post(UiEvent::ImportRun { bookmarks, history }));
    ui.on_import_passwords_csv(|| ui_post(UiEvent::ImportPasswordsCsv));
    ui.on_import_opera(|what| ui_post(UiEvent::ImportOpera(what)));
    ui.on_password_search(|q| ui_post(UiEvent::PasswordSearch(q.into())));
    ui.on_toggle_password(|id| ui_post(UiEvent::TogglePassword(id.max(0) as usize)));
    ui.on_copy_password(|id| ui_post(UiEvent::CopyPassword(id.max(0) as usize)));
}

/// An event as the log shows it: in full, or only its name when its fields are typed text or
/// URLs that should not be written down.
pub(super) fn describe(event: &impl std::fmt::Debug, full: bool) -> String {
    let text = format!("{event:?}");
    if full {
        text.chars().take(300).collect()
    } else {
        text[..text.find([' ', '(', '{']).unwrap_or(text.len())].to_string()
    }
}

impl App {
    pub(super) fn log_ui_event(&self, event: &UiEvent) {
        if !logging::enabled(Level::Debug) {
            return;
        }
        // What the user typed or which page they asked for: only at trace, never in private.
        let personal = matches!(
            event,
            UiEvent::Navigate(_)
                | UiEvent::OpenUrl(_)
                | UiEvent::OpenUrlNewTab(_)
                | UiEvent::AddressEdited(_)
                | UiEvent::HistorySearch(_)
                | UiEvent::PasswordSearch(_)
                | UiEvent::RemoveHistory(_)
                | UiEvent::SaveBookmark { .. }
                | UiEvent::OpenUrlFromOtherInstance(_)
        );
        let private = self.tabs.get(self.active).is_some_and(|t| t.private);
        let text = describe(event, !personal || (logging::enabled(Level::Trace) && !private));
        match event {
            // One per keystroke, one per resize step.
            UiEvent::AddressEdited(_) | UiEvent::GeometryChanged => trace!("ui {text}"),
            _ => debug!("ui {text}"),
        }
    }

    pub(super) fn handle_ui(&mut self, event: UiEvent) {
        self.log_ui_event(&event);
        match event {
            UiEvent::Command(s) => self.run_shortcut(s),
            UiEvent::SelectTab(i) => self.activate(i),
            UiEvent::MoveTab(from, to) => {
                self.move_tab(from, to);
                // The strip kept the dragged look until the rows were in their new order.
                self.ui.invoke_end_tab_drag();
            }
            UiEvent::CloseTab(i) => self.close_tab(i),
            UiEvent::TabContextMenu(i) => self.tab_context_menu(i),
            UiEvent::ToggleMute(i) => self.toggle_mute(i),
            UiEvent::MainMenu(x, y) => self.main_menu(x, y),
            UiEvent::AddressMenu => self.address_menu(),
            UiEvent::SiteMenu(x, y) => self.ask_for_site_menu(x, y),
            UiEvent::OpenOverHttp => self.open_over_http(),
            UiEvent::LeaveHttpWarning => self.leave_http_warning(),
            UiEvent::CheckLeaks => self.check_leaks(true),
            UiEvent::Navigate(text) => {
                if let Some(url) = url_input::to_url(&text, &self.cfg.search_url) {
                    self.navigate_active(url);
                }
            }
            UiEvent::OpenUrl(url) => self.open_url(url),
            UiEvent::OpenUrlNewTab(url) => {
                let at = self.active + 1;
                self.insert_tab(at, url, String::new(), None);
                self.refresh_tabs();
                self.refresh_status();
            }
            UiEvent::SwitchToTab(id) => {
                if let Some(idx) = self.index_of(id) {
                    self.activate(idx);
                }
            }
            UiEvent::Back => self.with_active_view(WebView::go_back),
            UiEvent::Forward => self.with_active_view(WebView::go_forward),
            UiEvent::Reload => self.reload_active(),
            UiEvent::Stop => self.with_active_view(WebView::stop),
            UiEvent::AddressEdited(text) => self.on_address_edited(text),
            UiEvent::AddressFocus(focused) => {
                self.address_focused = focused;
                // No SetFocus here: clicks on the bar already take focus (win.rs), and when the
                // window is re-activated Slint re-focuses the bar on its own, so taking focus
                // here stole a click that had just landed in the page.
                if !focused && self.suggestions_open {
                    self.set_suggestions_open(false);
                }
            }
            UiEvent::CloseSuggestions => {
                self.address_edited = false;
                self.set_suggestions_open(false);
                self.sync_address();
                if self.page() == Page::Web {
                    self.with_active_view(WebView::focus);
                }
            }
            UiEvent::ShowPage(page) => self.show_page(page),
            UiEvent::RemoveBookmark(i) => {
                self.bookmarks.remove(i);
                self.bookmarks.save_if_dirty();
                self.refresh_bookmarks();
                self.refresh_toolbar();
            }
            UiEvent::SaveBookmark { index, title, url, folder } => {
                self.bookmarks.update(index, &title, &url, &folder);
                self.bookmarks.save_if_dirty();
                self.refresh_bookmarks();
                self.refresh_toolbar();
            }
            UiEvent::BookmarkMenu(i) => self.bookmark_menu(i),
            UiEvent::BookmarkFolderMenu(path, x, y) => self.bookmark_folder_menu(&path, x, y),
            UiEvent::BookmarkOverflowMenu(first, x, y) => self.bookmark_overflow_menu(first, x, y),
            UiEvent::BookmarkFolderContextMenu(path) => self.bookmark_folder_context_menu(&path),
            UiEvent::MoveBarItem(from, to) => self.move_bar_item(from, to),
            UiEvent::BookmarkEditor(action) => self.on_bookmark_editor(action),
            UiEvent::HistorySearch(q) => {
                self.history_query = q;
                self.refresh_history();
            }
            UiEvent::RemoveHistory(url) => {
                self.history.remove_url(&url);
                self.refresh_history();
                self.refresh_top_sites();
            }
            UiEvent::ClearHistory => {
                self.history.clear();
                self.history.save_if_dirty();
                self.refresh_history();
                self.refresh_top_sites();
            }
            UiEvent::InstallExtension(url) => self.install_from_store(&url),
            UiEvent::ToggleExtension(id, enabled) => self.change_extension(id, ExtensionChange::Enable(enabled)),
            UiEvent::RemoveExtension(id) => self.change_extension(id, ExtensionChange::Remove),
            UiEvent::OpenExtensionsFolder => win::shell_open(&self.paths.extensions_dir()),
            UiEvent::ReloadExtensions => self.sync_extensions(true),
            UiEvent::OpenDataFolder => win::shell_open(&self.paths.root),
            UiEvent::OpenLogFile => self.open_in_notepad(&self.paths.log()),
            UiEvent::EditBlocklist => self.open_in_notepad(&self.paths.blocklist()),
            UiEvent::MakeDefaultBrowser => {
                let result = std::env::current_exe()
                    .map_err(|e| e.to_string())
                    .and_then(|exe| platform::make_default_browser(&exe));
                match result {
                    Ok(()) => log!("registered as a browser; opened Windows' Default apps"),
                    Err(e) => {
                        log!("cannot register as a browser: {e}");
                        self.set_status(tr!("cannot_register_bbrowser_as_browser"));
                    }
                }
            }
            UiEvent::SaveSettings(s) => self.save_settings(s),
            UiEvent::SetSwitch(key, on) => self.set_switch(&key, on),
            UiEvent::RestartToUpdate => {
                self.restart = true;
                self.quit("restarting to install the downloaded update");
            }
            UiEvent::CheckUpdate => self.check_for_update(),
            UiEvent::OpenRelease => self.open_release_page(),
            UiEvent::OpenAnimeNews => self.open_anime_news(),
            UiEvent::DismissNotice => {
                self.dismiss_anime_news();
                self.ui.set_notice(SharedString::new());
                self.ui.set_update_ready(false);
                self.ui.set_notice_by_hand(false);
            }
            UiEvent::GeometryChanged => {
                // Minimizing and restoring change the size too, and need not wait for the next tick.
                self.sync_minimized();
                self.layout_views();
            }
            UiEvent::ToggleDevtools => self.toggle_devtools(),
            UiEvent::DockDevtools(side) => self.set_devtools_side(devtools_dock(side)),
            UiEvent::MinimizeWindow => self.ui.window().set_minimized(true),
            UiEvent::ToggleMaximizeWindow => {
                let maximized = !self.ui.window().is_maximized();
                self.ui.window().set_maximized(maximized);
                self.ui.set_window_maximized(maximized);
            }
            UiEvent::CloseWindow => self.close_window(),
            UiEvent::RefreshImport => self.refresh_import(),
            UiEvent::ImportRun { bookmarks, history } => self.run_import(bookmarks, history),
            UiEvent::ImportPasswordsCsv => self.import_passwords_csv(),
            UiEvent::ImportOpera(what) => self.import_opera(what),
            UiEvent::PasswordSearch(q) => {
                self.password_query = q;
                self.refresh_passwords();
            }
            UiEvent::TogglePassword(id) if self.shows_password(id) => self.toggle_password(id),
            UiEvent::TogglePassword(id) => self.after_hello(hello::Guarded::ShowPassword(id)),
            UiEvent::CopyPassword(id) => self.after_hello(hello::Guarded::CopyPassword(id)),
            UiEvent::OpenUrlFromOtherInstance(url) => {
                // A link clicked in another app: the window comes up front, like Chrome's.
                self.show_window();
                if let Some(hwnd) = self.hwnd {
                    // Users start LiteBrowser again when they cannot find its window, so this is
                    // where a "vanished" window shows what state it was really in.
                    let before = win::window_state(hwnd);
                    let foreground = win::bring_to_front(hwnd);
                    win::focus_main_window(hwnd);
                    log!(
                        "another launch{}: window was {before}; foreground {}; now {}",
                        if url.is_empty() { String::new() } else { " opened a URL".into() },
                        if foreground { "granted" } else { "refused" },
                        win::window_state(hwnd)
                    );
                }
                if let Some(url) = url_input::to_url(&url, &self.cfg.search_url) {
                    let at = self.active + 1;
                    let idx = self.insert_tab(at, url, String::new(), None);
                    self.activate(idx);
                }
            }
        }
    }

    pub(super) fn run_shortcut(&mut self, shortcut: Shortcut) {
        let count = self.tabs.len();
        match shortcut {
            Shortcut::NewTab => {
                let idx = self.insert_tab(count, String::new(), String::new(), None);
                self.activate(idx);
            }
            Shortcut::NewPrivateTab => {
                let idx = self.insert_tab(count, String::new(), String::new(), None);
                self.tabs[idx].private = true;
                self.activate(idx);
                self.set_status(tr!("private_tab_no_cookies_history"));
            }
            Shortcut::CloseTab => self.close_tab(self.active),
            Shortcut::ReopenClosedTab => {
                if let Some(t) = self.closed.pop() {
                    let idx = self.insert_tab(self.active + 1, t.url, t.title, None);
                    self.tabs[idx].pinned = t.pinned;
                    self.tabs[idx].kept = t.kept;
                    self.activate(idx);
                }
            }
            Shortcut::NextTab => self.activate((self.active + 1) % count),
            Shortcut::PrevTab => self.activate((self.active + count - 1) % count),
            Shortcut::SelectTab(i) => {
                if i < count {
                    self.activate(i);
                }
            }
            Shortcut::LastTab => self.activate(count - 1),
            Shortcut::FocusAddress => self.focus_address(),
            Shortcut::ToggleBookmark => {
                let tab = &self.tabs[self.active];
                if storage::is_recordable(&tab.url) {
                    let added = self.bookmarks.toggle(&tab.url.clone(), &tab.title.clone());
                    self.bookmarks.save_if_dirty();
                    self.set_status(if added { tr!("added_bookmarks") } else { tr!("removed_from_bookmarks") });
                    self.refresh_bookmarks();
                    self.refresh_toolbar();
                }
            }
            Shortcut::ShowBookmarks => self.show_page(Page::Bookmarks),
            Shortcut::ShowHistory => self.show_page(Page::History),
            Shortcut::ShowDownloads => {
                self.ui.set_download_done(false);
                let opened = self.tabs[self.active].view.as_ref().is_some_and(WebView::open_downloads);
                if !opened {
                    // WebView2's list lives inside a page; without one, the folder is the next best.
                    match self.last_download.as_deref().and_then(Path::parent) {
                        Some(dir) => {
                            win::shell_open(dir);
                            self.set_status(tr!("tab_cannot_show_downloads_their"));
                        }
                        None => self.set_status(tr!("open_web_page_show_downloads")),
                    }
                }
            }
            Shortcut::Reload => self.reload_active(),
            Shortcut::ToggleFullScreen => {
                self.user_fullscreen = !self.user_fullscreen;
                self.apply_fullscreen();
            }
            Shortcut::ExitFullScreen => {
                if self.user_fullscreen {
                    self.user_fullscreen = false;
                    self.apply_fullscreen();
                }
            }
            Shortcut::ToggleDevtools => self.toggle_devtools(),
            Shortcut::TogglePip => self.toggle_pip(),
            Shortcut::ResetZoom => self.set_site_zoom(self.active, 1.0),
        }
    }

    pub(super) fn reload_active(&mut self) {
        match self.page() {
            Page::Web => {
                let tab = &self.tabs[self.active];
                if tab.http_warning.is_some() {
                    self.load(self.active, tab.url.clone());
                    self.layout_views();
                } else if tab.view.is_some() {
                    self.with_active_view(WebView::reload);
                } else if !tab.url.is_empty() {
                    self.ensure_view(self.active);
                }
            }
            Page::History => self.refresh_history(),
            Page::Extensions => self.request_extension_list(),
            Page::Passwords => self.load_passwords(),
            _ => {}
        }
    }

    pub(super) fn with_active_view(&self, f: impl FnOnce(&WebView)) {
        if let Some(view) = self.tabs.get(self.active).and_then(|t| t.view.as_ref()) {
            f(view);
        }
    }

    pub(super) fn open_in_notepad(&self, path: &Path) {
        // Windows 11 has no app for .log (it asks with "Open With"), and .txt may belong to an
        // app that cannot save; Notepad reads and writes both. Where Notepad was removed, the
        // folder still lets the user pick the file up.
        if std::process::Command::new("notepad.exe").arg(path).spawn().is_err() {
            win::shell_open(&self.paths.root);
        }
    }
}
