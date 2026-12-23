//! A tab's right-click menu.

use super::*;

impl App {
    pub(super) fn tab_context_menu(&mut self, idx: usize) {
        let Some(tab) = self.tabs.get(idx) else { return };
        let pinned = tab.pinned;
        let (id, releasable) = (tab.id, idx != self.active && tab.view.is_some() && !tab.creating && !tab.kept);
        // The size the measurement put on this tab, so the user can see what releasing it buys.
        let release = match (tab.bytes >> 20, tab.unsaved) {
            (0, false) => tr!("unload_tab").to_string(),
            (0, true) => tr!("unload_tab_unsent_text").to_string(),
            (mb, false) => tr!("unload_tab_mb", mb = mb),
            (mb, true) => tr!("unload_tab_mb_unsent_text", mb = mb),
        };
        let menu = vec![
            MenuItem::entry(1, if pinned { tr!("unpin_tab") } else { tr!("pin_tab") }),
            MenuItem::entry(2, tr!("duplicate_tab")),
            MenuItem::entry(13, if self.splits_with(id) { tr!("end_split") } else { tr!("split_with_tab") }),
            MenuItem::entry(10, tr!("new_private_tab")),
            MenuItem::entry(3, tr!("reload")),
            MenuItem::entry(12, if tab.muted { tr!("unmute_tab") } else { tr!("mute_tab") }),
            MenuItem::Entry {
                id: 14,
                label: tr!("keep_tab_running").into(),
                checked: tab.kept,
                enabled: page_of(&tab.url) == Page::Web,
                icon: None,
            },
            if releasable { MenuItem::entry(11, release) } else { MenuItem::disabled(release) },
            MenuItem::Separator,
            MenuItem::entry(4, tr!("move_left")),
            MenuItem::entry(5, tr!("move_right")),
            MenuItem::Separator,
            MenuItem::entry(6, tr!("close_tab")),
            if self.tabs.len() > 1 { MenuItem::entry(7, tr!("close_other_tabs")) } else { MenuItem::disabled(tr!("close_other_tabs")) },
            MenuItem::entry(8, tr!("close_tabs_right")),
            if self.closed.is_empty() { MenuItem::disabled(tr!("reopen_closed_tab")) } else { MenuItem::entry(9, tr!("reopen_closed_tab")) },
        ];
        match platform::popup_menu(&menu) {
            1 => self.toggle_pin(idx),
            2 => self.duplicate_tab(idx),
            3 => {
                if let Some(view) = self.tabs.get(idx).and_then(|t| t.view.as_ref()) {
                    view.reload();
                } else {
                    self.ensure_view(idx);
                }
            }
            4 => self.move_tab(idx, idx.wrapping_sub(1)),
            5 => self.move_tab(idx, idx + 1),
            6 => self.close_tab(idx),
            7 => self.close_other_tabs(idx),
            8 => self.close_tabs_to_right(idx),
            9 => self.run_shortcut(Shortcut::ReopenClosedTab),
            10 => self.run_shortcut(Shortcut::NewPrivateTab),
            11 => {
                self.discard(id);
                self.refresh_tabs();
                self.refresh_status();
            }
            12 => self.toggle_mute(idx),
            14 => self.toggle_kept(id),
            13 if idx == self.active => self.toggle_split(),
            13 => self.toggle_split_with(idx),
            _ => {}
        }
    }
}
