// Isolated world. No page bridge or persistent consent. Never put a lookup in the DOM as HTML.
(() => {
  'use strict';
  if (window!==top || !/^https?:$/.test(location.protocol)) return;
  const privateHost=/(^|\.)(accounts\.google\.com|passwords\.google\.com|bitwarden\.(com|eu)|1password\.com|lastpass\.com|login\.live\.com|login\.microsoftonline\.com)$/i;
  const secret='input[type="password" i],input[autocomplete*="one-time-code" i],input[autocomplete*="cc-" i],input[autocomplete*="password" i]';
  const editor='input,textarea,select,[contenteditable]:not([contenteditable="false"]),[role="textbox"],[role="searchbox"],[role="combobox"],[data-private],[data-sensitive]';
  const langs={en:'Anh',fr:'Pháp',es:'Tây Ban Nha',de:'Đức',ja:'Nhật',ko:'Hàn','zh-CN':'Trung',it:'Ý',pt:'Bồ Đào Nha',ru:'Nga',th:'Thái'};
  const pos={n:'Danh từ',v:'Động từ',a:'Tính từ',s:'Tính từ',r:'Trạng từ',adj:'Tính từ',adv:'Trạng từ',phrase:'Cụm từ',idiom:'Thành ngữ',prep:'Giới từ',pron:'Đại từ',conj:'Liên từ',interj:'Thán từ'};
  let host,root,card,body,source,title,stamp,word,serial=0,pending,consent=false,href=location.href;
  let anchor,token,selected,lang,keyboardTimer;
  function sensitive(){
    return privateHost.test(location.hostname.replace(/\.$/,'')) || !!document.querySelector(secret) ||
      /\/(login|signin|sign-in|password|reset-password|checkout|payment|auth|oauth|otp)(\/|$)/i.test(location.pathname);
  }
  function close() {
    if(!host && keyboardTimer===undefined && !selected) return;
    ++serial;
    clearTimeout(keyboardTimer); keyboardTimer=undefined;
    host?.remove();
    host=root=card=body=source=title=stamp=word=pending=anchor=token=selected=undefined;
  }
  function reset(){ consent=false; href=location.href; close(); }
  function textOf(sel) { return sel.toString().trim().replace(/\s+/gu,' '); }
  function valid(id) {
    const sel=getSelection();
    return id===serial && host?.isConnected && !document.hidden && href===location.href &&
      !sensitive() && sel?.rangeCount===1 && !sel.isCollapsed && textOf(sel)===selected &&
      sel.anchorNode===token.node && sel.anchorOffset===token.offset &&
      sel.focusNode===token.end && sel.focusOffset===token.endOffset;
  }
  function el(parent,tag,cls,text){
    const e=document.createElement(tag);
    e.className=cls;
    if (text) e.textContent=text;
    parent.append(e);
    return e;
  }
  function button(parent,label,fn,cls=''){
    const b=el(parent,'button',cls,label);
    b.type='button';
    b.addEventListener('pointerdown',e=>{e.preventDefault();e.stopPropagation();});
    b.addEventListener('click',e=>{
      e.stopPropagation();
      if (e.isTrusted && (fn===close || valid(serial))) fn();
    });
    return b;
  }
  function place(){
    if(!host) return;
    const gap=9, margin=8, h=card.offsetHeight,w=card.offsetWidth;
    const x=Math.max(margin,Math.min(innerWidth-w-margin,anchor.x-w/2));
    const y=anchor.top-h-gap>=margin ? anchor.top-h-gap :
       anchor.bottom+h+gap<innerHeight-margin ? anchor.bottom+gap : Math.max(margin,Math.min(innerHeight-h-margin,anchor.bottom+gap));
    host.style.setProperty('left',Math.round(x)+'px','important');
    host.style.setProperty('top',Math.round(y)+'px','important');
  }
  function mount(){
    host=document.createElement('div');
    host.setAttribute('data-gio-card','');
    host.style.cssText='all:initial!important;display:block!important;position:fixed!important;z-index:2147483647!important;visibility:visible!important;opacity:1!important;width:max-content!important;left:0!important;top:0!important;isolation:isolate!important;direction:ltr!important;color-scheme:light dark!important';
    root=host.attachShadow({mode:'closed'});
    el(root,'style','',`
      *{box-sizing:border-box}
      @media(prefers-reduced-motion:no-preference){@keyframes reveal{from{opacity:0;transform:translateY(3px)}}section{animation:reveal 115ms ease-out}}
      section{--bg:#fff;--ink:#163638;--muted:#496565;--line:#d6e4e1;--green:#08776c;--tint:#d9efe8;--sub:#f3f9f7;
        font:14px/1.5 'Segoe UI',system-ui,sans-serif;color:var(--ink);text-align:left;width:min(345px,calc(100vw - 18px));
        overflow:auto;overscroll-behavior:contain;max-height:min(405px,calc(100vh - 18px));border:1px solid var(--line);
        border-radius:19px;background:var(--bg);box-shadow:0 12px 34px #062c3026,0 3px 8px #0a292411;user-select:none}
      @media(prefers-color-scheme:dark){section{--bg:#1c2d34;--ink:#eef6f5;--muted:#adbfca;--line:#34474d;--green:#79dec7;--tint:#234941;--sub:#26383f;box-shadow:0 14px 38px #0005}}
      header,footer,.actions,.word{display:flex;align-items:center;gap:8px;flex-wrap:wrap}
      header{padding:11px 13px 8px 17px;gap:7px}
      .brand{font-size:13px;color:var(--green);font-weight:700}
      .mark{display:grid;gap:2px;width:18px;justify-items:end}
      i{display:block;height:2px;width:13px;background:var(--green);border-radius:4px}
      i:nth-child(2){width:18px} i:last-child{width:10px;margin-right:2px}
      .from{font-weight:500;font-size:12px;color:var(--muted);margin-left:auto}
      .word{padding:1px 17px 4px;overflow-wrap:anywhere}
      strong{font-size:21px;line-height:1.3;letter-spacing:-.4px;font-weight:650;white-space:pre-wrap}
      strong.long{font-size:15px;font-weight:600;max-height:68px;overflow:auto}
      .ipa{color:var(--muted);font:14px/1.3 'Segoe UI',system-ui,sans-serif}
      main{padding:3px 17px 15px;overflow-wrap:anywhere}
      .part{font-size:11px;color:var(--green);background:var(--tint);padding:2px 7px;border-radius:6px;display:inline-block;margin:6px 0 4px;font-weight:600}
      .meaning{font-size:15px;font-weight:500;line-height:1.55}
      .detail,.note{color:var(--muted);margin-top:4px;font-size:13px}
      button{cursor:pointer;background:var(--sub);color:var(--ink);font:600 13px/1.35 'Segoe UI',system-ui,sans-serif;border:1px solid var(--line);padding:7px 10px;border-radius:9px}
      button:not(.action):hover{background:var(--tint)} .action:hover{background:var(--ink)} button:focus-visible{outline:2px solid var(--green)}
      .action{color:var(--bg);background:var(--green);border-color:var(--green)}
      .close{border:0;background:none;color:var(--muted);font-size:18px;line-height:21px;padding:1px;width:24px}
      .close:hover{background:var(--tint)}
      .actions{margin-top:11px}
      footer{border-top:1px solid var(--line);padding:9px 17px;color:var(--muted);background:var(--sub);font-size:11.5px}
      footer button{padding:0;margin-left:auto;border:none;background:none;font-size:11.5px;color:var(--green)}
      .stop{color:var(--green);padding:0;border:0;background:none;font-size:12px;margin-top:6px}
    `);
    card=el(root,'section','');
    card.setAttribute('role','dialog'); card.setAttribute('aria-label','Hasaki · Tra nhanh');
    card.lang='vi';
    const head=el(card,'header',''), mark=el(head,'span','mark');
    for(let i=0;i<3;i++) el(mark,'i','');
    el(head,'span','brand','Hasaki');
    source=el(head,'span','from',langs[lang]+' → Việt');
    button(head,'×',close,'close').setAttribute('aria-label','Đóng');
    word=el(card,'div','word');
    title=el(word,'strong',selected.length>32?'long':'',selected);
    body=el(card,'main','');
    body.setAttribute('aria-live','polite');
    stamp=el(card,'footer','');
    card.addEventListener('pointerdown',e=>e.preventDefault());
    document.documentElement.append(host);
    message('Đang tra nghĩa…','Từ điển trên máy');
  }
  function message(text,footer) {
    body.replaceChildren(); stamp.replaceChildren();
    if(text) el(body,'div','note',text);
    el(stamp,'span','',footer);
    if(consent) button(stamp,'Tắt dịch tự động',()=>{consent=false;close();},'stop');
    place();
  }
  function offline(item){
    source.textContent='Anh → Việt';
    if (selected.toLowerCase()!==item.lemma) title.textContent=selected+' → '+item.lemma;
    if(item.ipa) el(word,'span','ipa',item.ipa);
    message('', 'Ngoại tuyến · thichhoc.com');
    for(const [type, meanings] of item.senses){
      if(type) el(body,'span','part',pos[type]||type);
      el(body,'div','meaning',meanings[0]);
      if(meanings.length>1) el(body,'div','detail',meanings.slice(1).join(' · '));
    }
    button(stamp,'Nguồn',()=>{
      message('Dữ liệu từ điển: Từ điển Anh–Việt thichhoc.com (thichhoc-dict), giấy phép CC BY-SA 4.0. https://github.com/thichhoc-org/thichhoc-dict. Nguồn gốc: WordNet 3.1 (Princeton), CMUdict (CMU), Wiktionary. Đã chỉnh sửa dữ liệu.','CC BY-SA 4.0');
      button(stamp,'Trở lại',()=>offlineBack(item)); place();
    });
    place();
  }
  function offlineBack(item){word.querySelector('.ipa')?.remove();offline(item);}
  // Optional per-word view for short passages, including when MyMemory is unavailable.
  // Resolve one word at a time, respecting the two-block worker cache.
  async function wordsOnly(words){
    const id=serial;
    message('Đang tra từng từ…','Ngoại tuyến · thichhoc.com');
    const entries=[];
    for(const text of words){
      if(!valid(id))return;
      try{
        const {data}=await chrome.runtime.sendMessage({op:'local',text});
        if(data?.senses?.length)entries.push([text,data.senses[0][1][0]]);
      }catch{break;}
    }
    if(!valid(id))return;
    message(entries.length?'Nghĩa từng từ trong từ điển':'Chưa tìm thấy nghĩa của các từ này.','Ngoại tuyến · thichhoc.com');
    for(const [text,meaning] of entries){
      const line=el(body,'div','detail');
      el(line,'b','',text+'  ·  ');
      line.append(document.createTextNode(meaning));
    }
    button(stamp,'Trở lại',()=>askOnline());
    place();
  }
  function askOnline(err){
    if(!valid(serial)) return close();
    if(new TextEncoder().encode(selected).length>500){
      message('Đoạn chọn vượt 500 byte. Chọn một câu ngắn hơn.','Chưa gửi dữ liệu'); return;
    }
    const notice={limit:'MyMemory đã hết hạn mức.',network:'Không nhận được bản dịch. Kiểm tra kết nối.',dictionary:'Không đọc được bộ từ điển.'}[err]||
      (lang==='en'?'Chưa có nghĩa ngoại tuyến.':'Dịch trực tuyến sang tiếng Việt.');
    message(notice,'MyMemory · Trực tuyến');
    el(body,'div','detail','Gửi phần bôi đen đến MyMemory để dịch. Dịch tự động sẽ gửi các đoạn chưa tra được đến khi rời trang này. Tránh chọn dữ liệu riêng tư.');
    const actions=el(body,'div','actions');
    button(actions,'Dịch một lần',()=>remote(false),'action');
    if(!consent) button(actions,'Tự dịch vùng chọn',()=>remote(true));
    const pieces=selected.toLowerCase().match(/[a-z]+(?:['’-][a-z]+)*/g)||[];
    if(lang==='en' && pieces.length>1 && pieces.length<=10){
      const terms=[...new Set(pieces)];
      const b=button(body,'Tra từng từ ngoại tuyến',()=>wordsOnly(terms),'stop');
      b.style.marginTop='11px';
    }
    place();
  }
  async function remote(automatic){
    const id=serial;
    if(!valid(id) || pending===id) return;
    if(automatic) consent=true;
    pending=id;
    message('Đang dịch…','MyMemory · Trực tuyến');
    let data;
    try {({data}=await chrome.runtime.sendMessage({op:'remote',lang,text:selected}));}catch{}
    if(id!==serial) return;
    pending=undefined;
    if(!valid(id)) return close();
    if(!data?.answer){consent=false;askOnline(data?.error||'network');return;}
    message('','MyMemory · Trực tuyến');
    el(body,'div','meaning',data.answer);
    place();
  }
  function guess(s){
    if(/[ぁ-ヿ]/u.test(s)) return 'ja';
    if(/[가-힣]/u.test(s)) return 'ko';
    if(/[一-鿿]/u.test(s)) return 'zh-CN';
    if(/[А-Яа-я]/u.test(s)) return 'ru';
    if(/[ก-๙]/u.test(s)) return 'th';
    const l=document.documentElement.lang.toLowerCase().split('-')[0];
    return ['es','fr','de','it','pt'].includes(l)?l:'en';
  }
  async function show(x,target){
    if(location.href!==href) reset(); else close();
    const sel=getSelection();
    if(!sel || sel.rangeCount!==1 || sel.isCollapsed || document.hidden || sensitive()) return;
    const range=sel.getRangeAt(0);
    if([target,document.activeElement,range.startContainer.parentElement,range.endContainer.parentElement,
        range.commonAncestorContainer.parentElement].some(e=>e?.closest?.(editor))) return;
    const raw=sel.toString();
    if(raw.length>4000) return;
    selected=raw.trim().replace(/\s+/gu,' ');
    if(!selected || !/\p{L}/u.test(selected)) return;
    const rect=range.getBoundingClientRect();
    if(!rect.width||!rect.height) return;
    token={node:sel.anchorNode,offset:sel.anchorOffset,end:sel.focusNode,endOffset:sel.focusOffset};
    anchor={x:x??rect.left+rect.width/2,top:rect.top,bottom:rect.bottom};
    const id=serial;
    lang=guess(selected);
    mount();
    if (new TextEncoder().encode(selected).length>500) return askOnline();
    let result;
    try {({data:result}=await chrome.runtime.sendMessage({op:'local',text:selected}));}
    catch {result={error:'dictionary'};}
    if(id!==serial) return;
    if(!valid(id)) return close();
    if(result?.senses) offline(result);
    else if(consent && !result?.error) remote(false);
    else askOnline(result?.error);
  }
  document.addEventListener('pointerdown',e=>{if(e.target!==host) close();},true);
  document.addEventListener('pointerup',e=>{
    if(e.isTrusted && e.button===0 && e.target!==host) show(e.clientX,e.target);
  },true);
  document.addEventListener('selectionchange',()=>{if(host && !valid(serial)) close();});
  document.addEventListener('keydown',e=>{if(e.key==='Escape') close();},true);
  document.addEventListener('keyup',e=>{
    if(!e.isTrusted || !e.shiftKey || !/^(Arrow\w+|Home|End)$/.test(e.key))return;
    clearTimeout(keyboardTimer); keyboardTimer=setTimeout(()=>show(null,e.target),130);
  },true);
  document.addEventListener('scroll',e=>{if(e.target!==host)close();},{passive:true,capture:true});
  document.addEventListener('visibilitychange',()=>{if(document.hidden)close();});
  window.addEventListener('resize',close,{passive:true});
  for(const name of ['hashchange','pagehide','popstate']) window.addEventListener(name,reset);
  window.navigation?.addEventListener('navigate',reset);
})();
