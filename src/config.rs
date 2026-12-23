//! User settings stored in `config.toml`.

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DevtoolsDock {
    Bottom,
    Left,
    Right,
}

/// What decodes videos.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoDecoding {
    Gpu,
    Cpu,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Search URL used when the address bar input is not a URL. `{}` is replaced by the query.
    pub search_url: String,
    /// Maximum number of tabs that keep a WebView (running or frozen), including the current tab.
    pub max_live_tabs: usize,
    /// A background tab is frozen (TrySuspend) after this many seconds.
    pub suspend_after_secs: u64,
    /// A background tab is discarded (WebView destroyed) after this many minutes.
    pub discard_after_mins: u64,
    /// When the whole browser uses more than this, the largest background tab is discarded.
    pub memory_budget_mb: u64,
    /// The tab limit and memory budget don't discard the two most recently used background tabs
    /// within this many minutes; they are only frozen.
    pub discard_grace_mins: u64,
    /// When the machine has less free memory than this, background tabs are discarded right away.
    pub low_memory_free_mb: u64,
    /// Block requests to known ad / tracker domains.
    pub adblock: bool,
    /// Pass `--disable-gpu` to WebView2. Saves a process, but some sites' bot checks need WebGL,
    /// so this is off by default. Needs a restart.
    pub disable_gpu: bool,
    /// Whether videos are decoded by the graphics card, when it can, or always by the processor.
    pub video_decoding: VideoDecoding,
    /// Show DevTools inside the browser window instead of a window of their own. This needs a
    /// debugging port that any program on this PC can use to read pages and cookies, so it is off
    /// unless asked for. Needs a restart.
    pub docked_devtools: bool,
    /// Which side of the page docked DevTools are on.
    pub devtools_dock: DevtoolsDock,
    /// Check GitHub for a newer release now and then, and stage it for the next start.
    pub auto_update: bool,
    /// Serve an MCP endpoint so an LLM can drive the browser. Needs a restart.
    pub mcp_enabled: bool,
    /// IP address the MCP endpoint listens on: 127.0.0.1 = this machine only; 0.0.0.0 = every
    /// network interface, so anyone who can reach this machine and has the URL can drive the browser.
    pub mcp_host: String,
    /// Port for the MCP endpoint; 0 picks a free one.
    pub mcp_port: u16,
    /// Reopen the tabs from last time (as discarded tabs, so they cost no memory until opened).
    pub restore_session: bool,
    pub show_bookmarks_bar: bool,
    /// Dark browser UI, and pages that have a dark look are asked for it.
    pub dark_mode: bool,
    /// Extra Chromium command-line switches for WebView2. Needs a restart.
    pub extra_browser_args: String,
    /// Trade a little page speed for memory. Applies when bBrowser starts.
    pub save_memory: bool,
    /// How much goes into bbrowser.log: "info", "debug" or "trace".
    pub log_level: String,
    /// Language of the interface: "auto" for the one Windows is in, or the name of a file in `lang`.
    pub language: String,
    /// Show an icon near the clock.
    pub tray_icon: bool,
    /// The close button leaves bBrowser running behind that icon.
    pub close_to_tray: bool,
    /// Tell about downloads that end, new episodes and the like while another window is in front.
    pub notifications: bool,
    /// Which defaults this file was last brought up to date with.
    #[serde(default)]
    pub version: u32,
    /// Lower the quality of a YouTube video while it plays in the small window.
    pub pip_lower_quality: bool,
    /// Ask for http pages over https first, and warn before opening one that has none.
    pub https_first: bool,
    /// Take the trackers out of addresses.
    pub clean_links: bool,
    /// Refuse the notifications sites ask for, without asking the user.
    pub refuse_notifications: bool,
    /// Windows Hello before a saved password is shown or copied.
    pub hello: bool,
    /// Look now and then whether a saved password has leaked.
    pub watch_leaks: bool,
    /// Tell about the new episodes of the animes started on Anime-Sama, and about new animes.
    pub watch_animes: bool,
    /// Darken the sites that have no dark look.
    pub force_dark: bool,
    /// Picture-in-picture with the site's whole player rather than the picture alone.
    pub pip_full: bool,
    pub pip_place: Option<crate::pip_window::Place>,
    pub youtube: crate::youtube::YouTube,
}

/// Goes up when `updated` has something new to bring up to date.
const VERSION: u32 = 1;

