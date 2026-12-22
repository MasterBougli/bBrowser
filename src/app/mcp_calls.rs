//! Tool calls from an LLM (run on the UI thread; see `mcp_dispatch`).

use super::*;

/// Starts the MCP endpoint when it is enabled, and records the URL an LLM client should use.
pub(super) fn start_mcp_server() {
    let (enabled, host, port, paths) = APP.with(|cell| {
        let app = cell.borrow();
        let app = app.as_ref().expect("app exists before the event loop runs");
        (app.cfg.mcp_enabled, app.cfg.mcp_host.clone(), app.cfg.mcp_port, app.paths.clone())
    });
    if !enabled {
        return;
    }
    // Config::sanitized only lets IP addresses through.
    let host: std::net::IpAddr = host.parse().unwrap_or(std::net::Ipv4Addr::LOCALHOST.into());
    let token = mcp::generate_token();
    match mcp::serve((host, port).into(), token.clone(), std::sync::Arc::new(mcp_dispatch)) {
        Ok(mut bound) => {
            // 0.0.0.0 cannot be dialed; a client on this machine reaches it through loopback.
            if bound.ip().is_unspecified() {
                bound.set_ip(match bound.ip() {
                    std::net::IpAddr::V4(_) => std::net::Ipv4Addr::LOCALHOST.into(),
                    std::net::IpAddr::V6(_) => std::net::Ipv6Addr::LOCALHOST.into(),
                });
            }
            let url = format!("http://{bound}/mcp/{token}");
            log!("MCP endpoint listening on {url}");
            // The token is new on every run, so write the current URL out for client config.
            let _ = crate::paths::write_atomic(&paths.mcp_url(), url.as_bytes());
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.mcp_url = url.clone();
                    app.ui.set_mcp_url(url.into());
                }
            });
        }
        Err(e) => log!("MCP endpoint failed to start: {e}"),
    }
}

pub(super) type McpAnswer = std::sync::mpsc::Sender<Result<serde_json::Value, String>>;

pub(super) fn mcp_dispatch(call: mcp::Call) -> Result<serde_json::Value, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    slint::invoke_from_event_loop(move || {
        let answered = APP.with(|cell| match cell.try_borrow_mut() {
            Ok(mut app) => match app.as_mut() {
                Some(app) => {
                    app.run_mcp_call(call, tx.clone());
                    true
                }
                None => false,
            },
            Err(_) => false,
        });
        if !answered {
            let _ = tx.send(Err(tr!("browser_not_ready_yet").into()));
        }
    })
    .map_err(|e| tr!("cannot_reach_browser", e = e))?;
    // Long enough for a page to load and a script to run, short enough not to hang the model.
    rx.recv_timeout(Duration::from_secs(30)).map_err(|_| tr!("browser_did_not_answer_time").to_string())?
}

impl App {
    /// Resolves an optional tab id to an index, defaulting to the active tab.
    pub(super) fn mcp_tab_index(&self, tab: Option<TabId>) -> Result<usize, String> {
        match tab {
            Some(id) => self.index_of(id).ok_or_else(|| tr!("tab_not_found", id = id)),
            None => (!self.tabs.is_empty()).then_some(self.active).ok_or_else(|| tr!("no_tab_open").to_string()),
        }
    }

    /// Returns the tab's WebView, creating it first if the tab was discarded.
    pub(super) fn mcp_live_view(&mut self, idx: usize) -> Result<&WebView, String> {
        if self.tabs[idx].view.is_none() {
            if page_of(&self.tabs[idx].url) != Page::Web {
                return Err(tr!("tab_does_not_show_web").into());
            }
            self.ensure_view(idx);
            return Err(tr!("tab_loading_again_try_again").into());
        }
        self.tabs[idx].view.as_ref().ok_or_else(|| tr!("tab_has_no_web_page").to_string())
    }

