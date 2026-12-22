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

// Should an ad get through all the same, it is skipped at once.
const watched = new WeakSet();
onPage(() => {
  const player = document.getElementById("movie_player");
  if (!player || watched.has(player)) return;
  watched.add(player);
  const skip = () => {
    if (!player.classList.contains("ad-showing")) return;
    const video = player.querySelector("video");
    if (video && Number.isFinite(video.duration)) video.currentTime = video.duration;
    player.querySelector(".ytp-skip-ad-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button")?.click();
  };
  new MutationObserver(skip).observe(player, { attributes: true, attributeFilter: ["class"] });
  player.addEventListener("durationchange", skip, true);
  skip();
});
