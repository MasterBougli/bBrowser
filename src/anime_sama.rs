//! What is new on Anime-Sama for this user: the next episodes of the animes they started, and the first
//! episode of animes the site did not have.
//!
//! The site keeps the profile (history, list of finished animes) in the browser itself, so nothing is asked of
//! the user: it is read from the site's own pages when they are open, and what is needed is kept in
//! `anime-sama.json`. The site changes its address often; `anime-sama.pw` lists the official ones.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

const OFFICIAL: &str = "anime-sama.pw";
/// The official addresses on 23 December 2026, until that page is read.
const HOSTS: [&str; 6] = ["anime-sama.tv", "anime-sama.si", "anime-sama.to", "anime-sama.org", "anime-sama.fr", "anime-sama.eu"];
const NEW_EPISODES: &str = "/nouveautes/?type=episodes";
const MAX_PAGE: usize = 4 << 20;
/// The site shows about 60 episodes at once.
const MAX_SEEN: usize = 600;

/// Reads the profile out of one of the site's pages. The lists are of the same length, one line per season.
pub const READ_PROFILE: &str = r#"(() => {
    const list = key => { try { const l = JSON.parse(localStorage.getItem(key) || '[]'); return Array.isArray(l) ? l.map(v => String(v ?? '')) : []; } catch { return []; } };
    return { page: location.origin, started: list('histoUrl'), episodes: list('histoEp'), finished: list('vuUrl') };
})()"#;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Profile {
    page: String,
    started: Vec<String>,
    episodes: Vec<String>,
    finished: Vec<String>,
}

/// An anime the user started. A finished one has no season nor language: the site does not note them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Followed {
    anime: String,
    season: String,
    language: String,
    /// The last episode watched; 0 when unknown.
    episode: u32,
}

/// An episode in the site's list of new ones.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    pub name: String,
    /// `/catalogue/<anime>/<season>/<language>/`
    pub path: String,
    /// As the site writes it: "S1 · Épisode 3".
    pub label: String,
    /// The first episode of an anime that is new on the site.
    #[serde(default)]
    pub premiere: bool,
}

impl Episode {
    pub fn language(&self) -> String {
        place(&self.path).map(|p| p.2.to_uppercase()).unwrap_or_default()
    }
}

/// The site's list of new episodes, and the addresses it was found with.
pub struct Listing {
    host: String,
    hosts: Vec<String>,
    episodes: Vec<Episode>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The address that last worked, then all the official ones.
    host: String,
    hosts: Vec<String>,
    followed: Vec<Followed>,
    /// Episodes already listed at an earlier check, oldest first.
    seen: Vec<String>,
    /// Animes already on the site.
    known: BTreeSet<String>,
    /// What the user has not looked at yet.
    pub news: Vec<Episode>,
}

impl State {
    pub fn load(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::paths::write_atomic(path, &serde_json::to_vec(self)?)
    }

    /// Nothing is asked of the site for someone who does not use it.
    pub fn is_used(&self) -> bool {
        !self.followed.is_empty()
    }

    pub fn followed(&self) -> usize {
        self.followed.iter().map(|f| &f.anime).collect::<BTreeSet<_>>().len()
    }

    pub fn host(&self) -> &str {
        if self.host.is_empty() { HOSTS[0] } else { &self.host }
    }

    fn hosts(&self) -> Vec<String> {
        if self.hosts.is_empty() { HOSTS.map(String::from).to_vec() } else { self.hosts.clone() }
    }

    pub fn is_official(&self, host: &str) -> bool {
        let host = host.strip_prefix("www.").unwrap_or(host);
        host == self.host() || self.hosts().iter().any(|h| h == host)
    }

    /// Takes in what [`READ_PROFILE`] answered; whether it changes anything.
    pub fn take_profile(&mut self, json: &str) -> bool {
        let Ok(profile) = serde_json::from_str::<Profile>(json) else { return false };
        let official = profile.page.strip_prefix("https://").is_some_and(|host| self.is_official(host));
        let mut followed: Vec<Followed> = Vec::new();
        for (i, path) in profile.started.iter().enumerate() {
            if let Some((anime, season, language)) = place(path) {
                let episode = profile.episodes.get(i).and_then(|e| episodes(e)).map_or(0, |(_, last)| last);
                followed.push(Followed { anime: anime.into(), season: season.into(), language: language.into(), episode });
            }
        }
        for path in &profile.finished {
            if let Some(anime) = parts(path).and_then(|p| p.get(1).copied()) {
                followed.push(Followed { anime: anime.into(), season: String::new(), language: String::new(), episode: 0 });
            }
        }
        // Empty just after the site moved: its page there has yet to bring the lists over.
        if !official || followed.is_empty() || followed == self.followed {
            return false;
        }
        self.followed = followed;
        true
    }

