//! The menu behind the icon left of the address: what this site may do, and how it is shown.

use super::*;
use crate::webview::SitePermission;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_KIND_CAMERA as CAMERA, COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ as CLIPBOARD,
    COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION as LOCATION, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE as MICROPHONE,
    COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS as NOTIFICATIONS,
};

const STRICT: u32 = 1;
const KEEP_COLORS: u32 = 2;
const PICK: u32 = 3;
const SHOW_HIDDEN: u32 = 4;
/// Then ten numbers for each permission.
const PERMISSIONS: u32 = 100;

fn checked(id: u32, label: &str, checked: bool) -> MenuItem {
    MenuItem::Entry { id, label: label.into(), checked, enabled: true, icon: None }
}

impl App {
    /// The icon was clicked: the menu opens once the engine has told what the site is allowed.
    pub(super) fn ask_for_site_menu(&mut self, x: f32, y: f32) {
        let tab = &self.tabs[self.active];
        let (id, origin) = (tab.id, url_input::origin_of(&tab.url));
        if let (Some(view), Some(origin), Page::Web) = (&tab.view, origin, self.page()) {
            view.permissions(&origin, move |permissions| post(Event::SiteMenu { tab: id, x, y, permissions }));
        }
    }

    pub(super) fn site_menu(&mut self, id: TabId, x: f32, y: f32, permissions: &[SitePermission]) {
        let tab = &self.tabs[self.active];
        let (Some(host), Some(origin), true) = (url_input::host_of(&tab.url), url_input::origin_of(&tab.url), tab.id == id) else {
            return;
        };
        let kinds = [
            (CAMERA.0, tr!("permission_camera")),
            (MICROPHONE.0, tr!("permission_microphone")),
            (LOCATION.0, tr!("permission_location")),
            (NOTIFICATIONS.0, tr!("permission_notifications")),
            (CLIPBOARD.0, tr!("permission_clipboard")),
        ];
        let states = [tr!("permission_ask"), tr!("permission_allow"), tr!("permission_refuse")];
        let state_of = |kind: i32| permissions.iter().find(|p| p.kind == kind).map_or(0, |p| p.state.clamp(0, 2) as usize);

        let site = self.sites.get(&host);
        let mut menu = vec![MenuItem::disabled(host.clone()), MenuItem::Separator];
        for (i, (kind, name)) in kinds.iter().enumerate() {
            let now = state_of(*kind);
            let items = (0..3).map(|s| checked(PERMISSIONS + 10 * i as u32 + s as u32, states[s], s == now)).collect();
            menu.push(MenuItem::Submenu { label: tr!("permission_state", name = name, state = states[now]), items, icon: None });
        }
        menu.push(MenuItem::Separator);
        // The rule goes by host, and is only for pages the engine can tell apart by it.
        if tab.url.starts_with("https://") && !tab.private {
            menu.push(checked(STRICT, tr!("site_strict"), site.strict));
        }
        if self.cfg.force_dark && !tab.private {
            menu.push(checked(KEEP_COLORS, tr!("site_keep_colors"), site.keep_colors));
        }
        menu.push(MenuItem::entry(PICK, tr!("hide_element_menu")));
        if !site.hidden.is_empty() {
            menu.push(MenuItem::entry(SHOW_HIDDEN, tr!("show_hidden_elements", count = site.hidden.len())));
        }

        let scale = self.ui.window().scale_factor();
        match platform::popup_menu_below(&menu, (x * scale).round() as i32, (y * scale).round() as i32, false) {
            0 => {}
            STRICT => self.toggle_strict_site(&host),
            KEEP_COLORS => self.toggle_site_colors(&host),
            PICK => self.pick_element(),
            SHOW_HIDDEN => self.show_hidden_elements(&host),
            chosen => {
                let (i, state) = ((chosen - PERMISSIONS) / 10, (chosen - PERMISSIONS) % 10);
                let kind = kinds[i as usize].0;
                self.with_active_view(|view| view.set_permission(&origin, SitePermission { kind, state: state as i32 }));
                self.set_status(tr!("permission_applies_on_reload"));
            }
        }
    }
}
