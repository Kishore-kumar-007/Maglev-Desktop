'use strict';
const el=id=>document.getElementById(id);
let tab,items=[],shown=[],enabled=false,connected=false,busy=false;
const selected=new Set();
function ignored(host) {
  return el('exclude').value.toLowerCase().split(/\s+/).some(x=>x && (host===x || host.endsWith('.'+x)));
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
async function collect(scan,explicit=[]) {
  try {
    if(!enabled||!tab||tab.incognito||!/^https?:\/\//.test(tab.url)||ignored(new URL(tab.url).hostname))
      throw Error();
    const urls=scan?(await api.scripting.executeScript({target:{tabId:tab.id},func:()=>{
      const out=[];let bytes=0,n=0;
      const walker=document.createTreeWalker(document,NodeFilter.SHOW_ELEMENT);
      while(walker.nextNode() && ++n<=25000 && out.length<500){
        const e=walker.currentNode;
        if(!e.matches('a[href],img[src],audio[src],video[src],source[src]'))continue;
        const url=e.href||e.currentSrc||e.src;
        if(typeof url==='string'&&url.length<=8192&&(bytes+=url.length)<=128000)out.push(url);
      }
      return out;
    }}))[0].result:explicit;
    const skip=el('extensions').value.toLowerCase().split(/\s+/).filter(Boolean);
    const seen=new Set();
    items=[];
    for(const url of urls){
      const x=Maglev.classify(url,!scan);
      if(!x||seen.has(x.url)||ignored(x.host)||skip.includes(x.ext))continue;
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
  } catch {el('result').textContent='Page unavailable, restricted or excluded.';}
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
el('send').onclick=async()=>{
  if(el('send').disabled)return;
  busy=true;summary();
  const links=[...selected].map(x=>x.url);
  const r=await Maglev.send(links[0].startsWith('magnet:')?'magnet':'stage',links);
  el('result').textContent=typeof r==='string'?r:r.added+' staged · '+r.duplicates+' duplicates · '+r.rejected+' rejected';
  busy=false;summary();
};
el('focus').onclick=async()=>{const r=await Maglev.send('focus');if(typeof r==='string')el('result').textContent=r;};
el('current').onclick=()=>collect(false,[tab?.url]);
el('scan').onclick=()=>collect(true);
el('all').onclick=()=>{shown.forEach(x=>selected.add(x));render()};
el('none').onclick=()=>{selected.clear();render()};
el('search').oninput=el('kind').onchange=render;
for(const id of ['enabled','exclude','extensions'])el(id).onchange=async()=>{
  enabled=el('enabled').checked;
  selected.clear();document.querySelector('main').hidden=true;
  await api.storage.local.set({disabled:!enabled,exclude:el('exclude').value,extensions:el('extensions').value});
  await connect();
};
(async()=>{
 const prefs=await api.storage.local.get(['disabled','exclude','extensions']);
 enabled=el('enabled').checked=!prefs.disabled;
 el('exclude').value=prefs.exclude||'';el('extensions').value=prefs.extensions||'';
 await connect();
 if(location.hash){
   const {pending}=await api.storage.session.get('pending');
   if(!pending||pending.id!==location.hash.slice(1)||Date.now()-pending.at>60000)return;
   await api.storage.session.remove('pending');
   tab=await api.tabs.get(pending.tab);
   await collect(!pending.urls.length,pending.urls);
 }else [tab]=await api.tabs.query({currentWindow:true,active:true});
})().catch(()=>el('result').textContent='Reopen the extension on a regular web page.');