    /// Notes what the site lists and returns what the user is to be told of. The first time, that is nothing.
    pub fn take_listing(&mut self, listing: Listing) -> Vec<Episode> {
        let first_time = self.seen.is_empty();
        (self.host, self.hosts) = (listing.host, listing.hosts);
        let mut news = Vec::new();
        // The site lists the latest first.
        for mut episode in listing.episodes.into_iter().rev() {
            let key = format!("{} {}", episode.path, episode.label);
            let Some((anime, season, language)) = place(&episode.path) else { continue };
            let is_new = !self.seen.contains(&key);
            let wanted = self.watches_in(language);
            let first = season == "saison1" && episodes(&episode.label).is_some_and(|(first, _)| first == 1);
            let premiere = first && wanted && !self.known.contains(anime);
            // A first episode in another language does not make the anime old for the one the user watches in.
            if premiere || !first {
                self.known.insert(anime.to_string());
            }
            let next = self.is_next(anime, season, language, &episode.label);
            if is_new {
                self.seen.push(key);
                if !first_time && (next || premiere) {
                    episode.premiere = !next;
                    news.push(episode);
                }
            }
        }
        self.seen.drain(..self.seen.len().saturating_sub(MAX_SEEN));
        self.news.extend(news.iter().cloned());
        news
    }

    /// Whether the user watches animes in this language: subtitled when they started none yet.
    fn watches_in(&self, language: &str) -> bool {
        let mut languages = self.followed.iter().map(|f| f.language.as_str()).filter(|l| !l.is_empty()).peekable();
        if languages.peek().is_none() { language == "vostfr" } else { languages.any(|l| l == language) }
    }

    /// Whether this is an episode of an anime the user started, in their language, that they have not watched.
    fn is_next(&self, anime: &str, season: &str, language: &str, label: &str) -> bool {
        let last = episodes(label).map_or(u32::MAX, |(_, last)| last);
        let same: Vec<&Followed> = self.followed.iter().filter(|f| f.anime == anime).collect();
        let started_in_it = same.iter().any(|f| f.language == language);
        let finished = same.iter().all(|f| f.language.is_empty()) && !same.is_empty() && self.watches_in(language);
        let watched = same.iter().any(|f| f.season == season && f.language == language && f.episode >= last);
        (started_in_it || finished) && !watched
    }
}

/// Asks the site for its new episodes, looking for its address again if it moved. Not for the UI thread.
pub fn check(host: String, hosts: Vec<String>) -> Result<Listing, String> {
    let ask = |host: &str| read(host, NEW_EPISODES).and_then(|page| {
        let episodes = new_episodes(&page);
        if episodes.is_empty() { Err(format!("{host}: no episode in the page")) } else { Ok(episodes) }
    });
    let error = match ask(&host) {
        Ok(episodes) => return Ok(Listing { host, hosts, episodes }),
        Err(e) => e,
    };
    let hosts = official_hosts(&read(OFFICIAL, "/")?);
    for new in hosts.iter().filter(|h| **h != host) {
        if let Ok(episodes) = ask(new) {
            return Ok(Listing { host: new.clone(), hosts: hosts.clone(), episodes });
        }
    }
    Err(error)
}

impl State {
    /// What [`check`] needs.
    pub fn addresses(&self) -> (String, Vec<String>) {
        (self.host().to_string(), self.hosts())
    }
}

fn read(host: &str, path: &str) -> Result<String, String> {
    // Trials put a server of this PC in place of all the addresses.
    let elsewhere = std::env::var("BBROWSER_ANIME_SAMA").ok().filter(|_| cfg!(debug_assertions));
    let site = elsewhere.map_or_else(|| format!("https://{host}"), |server| format!("{server}/{host}"));
    let page = crate::net::get(&format!("{site}{path}"), "text/html", MAX_PAGE)?;
    Ok(String::from_utf8_lossy(&page).into_owned())
}

