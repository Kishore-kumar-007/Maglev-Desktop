'use strict';
const el=id=>document.getElementById(id);
let tab,items=[],shown=[],enabled=false,connected=false,busy=false;
const selected=new Set();
function urlOrigin(raw) {
  if (typeof raw!=='string') return '';
  try {
    const u=new URL(raw);
    return u.protocol==='http:'||u.protocol==='https:'?u.origin:'';
  } catch {return '';}
}
function ignored(host) {
  const h=(host||'').toLowerCase();
  return el('exclude').value.toLowerCase().split(/\s+/).some(x=>x && (h===x || h.endsWith('.'+x)));
}
function clearResults(message) {
  items=[];
  shown=[];
  selected.clear();
  el('rows').replaceChildren();
  el('kind').replaceChildren();
  el('search').value='';
  document.querySelector('main').hidden=true;
  el('result').textContent=message;
  summary();
}
function render() {
  const q=el('search').value.trim().toLowerCase();
  shown=items.filter(x=>(!el('kind').value||x.kind===el('kind').value)&&
    (x.name+' '+x.host).toLowerCase().includes(q));
  const ids=new Set(shown);
  for(const it of selected) if(!ids.has(it)) selected.delete(it);
  el('rows').replaceChildren(...shown.map(x=>{
    const row=document.createElement('label'),check=document.createElement('input');
    check.type='checkbox';check.checked=selected.has(x);
    check.onchange=()=>{if(check.checked)selected.add(x);else selected.delete(x);summary()};
    const name=document.createElement('span'),meta=document.createElement('small');
    name.textContent=x.name;meta.textContent=x.host;row.title=x.kind+' · '+x.host+' · '+x.name;
    row.append(check,name,meta);return row;
  }));
  summary();
}
function summary(){
  const magnet=[...selected].some(x=>x.kind==='Magnet');
  el('count').textContent=selected.size+' selected / '+shown.length;
  el('send').textContent=magnet?'Review magnet':'Send to LinkGrabber';
  el('send').disabled=!enabled||!connected||busy||!selected.size||(magnet&&selected.size!==1);
}
async function currentTab() {
  if (tab?.id!=null) {
    const fresh=await api.tabs.get(tab.id).catch(()=>undefined);
    if (fresh) tab=fresh;
  } else {
    const [fresh]=await api.tabs.query({currentWindow:true,active:true}).catch(()=>[]);
    if (fresh) tab=fresh;
  }
  return tab;
}
async function collect(scan,explicit=[],fallbackUrl='') {
  try {
    const pageUrl=(typeof tab?.url==='string'&&tab.url)?tab.url:(!scan?fallbackUrl:'');
    if(!enabled||!tab||tab.incognito||!/^https?:\/\//.test(pageUrl)||ignored(new URL(pageUrl).hostname))
      throw Error();
    const urls=scan?(await api.scripting.executeScript({target:{tabId:tab.id},args:[Maglev.extensions],func:(exts)=>{
      const out=[],seen=new Set(),enc=new TextEncoder();
      let bytes=0,n=0;
      const walker=document.createTreeWalker(document,NodeFilter.SHOW_ELEMENT);
      while(walker.nextNode() && ++n<=25000 && out.length<500){
        const e=walker.currentNode;
        if(!e.matches('a[href],img[src],audio[src],video[src],source[src]'))continue;
        const raw=e.href||e.currentSrc||e.src;
        if(typeof raw!=='string'||!raw||raw.length>8192||/[\s\\\u0000-\u001f\u007f\u202a-\u202e\u2066-\u2069]/u.test(raw))continue;
        let u;
        try {u=new URL(raw);} catch {continue;}
        let key=raw;
        if(u.protocol==='magnet:'){
          const xts=u.searchParams.getAll('xt');
          const btih=xts.filter(x=>/^urn:btih:/i.test(x));
          if(!btih.length||!btih.every(x=>/^urn:btih:([a-f0-9]{40}|[a-z2-7]{32})$/i.test(x)))continue;
        } else if(u.protocol==='http:'||u.protocol==='https:'){
          if(u.username||u.password||raw.includes('#'))continue;
          const leaf=u.pathname.split('/').pop();
          const dot=leaf.lastIndexOf('.');
          const ext=dot>0&&dot<leaf.length-1?leaf.slice(dot+1).toLowerCase():'';
          if(!exts.includes(ext))continue;
          key=u.href;
        } else continue;
        if(seen.has(key))continue;
        const len=enc.encode(raw).length;
        if(len>8192||bytes+len>128000)continue;
        seen.add(key);
        bytes+=len;
        out.push(raw);
      }
      return out;
    }}))[0].result:explicit;
    const skip=Maglev.parseExtensions(el('extensions').value);
    const seen=new Set();
    items=[];
    for(const url of urls){
      const x=Maglev.classify(url,!scan);
      if(!x||seen.has(x.url)||ignored(x.host)||(x.ext&&skip.includes(x.ext)))continue;
      seen.add(x.url);items.push(x);
      if(items.length===100)break;
    }
    selected.clear();
    if(items.length===1)selected.add(items[0]);
    const kinds=Array.from(new Set(items.map(x=>x.kind)));
    el('kind').replaceChildren(new Option('All ('+items.length+')',''),...kinds.map(k=>
      new Option(k+' ('+items.filter(x=>x.kind===k).length+')',k)));
    el('search').value='';
    document.querySelector('main').hidden=false;
    el('result').textContent=items.length?'':'No eligible links found.';
    render();
  } catch {clearResults('Page unavailable, restricted or excluded.');}
}
async function connect(){
  connected=false;
  const status=enabled?await Maglev.send('status'):'Integration disabled';
  if(typeof status==='object'){
    connected=true;el('status').textContent='Connected · '+status.version;
    el('stats').textContent='HTTP · '+status.active+' active · '+status.queued+' queued · '+(status.bps/1000).toFixed(1)+' kB/s';
  } else {el('status').textContent=status;el('stats').textContent='';}
  el('focus').disabled=!connected;el('scan').disabled=el('current').disabled=!enabled;summary();
}
async function takePending(hashId) {
  const all=await api.storage.session.get(null);
  const now=Date.now();
  const toRemove=[];
  let match;
  for(const [k,v] of Object.entries(all)){
    if(k==='pending'){toRemove.push(k);continue;}
    if(!k.startsWith('pending:'))continue;
    const expired=!v||typeof v.at!=='number'||now-v.at>60000;
    if(hashId && k==='pending:'+hashId){
      toRemove.push(k);
      if(!expired && v.id===hashId) match=v;
    } else if(expired){
      toRemove.push(k);
    }
  }
  if(toRemove.length) await api.storage.session.remove(toRemove);
  return match;
}
el('send').onclick=async()=>{
  if(el('send').disabled)return;
  busy=true;summary();
  try {
    const chosen=[...selected];
    const op=chosen[0].kind==='Magnet'?'magnet':'stage';
    const r=await Maglev.send(op,chosen.map(x=>x.url));
    el('result').textContent=typeof r==='string'?r:r.added+' staged · '+r.duplicates+' duplicates · '+r.rejected+' rejected';
  } finally {
    busy=false;summary();
  }
};
el('focus').onclick=async()=>{const r=await Maglev.send('focus');if(typeof r==='string')el('result').textContent=r;};
el('current').onclick=async()=>{await currentTab();await collect(false,tab?.url?[tab.url]:[]);};
el('scan').onclick=async()=>{await currentTab();await collect(true);};
el('all').onclick=()=>{shown.forEach(x=>selected.add(x));render()};
el('none').onclick=()=>{selected.clear();render()};
el('search').oninput=el('kind').onchange=render;
for(const id of ['enabled','exclude','extensions'])el(id).onchange=async()=>{
  enabled=el('enabled').checked;
  clearResults('');
  await api.storage.local.set({disabled:!enabled,exclude:el('exclude').value,extensions:el('extensions').value});
  await connect();
};
(async()=>{
 const prefs=await api.storage.local.get(['disabled','exclude','extensions']);
 enabled=el('enabled').checked=!prefs.disabled;
 el('exclude').value=prefs.exclude||'';el('extensions').value=prefs.extensions||'';
 await connect();
 if(location.hash){
   const pending=await takePending(location.hash.slice(1));
   if(!pending){clearResults('This review request expired or was already used.');return;}
   tab=await api.tabs.get(pending.tab).catch(()=>undefined);
   if(tab?.incognito){clearResults('Page unavailable, restricted or excluded.');return;}
   const clickUrl=typeof pending.pageUrl==='string'?pending.pageUrl:'';
   const clickOrigin=urlOrigin(clickUrl)||(typeof pending.origin==='string'?pending.origin:'');
   const liveReadable=typeof tab?.url==='string'&&tab.url.length>0;
   if(liveReadable&&(!clickOrigin||urlOrigin(tab.url)!==clickOrigin)){
     clearResults('Page changed since menu click. Reopen from the page.');
     return;
   }
   const isScan=typeof pending.scan==='boolean'?pending.scan:!pending.urls?.length;
   await collect(isScan,pending.urls||[],clickUrl);
 }else {
   await takePending('');
   [tab]=await api.tabs.query({currentWindow:true,active:true});
 }
})().catch(()=>clearResults('Reopen the extension on a regular web page.'));
