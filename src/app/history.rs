//! The history page.

use super::*;

impl App {
    pub(super) fn refresh_history(&mut self) {
        let now = storage::now_secs();
        let entries: Vec<(String, String, u64)> = if self.history_query.trim().is_empty() {
            self.history.items().iter().take(300).map(|h| (h.url.clone(), h.title.clone(), h.last_visit)).collect()
        } else {
            self.history.search(&self.history_query, 300).iter().map(|h| (h.url.clone(), h.title.clone(), h.last_visit)).collect()
        };
        let items: Vec<LinkData> = entries
            .into_iter()
            .map(|(url, title, last_visit)| LinkData {
                title: if title.is_empty() { url.clone().into() } else { title.into() },
                detail: storage::relative_time(last_visit, now).into(),
                favicon: self.favicons.get(&url).unwrap_or_default(),
                url: url.into(),
            })
            .collect();
        self.models.history.set_vec(items);
    }
}