/// The addresses `anime-sama.pw` gives: its button's, then its list of domains. That page also names the
/// fake sites, so nothing else in it counts.
fn official_hosts(page: &str) -> Vec<String> {
    let button = page.split("class=\"btn-primary\" href=\"https://").skip(1).map(|rest| (rest, '"'));
    let list = page.split("name: '").skip(1).map(|rest| (rest, '\''));
    let mut hosts: Vec<String> = Vec::new();
    for (rest, end) in button.chain(list) {
        let host = rest.split(end).next().unwrap_or_default().trim_end_matches('/');
        let ending = host.strip_prefix("anime-sama.").unwrap_or_default();
        if (2..=10).contains(&ending.len()) && ending.bytes().all(|b| b.is_ascii_lowercase()) && !hosts.iter().any(|h| h == host) {
            hosts.push(host.to_string());
        }
    }
    hosts
}

fn new_episodes(page: &str) -> Vec<Episode> {
    let cards = page.split("<div class=\"as-carte ").skip(1).filter(|card| card.starts_with("as-carte-anime"));
    cards
        .filter_map(|card| {
            let path = between(card, "class=\"as-carte-lien\" href=\"", "\"")?;
            place(path)?;
            let label = text(between(card.split_once("as-carte-info")?.1, "<span>", "</span>")?);
            Some(Episode {
                name: text(between(card, "data-nom=\"", "\"")?),
                path: path.to_string(),
                // Added later to the label of an episode already told of.
                label: label.trim_end_matches("[FIN]").trim().to_string(),
                premiere: false,
            })
        })
        .collect()
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    text.split_once(start)?.1.split_once(end).map(|(found, _)| found)
}

