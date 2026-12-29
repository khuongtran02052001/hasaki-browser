// Read the buffered entries only. No global variable, polling loop or observer
// survives this sample. CLS is the maximum session window, excluding recent input.
(() => new Promise(resolve => {
  const observers = [];
  let lcp = null, cls = null, start = 0, last = 0, sum = 0;
  const observe = (type, read) => {
    if (!PerformanceObserver.supportedEntryTypes.includes(type)) return;
    const observer = new PerformanceObserver(list => read(list.getEntries()));
    observer.observe({type, buffered: true});
    observers.push(observer);
  };
  observe("largest-contentful-paint", entries => {
    for (const entry of entries) lcp = entry.startTime;
  });
  observe("layout-shift", entries => {
    for (const entry of entries) {
      if (entry.hadRecentInput) continue;
      if (!sum || entry.startTime - last >= 1000 || entry.startTime - start >= 5000) {
        start = entry.startTime;
        sum = 0;
      }
      last = entry.startTime;
      sum += entry.value;
      cls = Math.max(cls, sum);
    }
  });
  if (PerformanceObserver.supportedEntryTypes.includes("layout-shift")) cls = 0;
  const interactions = new Map();
  if (PerformanceObserver.supportedEntryTypes.includes("event")) {
    const observer = new PerformanceObserver(list => {
      for(const e of list.getEntries()) if(e.interactionId)
        interactions.set(e.interactionId, Math.max(e.duration, interactions.get(e.interactionId)||0));
    });
    observer.observe({type:"event",buffered:true,durationThreshold:16});
    observers.push(observer);
  }
  setTimeout(() => {
    for (const observer of observers) observer.disconnect();
    resolve({lcp, cls, inp:[...interactions.values()].sort((a,b)=>b-a)[Math.floor(interactions.size/50)]??null});
  }, 60);
}))()
