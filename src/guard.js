(() => {
  if (window !== window.top) return;
  const edited=()=>{window.__gioEdited=true};
  for (const name of ['input','change','beforeinput','submit'])
    addEventListener(name, e=>{if(e.isTrusted) edited()},true);
})();
