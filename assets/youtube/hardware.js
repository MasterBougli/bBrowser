// YouTube likes to send AV1, which many graphics cards cannot decode: the processor then does it,
// with over 100 MB of picture buffers in the page. Without AV1, YouTube sends VP9 or H.264, which
// practically every card decodes itself.
const isAv1 = (type) => /av01/.test(String(type));
const knownKey = "bbrowser-av1-hardware";
const known = () => { try { return localStorage.getItem(knownKey) === "yes"; } catch { return false; } };

if (window.MediaSource && navigator.mediaCapabilities) {
  // The answer takes a moment and the player asks before it is there: it serves from the next page on.
  const askEngine = MediaCapabilities.prototype.decodingInfo.bind(navigator.mediaCapabilities);
  const video = { contentType: 'video/mp4; codecs="av01.0.09M.08"', width: 1920, height: 1080, bitrate: 4e6, framerate: 60 };
  askEngine({ type: "media-source", video }).then(({ powerEfficient }) => {
    try { localStorage.setItem(knownKey, powerEfficient ? "yes" : "no"); } catch {}
  }, () => {});

  if (!known()) {
    MediaSource.isTypeSupported = new Proxy(MediaSource.isTypeSupported, {
      apply: (ask, self, args) => !isAv1(args[0]) && Reflect.apply(ask, self, args),
    });
    MediaCapabilities.prototype.decodingInfo = new Proxy(MediaCapabilities.prototype.decodingInfo, {
      async apply(ask, self, args) {
        const answer = await Reflect.apply(ask, self, args);
        if (!isAv1(args[0]?.video?.contentType)) return answer;
        return { ...answer, supported: false, smooth: false, powerEfficient: false };
      },
    });
  }
}
