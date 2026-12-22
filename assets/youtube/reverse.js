// Plays a playlist backwards: the list YouTube's server sends is turned around before the page reads
// it, so the panel, the "next" button and autoplay all follow without being touched.
const reverseKey = (list) => `bbrowser-reverse:${list}`;
const isReversed = (list) => localStorage.getItem(reverseKey(list)) === "1";

function reversePlaylist(data) {
  const results = data?.contents?.twoColumnWatchNextResults;
  const playlist = results?.playlist?.playlist;
  if (!playlist?.contents || !isReversed(playlist.playlistId)) return data;
  playlist.contents.reverse();
  for (const field of ["currentIndex", "localCurrentIndex"]) {
    if (Number.isInteger(playlist[field])) playlist[field] = playlist.contents.length - 1 - playlist[field];
  }
  for (const set of results.autoplay?.autoplay?.sets ?? []) {
    [set.nextButtonVideo, set.previousButtonVideo] = [set.previousButtonVideo, set.nextButtonVideo];
    set.autoplayVideo = set.nextButtonVideo;
    for (const field of ["nextButtonVideo", "previousButtonVideo", "autoplayVideo"]) if (!set[field]) delete set[field];
  }
  return data;
}
onGlobal("ytInitialData", reversePlaylist);
onAnswer(/\/youtubei\/v1\/(next|get_watch)/, (text) => {
  const list = new URLSearchParams(location.search).get("list");
  if (!list || !isReversed(list)) return text;
  const data = JSON.parse(text);
  for (const part of Array.isArray(data) ? data : [data]) reversePlaylist(part.watchNextResponse ?? part);
  return JSON.stringify(data);
});

addStyle("reverse", `
  #bbrowser-reverse { margin: 0 0 8px 12px; padding: 6px 12px; border: 0; border-radius: 16px; cursor: pointer;
    font: 500 13px Roboto, Arial, sans-serif; color: var(--yt-spec-text-primary); background: var(--yt-spec-badge-chip-background); }
  #bbrowser-reverse[aria-pressed="true"] { color: var(--yt-spec-text-primary-inverse); background: var(--yt-spec-text-primary); }`);

onPage(function addButton(_, tries = 20) {
  const list = new URLSearchParams(location.search).get("list");
  if (location.pathname !== "/watch" || !list) return;
  const header = document.querySelector("ytd-watch-flexy ytd-playlist-panel-renderer #header-contents");
  if (!header) {
    if (tries > 0) setTimeout(addButton, 500, _, tries - 1);
    return;
  }
  let button = document.getElementById("bbrowser-reverse");
  if (!button) {
    button = document.createElement("button");
    button.id = "bbrowser-reverse";
    button.textContent = options.reverseLabel;
    button.onclick = () => {
      const current = new URLSearchParams(location.search);
      if (isReversed(current.get("list"))) localStorage.removeItem(reverseKey(current.get("list")));
      else localStorage.setItem(reverseKey(current.get("list")), "1");
      const time = Math.floor(document.querySelector("#movie_player video")?.currentTime ?? 0);
      location.assign(`/watch?v=${current.get("v")}&list=${current.get("list")}&t=${time}s`);
    };
    header.append(button);
  }
  button.setAttribute("aria-pressed", isReversed(list));
});