fn text(html: &str) -> String {
    [("&#039;", "'"), ("&#39;", "'"), ("&quot;", "\""), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")].iter().fold(html.trim().to_string(), |t, (from, to)| t.replace(from, to))
}

/// The parts of an address inside the catalogue, `catalogue` included.
fn parts(path: &str) -> Option<Vec<&str>> {
    let safe = path.starts_with("/catalogue/") && !path.contains("..") && path.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_.-".contains(&b));
    safe.then(|| path.split('/').filter(|p| !p.is_empty()).collect())
}

/// The anime, season and language of an episode's address. `None` for scans, which are read.
fn place(path: &str) -> Option<(&str, &str, &str)> {
    match parts(path)?[..] {
        [_, anime, season, language] if !season.starts_with("scan") && season != "s2" => Some((anime, season, language)),
        _ => None,
    }
}

/// The first and last episode of a label like "S2 Partie 2 Episode 11" or "Episode 3 à 5".
fn episodes(label: &str) -> Option<(u32, u32)> {
    let numbers: Vec<u32> = label.rsplit_once("pisode")?.1.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
    Some((*numbers.first()?, *numbers.iter().max()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, path: &str, label: &str) -> String {
        format!(
            r#"<div class="as-carte as-carte-anime" data-url="/x/" data-nom="{name}"><a class="as-carte-lien" href="{path}"><span class="as-carte-survol"></span>
            <div class="as-carte-info"><svg></svg><span>{label}</span><span class="as-carte-temps">19:18</span></div></a></div>"#
        )
    }

    fn listing(cards: &[(&str, &str)]) -> Listing {
        let page: String = cards.iter().map(|(path, label)| card("Nom", &format!("/catalogue/{path}/"), label)).collect();
        Listing { host: "anime-sama.tv".into(), hosts: Vec::new(), episodes: new_episodes(&page) }
    }

    fn state(started: &[(&str, &str)], finished: &[&str]) -> State {
        let urls: Vec<String> = started.iter().map(|(path, _)| format!("/catalogue/{path}/")).collect();
        let done: Vec<String> = finished.iter().map(|path| format!("/catalogue/{path}/")).collect();
        let episodes: Vec<&str> = started.iter().map(|(_, episode)| *episode).collect();
        let mut state = State::default();
        let json = serde_json::json!({ "page": "https://anime-sama.tv", "started": urls, "episodes": episodes, "finished": done });
        assert!(state.take_profile(&json.to_string()));
        assert!(state.take_listing(listing(&[("ancien/saison1/vostfr", "S1 · Épisode 4")])).is_empty());
        state
    }

    fn told(state: &mut State, cards: &[(&str, &str)]) -> Vec<(String, bool)> {
        state.take_listing(listing(cards)).into_iter().map(|e| (format!("{} {}", e.path, e.label), e.premiere)).collect()
    }

    #[test]
    fn only_animes_that_were_started_are_told_of() {
        let mut state = state(&[("a/saison1/vostfr", "Episode 3"), ("lu/scan/vf", "Chapitre 3")], &[]);
        let cards = [("a/saison1/vostfr", "S1 · Épisode 4 [FIN]"), ("b/saison1/vostfr", "S1 · Épisode 4"), ("a/saison1/vf", "S1 · Épisode 2"), ("lu/saison1/vostfr", "S1 · Épisode 9")];
        assert_eq!(told(&mut state, &cards), [("/catalogue/a/saison1/vostfr/ S1 · Épisode 4".to_string(), false)]);
        // Once only, even when the site adds its [FIN] afterwards.
        assert!(told(&mut state, &[("a/saison1/vostfr", "S1 · Épisode 4")]).is_empty());
        assert_eq!(state.news.len(), 1);
    }

    #[test]
    fn an_episode_already_watched_is_left_out_but_not_the_next_season() {
        let mut state = state(&[("a/saison1/vostfr", "Episode 5")], &["fini"]);
        let cards = [("a/saison1/vostfr", "S1 · Épisode 4 à 5"), ("a/saison2/vostfr", "S2 · Épisode 1"), ("fini/saison3/vostfr", "S3 · Épisode 1"), ("fini/saison3/vf", "S3 · Épisode 1")];
        let told = told(&mut state, &cards);
        assert_eq!(told.len(), 2);
        assert!(told.iter().all(|(what, premiere)| !premiere && !what.contains("/vf/") && !what.contains("saison1")));
    }

    #[test]
    fn a_new_anime_is_told_of_once_and_in_the_language_watched() {
        let mut state = state(&[("a/saison1/vostfr", "Episode 5")], &[]);
        // The English version came out first: it says nothing, and hides nothing.
        assert!(told(&mut state, &[("neuf/saison1/va", "S1 · Épisode 1")]).is_empty());
        assert_eq!(told(&mut state, &[("neuf/saison1/vostfr", "S1 · Épisode 1")]), [("/catalogue/neuf/saison1/vostfr/ S1 · Épisode 1".to_string(), true)]);
        assert!(told(&mut state, &[("neuf/saison1/vostfr", "S1 · Épisode 2"), ("b/saison2/vostfr", "S2 · Épisode 1"), ("ancien/saison1/vostfr", "S1 · Épisode 1")]).is_empty());
    }

    #[test]
    fn an_empty_or_foreign_profile_changes_nothing() {
        let mut state = state(&[("a/saison1/vostfr", "Episode 5")], &[]);
        for page in ["https://anime-sama.tv", "https://anime-sama.vip", "http://anime-sama.tv"] {
            let started = if page.ends_with("//anime-sama.tv") && page.starts_with("https") { "" } else { "/catalogue/z/saison1/vf/" };
            assert!(!state.take_profile(&serde_json::json!({ "page": page, "started": [started] }).to_string()), "{page}");
        }
        assert!(!state.take_profile("null"));
        assert_eq!(state.followed(), 1);
    }

    #[test]
    fn only_the_official_addresses_are_read() {
        let page = r#"<a class="btn-primary" href="https://anime-sama.si">Accéder</a> <li>anime-sama.vip</li><a href="https://anime-sama.pw/">
            const domains = [ { name: 'anime-sama.si' }, { name: 'anime-sama.tv' }, { name: 'evil.com' }, { name: 'anime-sama.com.ro' } ];"#;
        assert_eq!(official_hosts(page), ["anime-sama.si", "anime-sama.tv"]);
        let state = State::default();
        assert!(state.is_official("www.anime-sama.to") && !state.is_official("anime-sama.vip") && !state.is_official("xanime-sama.tv"));
    }

    #[test]
    fn reads_labels_and_names() {
        assert_eq!(episodes("S4 Partie 2 Episode 11"), Some((11, 11)));
        assert_eq!(episodes("Episode 1141 à 1155"), Some((1141, 1155)));
        assert_eq!(episodes("Film"), None);
        let found = new_episodes(&card("Uncle&#039;s &amp; Co", "/catalogue/u/saison1/vf/", "S1 · Épisode 1"));
        assert_eq!((found[0].name.as_str(), found[0].language().as_str()), ("Uncle's & Co", "VF"));
        assert!(new_episodes(&card("x", "/catalogue/../a/b", "Episode 1")).is_empty());
    }
}
