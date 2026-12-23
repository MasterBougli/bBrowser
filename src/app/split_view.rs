//! Two pages side by side. The pair stays together: showing either of its tabs shows both.

use super::*;

/// Half the width of the strip between the pages, and the height of the line over the active one.
const GAP: f32 = 3.0;
const LINE: f32 = 2.0;

pub(super) struct Split {
    left: TabId,
    right: TabId,
}

impl App {
    /// Shows this tab beside the active one, or, if the two are already together, on its own again.
    pub(super) fn toggle_split_with(&mut self, idx: usize) {
        let (Some(other), Some(active)) = (self.tabs.get(idx).map(|t| t.id), self.tabs.get(self.active).map(|t| t.id)) else { return };
        if self.splits_with(other) {
            return self.end_split();
        }
        if other == active || !self.can_split(idx) || !self.can_split(self.active) {
            return self.set_status(tr!("split_needs_two_pages"));
        }
        self.split = Some(Split { left: active, right: other });
        self.show_split();
    }

    /// From the menu: beside the page seen last, if there is one.
    pub(super) fn toggle_split(&mut self) {
        if self.companion().is_some() {
            return self.end_split();
        }
        let last = (0..self.tabs.len()).filter(|&i| i != self.active && self.can_split(i)).max_by_key(|&i| self.tabs[i].last_active_ms);
        match last {
            Some(idx) => self.toggle_split_with(idx),
            None => self.set_status(tr!("split_needs_two_pages")),
        }
    }

    fn can_split(&self, idx: usize) -> bool {
        self.tabs.get(idx).is_some_and(|t| page_of(&t.url) == Page::Web)
    }

    fn end_split(&mut self) {
        self.split = None;
        self.layout_views();
        self.refresh_all();
        self.apply_policy(None);
    }

    pub(super) fn splits_with(&self, id: TabId) -> bool {
        self.split.as_ref().is_some_and(|s| s.left == id || s.right == id)
    }

    /// The tab whose page is shown beside the active one.
    pub(super) fn companion(&self) -> Option<usize> {
        let split = self.split.as_ref()?;
        let active = self.tabs.get(self.active)?;
        let other = match active.id {
            id if id == split.left => split.right,
            id if id == split.right => split.left,
            _ => return None,
        };
        let idx = self.index_of(other)?;
        let usual = [active, &self.tabs[idx]].iter().all(|t| t.http_warning.is_none() && self.lent_to(t.id).is_none());
        (usual && self.can_split(self.active) && self.can_split(idx)).then_some(idx)
    }

    /// Wakes the page beside the active one: it is seen too.
    pub(super) fn show_split(&mut self) {
        let Some(idx) = self.companion() else { return self.layout_views() };
        let now = self.now_ms();
        let tab = &mut self.tabs[idx];
        tab.last_active_ms = now;
        if let Some(view) = &tab.view {
            if tab.suspended {
                view.resume();
                tab.suspended = false;
            }
            view.set_low_memory(false);
        }
        self.ensure_view(idx);
        self.layout_views();
        self.refresh_tabs();
    }

    /// Where the active page and the one beside it go.
    pub(super) fn split_bounds(&self) -> (RECT, Option<(usize, RECT)>) {
        let all = self.web_view_bounds();
        let companion = self.companion().filter(|_| !self.ui.get_fullscreen());
        let active_left = companion.is_some() && self.split.as_ref().is_some_and(|s| self.tabs[self.active].id == s.left);
        self.ui.set_split_shown(companion.is_some());
        self.ui.set_split_active_left(active_left);
        let Some(idx) = companion else { return (all, None) };
        let scale = self.ui.window().scale_factor();
        let middle = all.left + ((all.right - all.left) as f32 * self.ui.get_split_fraction()).round() as i32;
        let (gap, top) = ((GAP * scale).round() as i32, all.top + (LINE * scale).round() as i32);
        let left = RECT { right: middle - gap, top, ..all };
        let right = RECT { left: middle + gap, top, ..all };
        if active_left {
            (left, Some((idx, right)))
        } else {
            (right, Some((idx, left)))
        }
    }

    /// A page took the keyboard: if it is the one beside the active one, its tab becomes the active one.
    pub(super) fn on_page_focused(&mut self, idx: usize) {
        if self.companion() == Some(idx) {
            self.activate(idx);
        }
    }

    /// A tab that is gone takes the pair with it. Called when tabs close.
    pub(super) fn forget_split_of(&mut self, id: TabId) {
        if self.splits_with(id) {
            self.split = None;
        }
    }
}
