// Hides the parts of YouTube the user does not want. The rules are in `src/youtube.rs`; a change in
// the settings reaches the open pages through the event.
addStyle("hide", options.hide);
let autoplayOff = options.autoplayOff;
window.addEventListener("bbrowser-youtube", (e) => {
  addStyle("hide", e.detail.hide);
  autoplayOff = e.detail.autoplayOff;
  turnAutoplayOff();
});

// The switch only appears once the player's controls are built, some time after the page.
function turnAutoplayOff(tries = 20) {
  if (!autoplayOff || location.pathname !== "/watch") return;
  const button = document.querySelector(".ytp-autonav-toggle-button");
  if (button?.getAttribute("aria-checked") === "true") button.click();
  else if (!button && tries > 0) setTimeout(turnAutoplayOff, 500, tries - 1);
}
onPage(() => turnAutoplayOff());
