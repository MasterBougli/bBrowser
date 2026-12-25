// Takes the ads out of what YouTube's server answers, before its player reads it.
// The addresses and field names to watch come from uBlock Origin's filter lists (GPL-3.0).
const AD_FIELDS = ["adPlacements", "adSlots", "playerAds"];
onGlobal("ytInitialPlayerResponse", (video) => AD_FIELDS.forEach((field) => delete video?.[field]));
onAnswer(/\/youtubei\/v1\/(player|get_watch)|\/playlist\?list=|\/watch\?[tv]=/, (text) =>
  text.replace(/"(adPlacements|adSlots|playerAds)"/g, '"no_ads"'));

// YouTube looks for an ad blocker, and with some accounts one hit is enough to stop the video. Two of its baits:
// a made-up answer must come out of `JSON.parse` with its ads, so the lists' rules do not get to change that function
// (the real answers are edited above), and an empty `<div id="player-ads">` must stay visible, hence the parents below.
const { parse } = JSON;
Object.defineProperty(JSON, "parse", { configurable: true, get: () => parse, set() {} });

addStyle("ads", `
  ytd-ad-slot-renderer, ytd-rich-item-renderer:has(ytd-ad-slot-renderer), ytd-search-pyv-renderer,
  ytd-in-feed-ad-layout-renderer, ytd-merch-shelf-renderer, ytd-companion-slot-renderer,
  ytd-rich-grid-renderer #masthead-ad, ytd-watch-flexy #player-ads,
  ytd-engagement-panel-section-list-renderer[target-id="engagement-panel-ads"],
  .ytd-shorts:has(> .ytd-reel-video-renderer > ytd-ad-slot-renderer), .ytp-ad-overlay-container
  { display: none !important; }`);

// Should an ad get through all the same, it is played twice as fast. No more than that: the player raises the alarm
// for an ad that is over in less than 40% of its time, and for a click on "Skip" that no hand made. Jumping to its end
// brings seconds of black and another ad. The next video gets its own speed back.
const hurryAd = ({ target }) => {
  if (target.closest?.("#movie_player.ad-showing") && target.playbackRate !== 2) target.playbackRate = 2;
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
