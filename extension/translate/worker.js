// Service worker MV3. No background timers, storage, clipboard, or general fetch proxy.
// Each offline lookup requires the small index and at most two compressed blocks.
let index;
const blocks = new Map();
async function resource(subpath) {
  const r = await fetch(chrome.runtime.getURL('lex/' + subpath));
  if (!r.ok) throw Error('dictionary');
  return r;
}
async function readBlock(id) {
  if (blocks.has(id)) return blocks.get(id);
  const r = await resource(id + '.bin');
  const data = await new Response(r.body.pipeThrough(new DecompressionStream('gzip'))).json();
  if (blocks.size >= 2) blocks.delete(blocks.keys().next().value);
  blocks.set(id, data);
  return data;
}
async function lookup(term) {
  if (!term || term.length > 150) return null;
  if (!index) index = (await (await resource('index.json')).json()).starts;
  let k = term.toLowerCase().replace(/[’]/g,"'").replace(/[–‑]/g,'-')
    .replace(/^[“"'‘(\[]+|[”"'’.,!?;:)\]]+$/gu,'').trim();
  for (let turn=0; turn<2; ++turn) {
    let l=0, r=index.length;
    while (l+1<r) {
      const m=(l+r)>>>1;
      if (index[m] <= k) l=m; else r=m;
    }
    const block = await readBlock(l);
    if (!Object.hasOwn(block,k)) return null;
    const row = block[k];
    if (Array.isArray(row)) return {lemma:k, ipa:row[0], senses:row[1].slice(0,4)};
    k=row;
  }
  return null;
}
const languages = new Set(['en','fr','es','de','ja','ko','zh-CN','it','pt','ru','th']);
async function translate(text,lang) {
  if (!languages.has(lang) || new TextEncoder().encode(text).length>500) return {error:'size'};
  const url = new URL('https://api.mymemory.translated.net/get');
  url.searchParams.set('langpair', lang+'|vi');
  url.searchParams.set('q', text);
  try {
    const r = await fetch(url.href,{credentials:'omit',referrerPolicy:'no-referrer',cache:'no-store',
      redirect:'error',signal:AbortSignal.timeout(9000)});
    if (r.status===429) return {error:'limit'};
    if (!r.ok || Number(r.headers.get('Content-Length'))>131072) return {error:'network'};
    const body=await r.json();
    if (body.quotaFinished || Number(body.responseStatus)===429) return {error:'limit'};
    const answer=body.responseData?.translatedText;
    if (Number(body.responseStatus)!==200 || typeof answer!=='string' || !answer.trim()) return {error:'network'};
    return {answer:answer.slice(0,2000)};
  } catch {return {error:'network'};}
}
chrome.runtime.onMessage.addListener((message,sender,reply)=>{
  if (!sender.tab || sender.frameId!==0 || sender.id!==chrome.runtime.id ||
      !/^https?:\/\//.test(sender.url||'') || typeof message?.text!=='string' ||
      !message.text || message.text.length>500 || !['local','remote'].includes(message.op)) return false;
  const task=message.op==='local' ? lookup(message.text) : translate(message.text,message.lang);
  task.then(data=>reply({data})).catch(()=>reply({data:{error:'dictionary'}}));
  return true;
});
