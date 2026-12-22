//! Picture-in-picture: the video of the active tab in a small window that stays on top.

use super::*;

/// Puts the page's main video in picture-in-picture, or takes it back. The main video is the one
/// playing, or the largest. Answers "on", "off", "none" (no video) or "error: why".
const TOGGLE: &str = r#"(async () => {
  if (document.pictureInPictureElement) { await document.exitPictureInPicture(); return "off"; }
  const videos = [];
  const walk = root => {
    videos.push(...root.querySelectorAll("video"));
    for (const e of root.querySelectorAll("*")) {
      if (e.shadowRoot) walk(e.shadowRoot);
      if (e.tagName === "IFRAME") { try { if (e.contentDocument) walk(e.contentDocument); } catch {} }
    }
  };
  walk(document);
  const score = v => v.clientWidth * v.clientHeight + (v.paused ? 0 : 1e9);
  const video = videos.filter(v => v.readyState > 0).sort((a, b) => score(b) - score(a))[0];
  if (!video) return "none";
  try {
    video.disablePictureInPicture = false;
    await video.requestPictureInPicture();
    return "on";
  } catch (e) { return "error: " + e.name + " " + e.message; }
})()"#;

impl App {
    pub(super) fn toggle_pip(&mut self) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let Some(view) = tab.view.as_ref() else {
            self.set_status("Ouvre une page avec une vidéo pour utiliser le PiP");
            return;
        };
        let id = tab.id;
        view.evaluate_as_user(TOGGLE, move |result| post(Event::Pip { tab: id, result }));
    }

    pub(super) fn on_pip(&mut self, id: TabId, result: String) {
        let Some(idx) = self.index_of(id) else { return };
        self.tabs[idx].pip = result == "on";
        match result.as_str() {
            "on" => self.set_status("Vidéo en PiP : tu peux changer d'onglet, elle continue"),
            "off" => {}
            "none" => self.set_status("Aucune vidéo trouvée sur cette page"),
            other => {
                log!("tab {id}: picture-in-picture failed: {other}");
                self.set_status("Le PiP n'a pas pu s'ouvrir pour cette vidéo");
            }
        }
    }

    /// Whether the tab must be left running because its video plays in picture-in-picture. The
    /// little window has its own close button, so the page is asked each time.
    pub(super) fn holds_pip(&self, id: TabId) -> bool {
        let Some(tab) = self.index_of(id).map(|i| &self.tabs[i]).filter(|t| t.pip) else { return false };
        if let Some(view) = &tab.view {
            view.execute_script("!!document.pictureInPictureElement", move |r| {
                if r.as_deref() == Ok("false") {
                    post(Event::Pip { tab: id, result: "off".into() });
                }
            });
        }
        tab.view.is_some()
    }
}