impl Default for Config {
    fn default() -> Self {
        Self {
            search_url: "https://www.google.com/search?q={}".into(),
            max_live_tabs: 5,
            suspend_after_secs: 30,
            discard_after_mins: 5,
            memory_budget_mb: 1000,
            discard_grace_mins: 5,
            low_memory_free_mb: 500,
            adblock: true,
            disable_gpu: false,
            video_decoding: VideoDecoding::Gpu,
            docked_devtools: false,
            devtools_dock: DevtoolsDock::Bottom,
            auto_update: true,
            mcp_enabled: false,
            mcp_host: "127.0.0.1".into(),
            mcp_port: 0,
            restore_session: true,
            show_bookmarks_bar: true,
            dark_mode: true,
            extra_browser_args: String::new(),
            save_memory: true,
            log_level: "info".into(),
            language: "auto".into(),
            tray_icon: true,
            close_to_tray: false,
            notifications: true,
            version: VERSION,
            pip_lower_quality: true,
            https_first: true,
            clean_links: true,
            refuse_notifications: false,
            hello: true,
            watch_leaks: true,
            watch_animes: true,
            force_dark: false,
            pip_full: true,
            pip_place: None,
            youtube: Default::default(),
        }
    }
}

impl Config {
    /// Loads the config, writing a default one when the file is missing.
    /// A broken file falls back to defaults but is left untouched so the user can fix it.
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str::<Config>(&text)
                .map(|cfg| cfg.updated().sanitized())
                .map_err(|e| tr!("invalid_config_toml_default_values", e = e)),
            Err(_) => {
                let cfg = Config::default();
                let _ = cfg.save(path);
                Ok(cfg)
            }
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::paths::write_atomic(path, text.as_bytes())
    }

    /// Every setting is written to the file, so a better default only reaches the people who already
    /// have one here: where they still have the old default.
    fn updated(mut self) -> Self {
        if self.version < 1 && self.discard_after_mins == 15 {
            self.discard_after_mins = 5;
        }
        self.version = VERSION;
        self
    }

    pub fn sanitized(mut self) -> Self {
        self.max_live_tabs = self.max_live_tabs.clamp(1, 20);
        self.suspend_after_secs = self.suspend_after_secs.clamp(5, 24 * 3600);
        self.discard_after_mins = self.discard_after_mins.clamp(1, 24 * 60);
        self.memory_budget_mb = self.memory_budget_mb.clamp(100, 64 * 1024);
        self.discard_grace_mins = self.discard_grace_mins.min(24 * 60);
        self.low_memory_free_mb = self.low_memory_free_mb.clamp(50, 8 * 1024);
        if !self.search_url.contains("{}") {
            self.search_url = Config::default().search_url;
        }
        self.mcp_host = match self.mcp_host.trim().parse::<std::net::IpAddr>() {
            Ok(ip) => ip.to_string(),
            Err(_) => Config::default().mcp_host,
        };
        self.log_level = crate::logging::Level::from_name(self.log_level.trim()).name().into();
        self
    }

    /// Command line switches handed to the WebView2 browser process.
    pub fn browser_args(&self) -> String {
        // msWebOOUI / msPdfOOUI: Edge "mini menu" popups that make no sense in an embedded browser.
        // IntensiveWakeUpThrottling: after five minutes hidden, a page would only run once a minute. The
        // tabs still running by then are those the user wants running; the others are frozen long before.
        let mut disabled = vec!["msWebOOUI", "msPdfOOUI", "IntensiveWakeUpThrottling"];
        let mut enabled = Vec::new();
        let mut js_flags = Vec::new();
        if self.save_memory {
            // Measured on a YouTube video in 1080p: 70 MB less in the page, for the same processor use.
            js_flags.push("--optimize-for-size");
            // The engine's newer way of drawing pages: about 27 MB less without it, on the same video.
            disabled.push("SkiaGraphite");
            // Sites that ask what the card can encode, YouTube among them, make the engine load Direct3D 12
            // for it: 30 MB less without. Calls still use the card, through Media Foundation.
            disabled.push("D3D12VideoEncodeAccelerator");
            // The network in the engine's main process rather than one of its own: 15 MB less. The
            // engine does not sandbox that process, so nothing is lost there.
            enabled.push("NetworkServiceInProcess2");
        }
        // A hidden page is otherwise served last by the processor. The engine's own picture-in-picture
        // then froze for a second or so on a busy PC, once the main window was minimized. Hidden
        // tabs are suspended after a while anyway.
        let mut args = vec!["--disable-renderer-backgrounding"];
        if self.disable_gpu {
            // Plain --disable-gpu also takes WebGL away, and sites that fingerprint the canvas
            // (Cloudflare's bot check among them) then fail or loop. Allow the software renderer
            // so WebGL keeps working without a GPU process.
            args.push("--disable-gpu --enable-unsafe-swiftshader");
        }
        if self.video_decoding == VideoDecoding::Cpu {
            args.push("--disable-accelerated-video-decode");
        }
        // The engine only listens to the last switch of a name, so the user's are added to ours.
        for arg in self.extra_browser_args.split_whitespace() {
            if let Some(features) = arg.strip_prefix("--disable-features=") {
                disabled.extend(features.split(','));
            } else if let Some(features) = arg.strip_prefix("--enable-features=") {
                enabled.extend(features.split(','));
            } else if let Some(flags) = arg.strip_prefix("--js-flags=") {
                js_flags.extend(flags.split(','));
            } else {
                args.push(arg);
            }
        }
        let mut all = vec![format!("--disable-features={}", disabled.join(","))];
        if !enabled.is_empty() {
            all.push(format!("--enable-features={}", enabled.join(",")));
        }
        if !js_flags.is_empty() {
            all.push(format!("--js-flags=\"{}\"", js_flags.join(" ")));
        }
        all.extend(args.into_iter().map(str::to_string));
        all.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_use_defaults() {
        let cfg: Config = toml::from_str("max_live_tabs = 3").unwrap();
        assert_eq!(cfg.max_live_tabs, 3);
        assert_eq!(cfg.memory_budget_mb, Config::default().memory_budget_mb);
    }

    #[test]
    fn an_old_default_is_replaced_once_and_a_choice_kept() {
        let mins = |text: &str| toml::from_str::<Config>(text).unwrap().updated().discard_after_mins;
        assert_eq!(mins("discard_after_mins = 15"), 5);
        assert_eq!(mins("discard_after_mins = 30"), 30);
        assert_eq!(mins("discard_after_mins = 15\nversion = 1"), 15);
    }

    #[test]
    fn roundtrip() {
        let cfg = Config { adblock: false, ..Config::default() };
        let text = toml::to_string_pretty(&cfg).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), cfg);
    }

    #[test]
    fn devtools_dock_is_the_word_users_type() {
        // README tells users to write these words into config.toml.
        let cfg: Config = toml::from_str(r#"devtools_dock = "left""#).unwrap();
        assert_eq!(cfg.devtools_dock, DevtoolsDock::Left);
        assert!(toml::to_string(&Config::default()).unwrap().contains(r#"devtools_dock = "bottom""#));
    }

    #[test]
    fn sanitize_clamps_and_fixes_search_url() {
        let cfg = Config { max_live_tabs: 0, search_url: "https://x".into(), ..Config::default() }.sanitized();
        assert_eq!(cfg.max_live_tabs, 1);
        assert!(cfg.search_url.contains("{}"));
    }

    #[test]
    fn mcp_host_must_be_an_ip_address() {
        // Anything that is not an IP falls back to this machine only, never to every interface.
        let host = |h: &str| Config { mcp_host: h.into(), ..Config::default() }.sanitized().mcp_host;
        assert_eq!(host(" 0.0.0.0 "), "0.0.0.0");
        assert_eq!(host("::1"), "::1");
        assert_eq!(host("example.com"), "127.0.0.1");
        assert_eq!(host(""), "127.0.0.1");
    }

    #[test]
    fn browser_args_respect_flags() {
        let cfg = Config { disable_gpu: false, extra_browser_args: " --foo ".into(), ..Config::default() };
        let args = cfg.browser_args();
        assert!(!args.contains("--disable-gpu"));
        assert!(args.ends_with("--foo"));

        // The engine only reads the last switch of a name.
        let extra_browser_args = "--disable-features=Mine --enable-features=Other --js-flags=--trace".into();
        let args = Config { extra_browser_args, ..Config::default() }.browser_args();
        assert!(args.contains("--disable-features=msWebOOUI,msPdfOOUI,IntensiveWakeUpThrottling,SkiaGraphite,D3D12VideoEncodeAccelerator,Mine"));
        assert!(args.contains("--enable-features=NetworkServiceInProcess2,Other"));
        assert!(args.contains("--disable-renderer-backgrounding"));
        assert!(args.contains("--js-flags=\"--optimize-for-size --trace\""));

        // Only the choice of the processor takes videos away from the graphics card.
        assert!(!args.contains("--disable-accelerated-video-decode"));
        let cfg: Config = toml::from_str(r#"video_decoding = "cpu""#).unwrap();
        assert!(cfg.browser_args().contains("--disable-accelerated-video-decode"));

        // Disabling the GPU must keep software WebGL available.
        let cfg = Config { disable_gpu: true, ..Config::default() };
        let args = cfg.browser_args();
        assert!(args.contains("--disable-gpu"));
        assert!(args.contains("--enable-unsafe-swiftshader"));
    }
}
