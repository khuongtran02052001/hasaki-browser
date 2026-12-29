(() => {
 if (top !== self || !/^https?:$/.test(location.protocol) ||
 /(^|\.)(hcaptcha\.com|recaptcha\.net|arkoselabs\.com|funcaptcha\.com|challenges\.cloudflare\.com)$/.test(location.hostname) ||
 /^\/recaptcha\//.test(location.pathname)) return;
 let box, generation=0;
 document.addEventListener('mousedown',()=>{generation++;box?.remove()},true);
 document.addEventListener('mouseup',async event=>{
   if(!event.isTrusted || event.target.closest?.('input,textarea,[contenteditable]')) return;
   const term=getSelection()?.toString().trim();
   if(!term||term.length>150)return;
   const turn=++generation;
   const text=await window.webkit.messageHandlers.hasakiLookup.postMessage(term);
   if(!text||turn!==generation)return;
   box=document.createElement('div');
   box.style.cssText='position:fixed;z-index:2147483647;border-radius:12px;background:#161b22;color:#f0f6fc;border:1px solid #14b8a6;padding:12px;max-width:300px;max-height:155px;overflow:auto;font:14px/1.5 system-ui;white-space:pre-wrap';
   box.style.left=Math.max(0,Math.min(event.clientX,innerWidth-330))+'px';
   box.style.top=Math.max(0,Math.min(event.clientY+10,innerHeight-185))+'px';
   box.textContent=text;document.documentElement.append(box);
 });
})();
