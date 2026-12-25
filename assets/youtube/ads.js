// Takes the ads out of what YouTube's server answers, before its player reads it.
// The addresses and field names to watch come from uBlock Origin's filter lists (GPL-3.0).
const AD_FIELDS = ["adPlacements", "adSlots", "playerAds"];
onGlobal("ytInitialPlayerResponse", (video) => AD_FIELDS.forEach((field) => delete video?.[field]));
onAnswer(/\/youtubei\/v1\/(player|get_watch)|\/playlist\?list=|\/watch\?[tv]=/, (text) =>
  text.replace(/"(adPlacements|adSlots|playerAds)"/g, '"no_ads"'));

addStyle("ads", `
  ytd-ad-slot-renderer, ytd-rich-item-renderer:has(ytd-ad-slot-renderer), ytd-search-pyv-renderer,
  ytd-in-feed-ad-layout-renderer, ytd-merch-shelf-renderer, ytd-companion-slot-renderer, #masthead-ad, #player-ads,
  ytd-engagement-panel-section-list-renderer[target-id="engagement-panel-ads"],
  .ytd-shorts:has(> .ytd-reel-video-renderer > ytd-ad-slot-renderer), .ytp-ad-overlay-container
  { display: none !important; }`);

// Should an ad get through all the same, it is played at the highest speed the engine accepts. Jumping to its end
// is worse than nothing: YouTube answers with seconds of black and another ad. The next video gets its own speed back.
const hurryAd = ({ target }) => {
  const player = target.closest?.("#movie_player.ad-showing");
  if (!player) return;
  if (target.playbackRate !== 16) target.playbackRate = 16;
  player.querySelector(".ytp-skip-ad-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button")?.click();
};
for (const step of ["loadedmetadata", "canplay", "timeupdate"]) document.addEventListener(step, hurryAd, true);

// YouTube may refuse a video because of the ad blocker. uBlock Origin's rules then ask for it again in another way
// and it plays, but the page keeps the refusal on top of the picture. The time of a video that is truly refused
// never moves: that one keeps its message.
const watchPages = document.getElementsByTagName("ytd-watch-flexy");
const inPlayer = (video) => video.closest?.("#movie_player");
let uncovered = false;
const uncover = (on) => {
  if (on === uncovered) return;
  uncovered = on;
  addStyle("refusal", on ? `ytd-watch-flexy #error-screen { display: none !important; }
    ytd-watch-flexy :is(#player-container-outer, #player-container, #cinematics-container) { visibility: visible !important; }` : "");
};
document.addEventListener("timeupdate", ({ target }) => {
  if (uncovered || !inPlayer(target) || !watchPages[0]?.hasAttribute("player-unavailable")) return;
  uncover(!!watchPages[0].querySelector('#error-screen a[href*="support.google.com/youtube/answer/3037019"]'));
}, true);
document.addEventListener("emptied", ({ target }) => { if (inPlayer(target)) uncover(false); }, true);
