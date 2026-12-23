//! Telling about the new episodes of the animes started on Anime-Sama, and about new animes.

use super::*;
use crate::anime_sama::{self, Episode, Listing, State};

const EVERY_MS: u64 = 30 * 60 * 1000;
/// Left alone while bBrowser starts.
const FIRST_AFTER_MS: u64 = 20 * 1000;
/// The site brings the lists of a signed-in user a moment after its page has loaded.
const SETTLED_AFTER_MS: u64 = 4_000;
/// Episodes named in one message, and opened at once.
const NAMED: usize = 3;
const OPENED: usize = 8;

/// Where the watch over the site stands.
pub(super) struct AnimeWatch {
    state: State,
    due_ms: u64,
    checking: bool,
    /// When to read the profile again from the pages open on the site.
    read_ms: Option<u64>,
}

impl AnimeWatch {
    pub(super) fn load(paths: &Paths) -> Self {
        Self { state: State::load(&paths.anime_sama()), due_ms: 0, checking: false, read_ms: None }
    }
}

impl App {
    /// Called every tick: cheap when not due, and nothing at all for someone who does not use the site.
    pub(super) fn watch_animes_if_due(&mut self) {
        if !self.cfg.watch_animes {
            return;
        }
        let now = self.now_ms();
        self.show_anime_news();
        let due = self.animes.state.is_used() && !self.animes.checking && now >= self.animes.due_ms.max(FIRST_AFTER_MS);
        if due || self.animes.read_ms.take_if(|at| now >= *at).is_some() {
            for idx in 0..self.tabs.len() {
                self.read_anime_profile(idx);
            }
        }
        if due {
            self.animes.due_ms = now + EVERY_MS;
            self.animes.checking = true;
            let (host, hosts) = self.animes.state.addresses();
            std::thread::spawn(move || {
                let result = anime_sama::check(host, hosts);
                let _ = slint::invoke_from_event_loop(move || post(Event::AnimesChecked(result)));
            });
        }
    }

    /// A page of the site has loaded: its lists may have changed.
    pub(super) fn on_anime_page(&mut self, idx: usize) {
        if self.is_anime_page(idx) {
            self.read_anime_profile(idx);
            self.animes.read_ms = Some(self.now_ms() + SETTLED_AFTER_MS);
        }
    }

    fn is_anime_page(&self, idx: usize) -> bool {
        let tab = &self.tabs[idx];
        self.cfg.watch_animes && !tab.private && url_input::host_of(&tab.url).is_some_and(|host| self.animes.state.is_official(&host))
    }

    fn read_anime_profile(&self, idx: usize) {
        let Some(view) = self.tabs[idx].view.as_ref().filter(|_| self.is_anime_page(idx) && !self.tabs[idx].suspended) else { return };
        view.execute_script(anime_sama::READ_PROFILE, |answer| {
            if let Ok(json) = answer {
                post(Event::AnimeProfile(json));
            }
        });
    }

    pub(super) fn on_anime_profile(&mut self, json: &str) {
        if self.animes.state.take_profile(json) {
            log!("Anime-Sama: following {} animes", self.animes.state.followed());
            self.save_animes();
        }
    }

    pub(super) fn on_animes_checked(&mut self, result: Result<Listing, String>) {
        self.animes.checking = false;
        let news = match result {
            Ok(listing) => self.animes.state.take_listing(listing),
            Err(e) => return log!("Anime-Sama cannot be checked: {e}"),
        };
        log!("Anime-Sama checked on {}: {} new", self.animes.state.host(), news.len());
        self.save_animes();
        if news.is_empty() || !self.cfg.watch_animes {
            return;
        }
        self.notified = Some(Notified::Animes);
        self.notify(title(&news), &named(&news));
        if self.ui.get_notice_animes() {
            self.ui.set_notice(SharedString::new());
        }
        self.show_anime_news();
    }

    /// Puts what is new in the banner, unless it already says something.
    fn show_anime_news(&self) {
        let news = &self.animes.state.news;
        if !news.is_empty() && self.ui.get_notice().is_empty() {
            self.ui.set_notice(format!("{} : {}", title(news), named(news)).into());
            self.ui.set_notice_animes(true);
        }
    }

    /// The banner was closed.
    pub(super) fn dismiss_anime_news(&mut self) {
        if self.ui.get_notice_animes() {
            self.ui.set_notice_animes(false);
            self.animes.state.news.clear();
            self.save_animes();
        }
    }

    /// Opens the new episodes: the first one in front, the others in tabs that load when looked at.
    pub(super) fn open_anime_news(&mut self) {
        let mut paths: Vec<(String, String)> = Vec::new();
        for episode in std::mem::take(&mut self.animes.state.news) {
            if !paths.iter().any(|(path, _)| *path == episode.path) {
                paths.push((episode.path, episode.name));
            }
        }
        if self.ui.get_notice_animes() {
            self.ui.set_notice(SharedString::new());
            self.ui.set_notice_animes(false);
        }
        self.save_animes();
        let at = self.active + 1;
        for (path, name) in paths.iter().take(OPENED).rev() {
            self.insert_tab(at, format!("https://{}{path}", self.animes.state.host()), name.clone(), None);
        }
        if !paths.is_empty() {
            self.activate(at);
            self.refresh_all();
        }
    }

    /// Leads from an official address that is gone to the one in use. Whether it did.
    pub(super) fn follow_anime_site(&mut self, idx: usize, error: &str) -> bool {
        let url = self.tabs[idx].url.clone();
        let host = url_input::host_of(&url).unwrap_or_default();
        if !error.starts_with("host name") || !self.animes.state.is_official(&host) {
            return false;
        }
        if host == self.animes.state.host() {
            // The one in use is gone too: its successor is looked for right away.
            self.animes.due_ms = 0;
            return false;
        }
        let path = url.split_once("://").and_then(|(_, rest)| rest.find('/').map(|at| &rest[at..])).unwrap_or("/");
        let to = format!("https://{}{path}", self.animes.state.host());
        log!("Anime-Sama: {host} is gone, going to {}", self.animes.state.host());
        self.tabs[idx].https_try = None;
        self.load(idx, to);
        true
    }

    fn save_animes(&self) {
        if let Err(e) = self.animes.state.save(&self.paths.anime_sama()) {
            log!("cannot save the animes followed: {e}");
        }
    }
}

fn title(news: &[Episode]) -> &'static str {
    match news {
        [only] if only.premiere => tr!("anime_new_anime"),
        [_] => tr!("anime_new_episode"),
        _ => tr!("anime_new_things"),
    }
}

/// "Name (S1 · Épisode 3, VOSTFR), …", the latest first.
fn named(news: &[Episode]) -> String {
    let mut names: Vec<String> = news
        .iter()
        .rev()
        .take(NAMED)
        .map(|e| {
            let what = format!("{} ({}, {})", e.name, e.label, e.language());
            if e.premiere && news.len() > 1 { tr!("anime_marked_new", what = what) } else { what }
        })
        .collect();
    if news.len() > NAMED {
        names.push(tr!("anime_and_others", count = news.len() - NAMED));
    }
    names.join(", ")
}
