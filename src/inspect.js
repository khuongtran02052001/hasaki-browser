(() => {
  const key = Symbol.for('hasaki.inspect');
  if (window[key]) return window[key]();
  const host = document.createElement('div');
  host.style.cssText = 'all:initial!important;position:fixed!important;inset:0!important;pointer-events:none!important;z-index:2147483647!important';
  const shadow = host.attachShadow({mode:'closed'});
  const box = document.createElement('div'), label = document.createElement('div');
  box.style.cssText='position:absolute;outline:2px solid #14b8a6;background:#38bdf81a';
  label.style.cssText='position:absolute;white-space:pre-wrap;max-width:min(440px,95vw);font:12px/18px monospace;color:white;background:#161b22;padding:9px;border-radius:8px';
  shadow.append(box,label);document.documentElement.append(host);
  const ctx=document.createElement('canvas').getContext('2d',{willReadFrequently:true});
  let colors=[],last=null;
  function color(css){
    ctx.clearRect(0,0,1,1);ctx.fillStyle=css;ctx.fillRect(0,0,1,1);
    const bytes=[...ctx.getImageData(0,0,1,1).data];
    const [r,g,b]=bytes.map(x=>x/255);
    const max=Math.max(r,g,b),min=Math.min(r,g,b),d=max-min,l=(min+max)/2;
    const hue=d===0?0:60*(max===r?((g-b)/d+6)%6:max===g?(b-r)/d+2:(r-g)/d+4);
    const rgb=[r,g,b].map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4);
    const mix=(a,b,c)=>Math.cbrt(a*rgb[0]+b*rgb[1]+c*rgb[2]);
    const L=mix(.41222147,.53633254,.05144599),M=mix(.2119035,.68069955,.10739695),S=mix(.08830246,.28171884,.6299787);
    const a=1.9779985*L-2.4285922*M+.4505937*S, bb=.025904*L+.7827718*M-.8086758*S;
    const alpha=bytes[3]===255?'':' / '+(bytes[3]/255).toFixed(3);
    return ['#'+bytes.slice(0,alpha?4:3).map(x=>x.toString(16).padStart(2,'0')).join(''),
      'hsl('+Math.round(hue)+' '+Math.round(d?100*d/(1-Math.abs(2*l-1)):0)+'% '+Math.round(l*100)+'%'+alpha+')',
      'oklch('+(.21045426*L+.79361779*M-.00407205*S).toFixed(4)+' '+Math.hypot(a,bb).toFixed(4)+' '+((Math.atan2(bb,a)*180/Math.PI+360)%360).toFixed(1)+alpha+')'];
  }
  function move(e){
    last=e.target;
    const s=getComputedStyle(last),r=last.getBoundingClientRect();
    Object.assign(box.style,{left:r.x+'px',top:r.y+'px',width:r.width+'px',height:r.height+'px'});
    label.style.left=Math.max(0,Math.min(innerWidth-460,e.clientX+15))+'px';
    label.style.top=Math.max(0,Math.min(innerHeight-180,e.clientY+20))+'px';
    colors=color(e.shiftKey?s.backgroundColor:s.color);
    label.textContent=[last.localName+' · '+Math.round(r.width)+' × '+Math.round(r.height),'padding '+s.padding+' · margin '+s.margin,s.fontSize+' '+s.fontFamily,colors.join('  '),'1/2/3 sao chép · Shift nền · E hút màu · Esc'].join('\n');
  }
  async function keydown(e){
    if(!e.isTrusted||e.ctrlKey||e.altKey||e.metaKey||!['1','2','3','e','Escape'].includes(e.key))return;
    e.preventDefault();e.stopImmediatePropagation();
    if(e.key==='Escape')return stop();
    try{
      if(e.key==='e'){colors=color((await new EyeDropper().open()).sRGBHex);label.textContent=colors.join(' · ');return}
      const v=colors[+e.key-1];if(v){await navigator.clipboard.writeText(v);label.textContent='Đã sao chép '+v}
    }catch{label.textContent='Không thể lấy màu hoặc sao chép.'}
  }
  function stop(){removeEventListener('pointermove',move,true);removeEventListener('keydown',keydown,true);host.remove();delete window[key];}
  window[key]=stop;addEventListener('pointermove',move,true);addEventListener('keydown',keydown,true);
})();
