(async () => {
  const wait = ms => new Promise(r => setTimeout(r, ms));
  for (let i = 0; i < 40 && !document.querySelector('#movie_player video'); i++) await wait(250);
  const p = document.querySelector('#movie_player'), v = p.querySelector('video');
  p.mute(); p.setPlaybackQualityRange?.('hd1080', 'hd1080'); p.playVideo();
  await wait(1500);
  return v.videoWidth + 'x' + v.videoHeight + (v.paused ? ' EN PAUSE' : ' lecture');
})()
