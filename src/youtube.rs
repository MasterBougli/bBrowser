//! What bBrowser adds to YouTube: no ads, the parts the user does not want hidden, playlists played
//! backwards, no video format that is heavy to decode. Everything is one script, built here from `assets/youtube` with only what is on.

use serde::{Deserialize, Serialize};

use crate::i18n::tr;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct YouTube {
    /// Keys of the [`PARTS`] to hide.
    pub hide: Vec<String>,
    /// Keep "autoplay" switched off.
    pub autoplay_off: bool,
    /// Offer to play playlists backwards.
    pub reverse_playlists: bool,
    /// Turn down the video format the graphics card cannot decode: far less memory and processor.
    pub hardware_video: bool,
}

impl Default for YouTube {
    fn default() -> Self {
        Self { hide: Vec::new(), autoplay_off: false, reverse_playlists: true, hardware_video: true }
    }
}

/// A part of YouTube that can be hidden.
struct Part {
    key: &'static str,
    label: fn() -> &'static str,
    css: &'static str,
}

const PARTS: [Part; 13] = [
    Part {
        key: "shorts",
        label: || tr!("youtube_shorts"),
        css: r#"ytd-reel-shelf-renderer, ytd-rich-shelf-renderer[is-shorts], grid-shelf-view-model:has(a[href^="/shorts/"]),
            ytd-video-renderer:has(a[href^="/shorts/"]), ytd-rich-item-renderer:has(a[href^="/shorts/"]),
            yt-lockup-view-model:has(a[href^="/shorts/"]), ytd-guide-entry-renderer:has(a[title="Shorts"]),
            ytd-mini-guide-entry-renderer:has(a[href^="/shorts"]), yt-tab-shape[tab-title="Shorts"]"#,
    },
    Part { key: "home", label: || tr!("youtube_home"), css: r#"ytd-browse[page-subtype="home"] ytd-rich-grid-renderer"# },
    Part { key: "related", label: || tr!("youtube_related"), css: "ytd-watch-flexy #related" },
    Part { key: "comments", label: || tr!("youtube_comments"), css: "ytd-comments#comments, #comment-teaser" },
    Part { key: "chat", label: || tr!("youtube_chat"), css: "ytd-live-chat-frame" },
    Part {
        key: "endscreen",
        label: || tr!("youtube_endscreen"),
        css: ".ytp-endscreen-content, .ytp-ce-element, .ytp-fullscreen-grid, .ytp-pause-overlay-container",
    },
    Part { key: "cards", label: || tr!("youtube_cards"), css: ".ytp-cards-teaser, .ytp-cards-button, .iv-branding" },
    Part {
        key: "mixes",
        label: || tr!("youtube_mixes"),
        css: r#"ytd-radio-renderer, ytd-compact-radio-renderer, ytd-rich-item-renderer:has(a[href*="start_radio=1"]),
            yt-lockup-view-model:has(a[href*="start_radio=1"])"#,
    },
    Part { key: "notifications", label: || tr!("youtube_notifications"), css: "ytd-notification-topbar-button-renderer" },
    Part {
        key: "explore",
        label: || tr!("youtube_explore"),
        css: r#"ytd-guide-section-renderer:has(a[href^="/gaming"], a[href^="/feed/trending"], a[href^="/feed/storefront"])"#,
    },
    Part {
        key: "more_youtube",
        label: || tr!("youtube_more"),
        css: r#"ytd-guide-section-renderer:has(a[href*="music.youtube.com"], a[href*="youtubekids.com"])"#,
    },
    Part {
        key: "search_extras",
        label: || tr!("youtube_search_extras"),
        css: "ytd-search ytd-shelf-renderer, ytd-search ytd-horizontal-card-list-renderer",
    },
    Part {
        key: "shop",
        label: || tr!("youtube_shop"),
        css: "ytd-merch-shelf-renderer, ytd-donation-shelf-renderer, #donation-shelf, #ticket-shelf, #offer-module",
    },
];

const AUTOPLAY: &str = "autoplay";
const REVERSE: &str = "reverse";
const HARDWARE: &str = "hardware";

impl YouTube {
    /// Every switch of the settings page as (key, label, on).
    pub fn switches(&self) -> Vec<(&'static str, &'static str, bool)> {
        let mut all = vec![
            (HARDWARE, tr!("youtube_hardware"), self.hardware_video),
            (REVERSE, tr!("youtube_reverse"), self.reverse_playlists),
            (AUTOPLAY, tr!("youtube_autoplay_off"), self.autoplay_off),
        ];
        all.extend(PARTS.iter().map(|p| (p.key, (p.label)(), self.hides(p.key))));
        all
    }

    pub fn set(&mut self, key: &str, on: bool) {
        match key {
            HARDWARE => self.hardware_video = on,
            REVERSE => self.reverse_playlists = on,
            AUTOPLAY => self.autoplay_off = on,
            _ => {
                self.hide.retain(|k| k != key);
                if on && PARTS.iter().any(|p| p.key == key) {
                    self.hide.push(key.into());
                }
            }
        }
    }

    fn hides(&self, key: &str) -> bool {
        self.hide.iter().any(|k| k == key)
    }

    fn options(&self) -> serde_json::Value {
        let hidden: Vec<_> = PARTS.iter().filter(|p| self.hides(p.key)).map(|p| p.css).collect();
        let css = if hidden.is_empty() { String::new() } else { format!("{} {{ display: none !important; }}", hidden.join(", ")) };
        serde_json::json!({ "hide": css, "autoplayOff": self.autoplay_off, "reverseLabel": tr!("youtube_reverse_button") })
    }

    /// The script every document starts with.
    pub fn startup_script(&self, block_ads: bool, save_memory: bool) -> String {
        let mut script = String::from("(options => {\n");
        script += include_str!("../assets/youtube/start.js");
        if self.hardware_video {
            script += include_str!("../assets/youtube/hardware.js");
        }
        if block_ads {
            script += include_str!("../assets/youtube/ads.js");
        }
        if save_memory {
            script += include_str!("../assets/youtube/signin.js");
        }
        script += include_str!("../assets/youtube/hide.js");
        if self.reverse_playlists {
            script += include_str!("../assets/youtube/reverse.js");
        }
        script + &format!("}})({});", self.options())
    }

    /// Brings a page that is already open up to date with what is hidden.
    pub fn update_script(&self) -> String {
        format!("window.dispatchEvent(new CustomEvent('bbrowser-youtube', {{ detail: {} }}))", self.options())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_turn_parts_on_and_off() {
        let mut yt = YouTube::default();
        yt.set("shorts", true);
        yt.set("shorts", true);
        yt.set("no such part", true);
        yt.set(AUTOPLAY, true);
        assert_eq!(yt.hide, ["shorts"]);
        assert!(yt.switches().iter().any(|s| s.0 == "shorts" && s.2));
        assert!(yt.startup_script(true, true).contains("ytd-reel-shelf-renderer"));
        yt.set("shorts", false);
        assert!(yt.hide.is_empty());
        assert!(!yt.update_script().contains("ytd-reel-shelf-renderer"));
    }

    #[test]
    fn only_what_is_on_is_in_the_script() {
        let mut yt = YouTube::default();
        assert!(yt.startup_script(true, false).contains("adPlacements"));
        assert!(!yt.startup_script(false, true).contains("adPlacements"));
        assert!(yt.startup_script(false, true).contains("ServiceLogin"));
        assert!(!yt.startup_script(true, false).contains("ServiceLogin"));
        yt.set(REVERSE, false);
        assert!(!yt.startup_script(false, true).contains("reversePlaylist"));
    }
}
