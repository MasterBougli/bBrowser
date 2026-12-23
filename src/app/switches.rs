//! The settings that are plain switches, by group. To add one, give it a line in `switch_groups` and
//! in `set_switch`; the settings page follows.

use super::*;

/// A switch: its name in `set_switch`, its label, and whether it is on.
type Switch = (String, &'static str, bool);

impl App {
    fn switch_groups(&self) -> Vec<(&'static str, Vec<Switch>)> {
        let youtube = self.cfg.youtube.switches().into_iter();
        vec![
            (
                tr!("window_and_notifications"),
                vec![
                    ("tray".into(), tr!("setting_tray_icon"), self.cfg.tray_icon),
                    ("close-to-tray".into(), tr!("setting_close_to_tray"), self.cfg.close_to_tray),
                    ("notifications".into(), tr!("setting_notifications"), self.cfg.notifications),
                    ("watch-animes".into(), tr!("setting_watch_animes"), self.cfg.watch_animes),
                ],
            ),
            (
                tr!("security_settings"),
                vec![
                    ("https-first".into(), tr!("setting_https_first"), self.cfg.https_first),
                    ("clean-links".into(), tr!("setting_clean_links"), self.cfg.clean_links),
                    ("refuse-notifications".into(), tr!("setting_refuse_notifications"), self.cfg.refuse_notifications),
                    ("hello".into(), tr!("setting_hello"), self.cfg.hello),
                    ("watch-leaks".into(), tr!("setting_watch_leaks"), self.cfg.watch_leaks),
                ],
            ),
            (tr!("page_look_settings"), vec![("force-dark".into(), tr!("setting_force_dark"), self.cfg.force_dark)]),
            (tr!("memory_settings"), vec![("save-memory".into(), tr!("setting_save_memory"), self.cfg.save_memory)]),
            (tr!("pip_settings"), vec![
                ("pip-full".into(), tr!("setting_pip_full"), self.cfg.pip_full),
                ("pip-lower-quality".into(), tr!("setting_pip_lower_quality"), self.cfg.pip_lower_quality),
            ]),
            ("YouTube", youtube.map(|(key, label, on)| (format!("youtube.{key}"), label, on)).collect()),
        ]
    }

    pub(super) fn set_switch(&mut self, key: &str, on: bool) {
        match key {
            // Closing to an icon that is not there would leave no way back.
            "tray" => {
                self.cfg.tray_icon = on;
                self.cfg.close_to_tray &= on;
            }
            "close-to-tray" => {
                self.cfg.close_to_tray = on;
                self.cfg.tray_icon |= on;
            }
            "notifications" => {
                self.cfg.notifications = on;
                self.cfg.tray_icon |= on;
                if on && !platform::notifications_allowed() {
                    self.set_status(tr!("windows_blocks_notifications"));
                }
            }
            "pip-full" => self.cfg.pip_full = on,
            "pip-lower-quality" => self.cfg.pip_lower_quality = on,
            "https-first" => self.cfg.https_first = on,
            "clean-links" => self.cfg.clean_links = on,
            "refuse-notifications" => self.cfg.refuse_notifications = on,
            "hello" if !on => return self.after_hello(hello::Guarded::StopAsking),
            "hello" => self.cfg.hello = true,
            "watch-animes" => self.cfg.watch_animes = on,
            "watch-leaks" => self.cfg.watch_leaks = on,
            "force-dark" => {
                self.cfg.force_dark = on;
                self.darken_all();
            }
            "save-memory" => {
                self.cfg.save_memory = on;
                self.set_status(tr!("applies_after_restart"));
            }
            _ => {
                if let Some(part) = key.strip_prefix("youtube.") {
                    self.cfg.youtube.set(part, on);
                    self.update_youtube_pages();
                }
            }
        }
        self.save_switches();
    }

    pub(super) fn save_switches(&mut self) {
        self.guard.follow(&self.cfg);
        if self.cfg.save(&self.paths.config()).is_err() {
            self.set_status(tr!("cannot_save_settings"));
        }
        self.sync_tray();
        self.refresh_switches();
    }

    /// What is hidden changes at once in the pages already open; the rest applies as they reload.
    fn update_youtube_pages(&self) {
        let script = self.cfg.youtube.update_script();
        for tab in self.tabs.iter().filter(|t| url_input::host_of(&t.url).is_some_and(|h| h.ends_with("youtube.com"))) {
            if let Some(view) = &tab.view {
                view.execute_script(&script, |_| {});
            }
        }
    }

    pub(super) fn refresh_switches(&self) {
        let groups = self.switch_groups().into_iter().map(|(title, switches)| SwitchGroupData {
            title: title.into(),
            switches: ModelRc::new(VecModel::from_iter(
                switches.into_iter().map(|(key, label, on)| SwitchData { key: key.into(), label: label.into(), on }),
            )),
        });
        self.ui.set_switch_groups(ModelRc::new(VecModel::from_iter(groups)));
    }
}
