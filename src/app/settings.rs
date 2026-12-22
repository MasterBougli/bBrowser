//! The settings page.

use super::*;

impl App {
    pub(super) fn settings_data(&self) -> SettingsData {
        SettingsData {
            max_live_tabs: self.cfg.max_live_tabs as i32,
            suspend_after_secs: self.cfg.suspend_after_secs as i32,
            discard_after_mins: self.cfg.discard_after_mins as i32,
            memory_budget_mb: self.cfg.memory_budget_mb as i32,
            adblock: self.cfg.adblock,
            disable_gpu: self.cfg.disable_gpu,
            restore_session: self.cfg.restore_session,
            show_bookmarks_bar: self.cfg.show_bookmarks_bar,
            search_url: self.cfg.search_url.clone().into(),
            docked_devtools: self.cfg.docked_devtools,
            devtools_dock: dock_side(self.cfg.devtools_dock),
            auto_update: self.cfg.auto_update,
            mcp_enabled: self.cfg.mcp_enabled,
            mcp_host: self.cfg.mcp_host.clone().into(),
            mcp_port: self.cfg.mcp_port as i32,
            dark_mode: self.cfg.dark_mode,
            log_level: Level::from_name(&self.cfg.log_level) as i32,
            language: self.cfg.language.clone().into(),
        }
    }

    pub(super) fn refresh_youtube(&self) {
        let switches = self.cfg.youtube.switches().into_iter();
        self.ui.set_youtube_switches(ModelRc::new(VecModel::from_iter(
            switches.map(|(key, label, on)| SwitchData { key: key.into(), label: label.into(), on }),
        )));
    }

    /// What is hidden changes at once in the pages already open; the rest applies as they reload.
    pub(super) fn set_youtube(&mut self, key: &str, on: bool) {
        self.cfg.youtube.set(key, on);
        if self.cfg.save(&self.paths.config()).is_err() {
            self.set_status(tr!("cannot_save_settings"));
        }
        let script = self.cfg.youtube.update_script();
        for tab in self.tabs.iter().filter(|t| t.site().ends_with("youtube.com")) {
            if let Some(view) = &tab.view {
                view.execute_script(&script, |_| {});
            }
        }
        self.refresh_youtube();
    }

    /// Shows everything again in the language that was just chosen.
    fn change_language(&mut self) {
        i18n::select(&self.cfg.language, &platform::ui_language());
        set_texts(&self.ui.global::<T>(), i18n::text);
        if let Some(editor) = &self.bookmark_editor {
            set_texts(&editor.global::<T>(), i18n::text);
        }
        for tab in &mut self.tabs {
            if let Some((_, _, title)) = INTERNAL_PAGES.iter().find(|p| p.1 == tab.url) {
                tab.title = title().to_string();
            }
        }
        self.refresh_youtube();
        self.refresh_all();
    }

    pub(super) fn save_settings(&mut self, s: SettingsData) {
        let old = self.cfg.clone();
        self.cfg = Config {
            max_live_tabs: s.max_live_tabs.max(1) as usize,
            suspend_after_secs: s.suspend_after_secs.max(0) as u64,
            discard_after_mins: s.discard_after_mins.max(0) as u64,
            memory_budget_mb: s.memory_budget_mb.max(0) as u64,
            adblock: s.adblock,
            disable_gpu: s.disable_gpu,
            restore_session: s.restore_session,
            show_bookmarks_bar: s.show_bookmarks_bar,
            search_url: s.search_url.to_string(),
            devtools_dock: devtools_dock(s.devtools_dock),
            auto_update: s.auto_update,
            mcp_enabled: s.mcp_enabled,
            mcp_host: s.mcp_host.to_string(),
            mcp_port: s.mcp_port.clamp(0, u16::MAX as i32) as u16,
            dark_mode: s.dark_mode,
            log_level: match s.log_level {
                1 => Level::Debug,
                2 => Level::Trace,
                _ => Level::Info,
            }
            .name()
            .into(),
            language: s.language.to_string(),
            ..old.clone()
        }
        .sanitized();
        let saved = self.cfg.save(&self.paths.config());
        if old.language != self.cfg.language {
            self.change_language();
        }
        self.ui.set_settings(self.settings_data());
        self.ui.set_search_hint(url_input::search_hint(&self.cfg.search_url).into());
        if old.log_level != self.cfg.log_level {
            let was_debug = logging::enabled(Level::Debug);
            logging::set_level(Level::from_name(&self.cfg.log_level));
            log!("log level is now {}", self.cfg.log_level);
            let debug = logging::enabled(Level::Debug);
            if debug != was_debug {
                for view in self.tabs.iter().filter(|t| !t.private).filter_map(|t| t.view.as_ref()) {
                    view.set_page_log(debug);
                }
            }
        }
        self.layout_views();
        if old.dark_mode != self.cfg.dark_mode {
            for view in self.tabs.iter().filter_map(|t| t.view.as_ref()) {
                view.set_dark(self.cfg.dark_mode);
            }
            platform::set_dark_menus(self.dark_ui());
        }
        let needs_restart = old.disable_gpu != self.cfg.disable_gpu
            || old.adblock != self.cfg.adblock
            || old.mcp_enabled != self.cfg.mcp_enabled
            || old.mcp_host != self.cfg.mcp_host
            || old.mcp_port != self.cfg.mcp_port;
        self.set_status(match (saved.is_ok(), needs_restart) {
            (false, _) => tr!("cannot_save_settings"),
            (true, true) => tr!("settings_saved_gpu_ad_blocking"),
            (true, false) => tr!("settings_saved"),
        });
        self.apply_policy(None);
    }
}
