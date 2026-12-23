//! The main menu and the address bar's edit menu.

use super::*;

impl App {
    /// Chrome's ⋮ menu, hung from the button's bottom-right corner.
    pub(super) fn main_menu(&mut self, x: f32, y: f32) {
        let bar = self.cfg.show_bookmarks_bar;
        let menu = vec![
            MenuItem::entry(1, tr!("new_tab_menu")),
            MenuItem::entry(2, tr!("new_private_tab_menu")),
            MenuItem::Separator,
            MenuItem::entry(3, tr!("history_menu")),
            MenuItem::entry(4, tr!("downloads_menu")),
            MenuItem::entry(5, tr!("bookmarks_menu")),
            MenuItem::Entry { id: 6, label: tr!("show_bookmarks_bar").into(), checked: bar, enabled: true, icon: None },
            if self.closed.is_empty() {
                MenuItem::disabled(tr!("reopen_closed_tab_menu"))
            } else {
                MenuItem::entry(7, tr!("reopen_closed_tab_menu"))
            },
            MenuItem::Separator,
            MenuItem::entry(15, tr!("picture_picture_video_menu")),
            MenuItem::entry(16, if self.companion().is_some() { tr!("end_split") } else { tr!("split_menu") }),
            MenuItem::entry(17, tr!("hide_element_menu")),
            MenuItem::entry(8, tr!("full_screen_menu")),
            MenuItem::entry(9, tr!("developer_tools_menu")),
            MenuItem::Separator,
            MenuItem::entry(14, tr!("passwords")),
            MenuItem::entry(10, "Extensions"),
            MenuItem::entry(11, tr!("import_from_opera_gx_or")),
            MenuItem::entry(12, tr!("settings")),
            MenuItem::Separator,
            MenuItem::entry(13, tr!("quit")),
        ];
        let scale = self.ui.window().scale_factor();
        match platform::popup_menu_below(&menu, (x * scale).round() as i32, (y * scale).round() as i32, true) {
            1 => self.run_shortcut(Shortcut::NewTab),
            2 => self.run_shortcut(Shortcut::NewPrivateTab),
            3 => self.run_shortcut(Shortcut::ShowHistory),
            4 => self.run_shortcut(Shortcut::ShowDownloads),
            5 => self.run_shortcut(Shortcut::ShowBookmarks),
            6 => {
                let mut s = self.settings_data();
                s.show_bookmarks_bar = !bar;
                self.save_settings(s);
            }
            7 => self.run_shortcut(Shortcut::ReopenClosedTab),
            8 => self.run_shortcut(Shortcut::ToggleFullScreen),
            9 => self.run_shortcut(Shortcut::ToggleDevtools),
            10 => self.show_page(Page::Extensions),
            11 => self.show_page(Page::Import),
            12 => self.show_page(Page::Settings),
            13 => self.quit("Quitter in the menu"),
            14 => self.show_page(Page::Passwords),
            15 => self.toggle_pip(),
            16 => self.toggle_split(),
            17 => self.pick_element(),
            _ => {}
        }
    }

    /// The omnibox's edit menu, native so it is not hidden under the WebView like a Slint popup.
    pub(super) fn address_menu(&mut self) {
        let menu = vec![
            MenuItem::entry(1, tr!("cancel")),
            MenuItem::Separator,
            MenuItem::entry(2, tr!("cut")),
            MenuItem::entry(3, tr!("copy")),
            MenuItem::entry(4, tr!("paste")),
            MenuItem::Separator,
            MenuItem::entry(5, tr!("select_all")),
        ];
        // A right click no longer takes the focus from the page (win.rs), and pasting into the
        // bar must leave the keyboard there.
        if let Some(hwnd) = self.hwnd {
            win::focus_main_window(hwnd);
        }
        let action = match platform::popup_menu(&menu) {
            1 => "undo",
            2 => "cut",
            3 => "copy",
            4 => "paste",
            5 => "select-all",
            _ => return,
        };
        self.ui.invoke_address_action(action.into());
    }
}
