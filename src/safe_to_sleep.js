(() => {
  // The return value is limited to an integer. Never inspect form values.
  if (window.__gioEdited || document.activeElement?.tagName==="IFRAME" || document.pictureInPictureElement ||
      Array.from(document.querySelectorAll('video,audio')).some(m => !m.paused && !m.ended))
      return -1;
  return Math.max(0,Math.round(scrollY));
})()