    pub(super) fn run_mcp_call(&mut self, call: mcp::Call, answer: McpAnswer) {
        use mcp::Call;
        // URLs and scripts only at trace.
        debug!("mcp {}", describe(&call, logging::enabled(Level::Trace)));
        let reply = |answer: &McpAnswer, value: Result<serde_json::Value, String>| {
            let _ = answer.send(value);
        };
        match call {
            Call::ListTabs => {
                let tabs: Vec<serde_json::Value> = self
                    .tabs
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        serde_json::json!({
                            "tab_id": t.id,
                            "title": t.title,
                            "url": t.url,
                            "active": i == self.active,
                            "pinned": t.pinned,
                            "loaded": t.view.is_some(),
                        })
                    })
                    .collect();
                reply(&answer, Ok(serde_json::json!({ "tabs": tabs })));
            }
            Call::NewTab { url, activate } => {
                let url = url
                    .and_then(|u| url_input::to_url(&u, &self.cfg.search_url))
                    .unwrap_or_default();
                let at = self.tabs.len();
                let idx = self.insert_tab(at, url, String::new(), None);
                let id = self.tabs[idx].id;
                if activate {
                    self.activate(idx);
                } else {
                    self.ensure_view(idx);
                    self.refresh_all();
                }
                reply(&answer, Ok(serde_json::json!({ "tab_id": id })));
            }
            Call::CloseTab { tab } => match self.index_of(tab) {
                Some(idx) => {
                    self.close_tab(idx);
                    reply(&answer, Ok(serde_json::json!({ "closed": tab })));
                }
                None => reply(&answer, Err(tr!("tab_not_found", id = tab))),
            },
            Call::ActivateTab { tab } => match self.index_of(tab) {
                Some(idx) => {
                    self.activate(idx);
                    reply(&answer, Ok(serde_json::json!({ "active": tab })));
                }
                None => reply(&answer, Err(tr!("tab_not_found", id = tab))),
            },
            Call::Navigate { tab, url } => {
                let Some(url) = url_input::to_url(&url, &self.cfg.search_url) else {
                    reply(&answer, Err(tr!("address_empty").into()));
                    return;
                };
                match self.mcp_tab_index(tab) {
                    Ok(idx) => {
                        if idx == self.active {
                            self.navigate_active(url.clone());
                        } else {
                            self.load(idx, url.clone());
                            self.refresh_all();
                        }
                        reply(&answer, Ok(serde_json::json!({ "url": url })));
                    }
                    Err(e) => reply(&answer, Err(e)),
                }
            }
            Call::Back { tab } | Call::Forward { tab } | Call::Reload { tab } => {
                let is_back = matches!(call, Call::Back { .. });
                let is_forward = matches!(call, Call::Forward { .. });
                match self.mcp_tab_index(tab).and_then(|idx| self.mcp_live_view(idx)) {
                    Ok(view) => {
                        if is_back {
                            view.go_back();
                        } else if is_forward {
                            view.go_forward();
                        } else {
                            view.reload();
                        }
                        reply(&answer, Ok(serde_json::json!({ "ok": true })));
                    }
                    Err(e) => reply(&answer, Err(e)),
                }
            }
            Call::PageText { tab } => self.mcp_script(tab, "document.body ? document.body.innerText : ''", answer),
            Call::PageHtml { tab } => self.mcp_script(tab, "document.documentElement.outerHTML", answer),
            Call::ExecuteJs { tab, script } => self.mcp_script(tab, &script, answer),
            Call::Screenshot { tab } => {
                // CapturePreview never completes for a hidden WebView, which would leave the
                // caller hanging until the MCP timeout; say so up front instead.
                let shown = |idx: usize| {
                    if idx == self.active && self.web_shown() {
                        Ok(idx)
                    } else {
                        Err(tr!("only_visible_tab_can_be").to_string())
                    }
                };
                match self.mcp_tab_index(tab).and_then(shown).and_then(|idx| self.mcp_live_view(idx)) {
                    Ok(view) => view.capture_png(move |result| {
                        let _ = answer.send(result.map(|png| {
                            use base64::Engine;
                            serde_json::json!({
                                "png_base64": base64::engine::general_purpose::STANDARD.encode(png)
                            })
                        }));
                    }),
                    Err(e) => reply(&answer, Err(e)),
                }
            }
        }
    }

    /// Runs a script in a tab and answers with its value. WebView2 hands back JSON, so a string
    /// result is unwrapped to plain text and anything else is passed through as-is.
    pub(super) fn mcp_script(&mut self, tab: Option<TabId>, script: &str, answer: McpAnswer) {
        match self.mcp_tab_index(tab).and_then(|idx| self.mcp_live_view(idx)) {
            Ok(view) => view.execute_script(script, move |result| {
                let value = result.map(|json| {
                    serde_json::from_str::<serde_json::Value>(&json).unwrap_or(serde_json::Value::String(json))
                });
                let _ = answer.send(value);
            }),
            Err(e) => {
                let _ = answer.send(Err(e));
            }
        }
    }
}
