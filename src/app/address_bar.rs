//! The address bar and its suggestions, and the internal pages.

use super::*;

impl App {
    pub(super) fn focus_address(&mut self) {
        if let Some(hwnd) = self.hwnd {
            win::focus_main_window(hwnd);
        }
        self.ui.invoke_focus_address();
    }

    pub(super) fn on_address_edited(&mut self, text: String) {
        self.address_edited = true;
        if text.trim().is_empty() {
            self.set_suggestions_open(false);
            return;
        }
        // Private tabs stay out, as in Chrome, where they live in a window of their own.
        let open: Vec<(TabId, &str, &str)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, t)| *i != self.active && !t.private && !t.url.is_empty())
            .map(|(_, t)| (t.id, t.title.as_str(), t.url.as_str()))
            .collect();
        let items: Vec<SuggestionData> =
            storage::suggestions(&text, &open, &self.bookmarks, &self.history, &self.cfg.search_url, 8)
                .into_iter()
                .map(|s| SuggestionData {
                    title: s.title.into(),
                    url: s.url.into(),
                    kind: match s.kind {
                        SuggestionKind::Search => "search",
                        SuggestionKind::Url => "url",
                        SuggestionKind::Bookmark => "bookmark",
                        SuggestionKind::History => "history",
                        SuggestionKind::Tab(_) => "tab",
                    }
                    .into(),
                    tab_id: if let SuggestionKind::Tab(id) = s.kind { id as i32 } else { -1 },
                })
                .collect();
        self.models.suggestions.set_vec(items);
        self.ui.set_selected_suggestion(-1);
        self.set_suggestions_open(true);
    }

    pub(super) fn set_suggestions_open(&mut self, open: bool) {
        if self.suggestions_open != open {
            self.suggestions_open = open;
            self.ui.set_suggestions_open(open);
            self.layout_views();
        }
    }

    pub(super) fn sync_address(&mut self) {
        if self.address_focused && self.address_edited {
            return; // don't overwrite what the user is typing
        }
        self.address_edited = false;
        let url = self.tabs.get(self.active).map(|t| t.url.clone()).unwrap_or_default();
        let kind = if url.starts_with("https://") {
            "secure"
        } else if url.starts_with("http://") {
            "insecure"
        } else {
            ""
        };
        self.ui.set_site_kind(kind.into());
        self.ui.set_display_address(url_input::display(&url).into());
        self.ui.set_page_url(url.clone().into());
        self.ui.set_address(url.into());
    }

    /// Switches to the internal page's tab, opening one if there is none. A blank new tab is left
    /// as it is: the user opened it for something else.
    pub(super) fn show_page(&mut self, page: Page) {
        let Some(&(_, url, _)) = INTERNAL_PAGES.iter().find(|p| p.0 == page) else { return };
        let idx = match self.tabs.iter().position(|t| t.url == url) {
            Some(idx) => idx,
            None => {
                let idx = self.push_tab(String::new(), String::new());
                self.load(idx, url.to_string());
                idx
            }
        };
        self.activate(idx);
    }
}
