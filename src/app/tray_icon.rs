//! Staying open near the clock once the window is closed, and the notifications.

use super::*;
use crate::tray::{self, TrayEvent};

impl App {
    /// Puts the icon near the clock, or takes it away, as the settings say.
    pub(super) fn sync_tray(&self) {
        if self.cfg.tray_icon {
            tray::show(|event| post(Event::Tray(event)));
        } else {
            tray::hide();
        }
    }

    pub(super) fn on_tray(&mut self, event: TrayEvent) {
        match event {
            TrayEvent::Open => self.show_window(),
            TrayEvent::Menu => self.tray_menu(),
            TrayEvent::NotificationClicked => {
                self.show_window();
                match self.notified.take() {
                    // Its folder, not the file: a click must not start a program.
                    Some(Notified::Download(file)) => {
                        if let Some(folder) = file.parent() {
                            win::shell_open(folder);
                        }
                    }
                    Some(Notified::Animes) => self.open_anime_news(),
                    Some(Notified::Release) => self.open_release_page(),
                    None => {}
                }
            }
        }
    }

    fn tray_menu(&mut self) {
        let (Some(tray), Some(hwnd)) = (tray::window(), self.hwnd) else { return };
        let menu = [
            MenuItem::entry(1, tr!("open_bbrowser")),
            MenuItem::entry(2, tr!("new_tab")),
            MenuItem::entry(3, tr!("new_private_tab")),
            MenuItem::Separator,
            MenuItem::entry(4, tr!("quit")),
        ];
        platform::set_menu_owner(tray);
        let chosen = platform::popup_menu(&menu);
        platform::set_menu_owner(hwnd);
        match chosen {
            1 => self.show_window(),
            2 | 3 => {
                self.show_window();
                self.run_shortcut(if chosen == 2 { Shortcut::NewTab } else { Shortcut::NewPrivateTab });
            }
            4 => self.quit("quit from the icon near the clock"),
            _ => {}
        }
    }

    /// The window's close button: quits, or leaves only the icon near the clock.
    pub(super) fn close_window(&mut self) {
        let Some(hwnd) = self.hwnd.filter(|_| self.cfg.tray_icon && self.cfg.close_to_tray) else {
            self.quit("the window's close button");
            return;
        };
        self.save_all();
        win::set_shown(hwnd, false);
        self.in_tray = true;
        self.layout_views();
        self.release_hidden_tabs();
        log!("window closed; still running near the clock");
    }

    /// With no window there is nothing to keep pages for, except those that play something, hold
    /// text not sent yet, are downloading, or are to be left running.
    fn release_hidden_tabs(&mut self) {
        if !self.downloads_running.is_empty() {
            return;
        }
        for idx in 0..self.tabs.len() {
            let tab = &self.tabs[idx];
            if tab.kept || tab.private || tab.unsaved || (tab.audible && !tab.muted) || self.holds_pip(tab.id) {
                continue;
            }
            self.tabs[idx].drop_view();
        }
        self.refresh_tabs();
    }

    pub(super) fn show_window(&mut self) {
        let Some(hwnd) = self.hwnd else { return };
        if self.in_tray {
            self.in_tray = false;
            win::set_shown(hwnd, true);
            self.activate(self.active);
            self.ui.window().request_redraw();
            win::repaint_all(hwnd);
        }
        win::bring_to_front(hwnd);
    }

    /// Tells about something that ended while the user was looking elsewhere.
    pub(super) fn notify(&self, title: &str, text: &str) {
        if self.cfg.notifications && self.hwnd.is_some_and(|hwnd| self.in_tray || !win::is_foreground(hwnd)) {
            tray::notify(title, text);
        }
    }
}
