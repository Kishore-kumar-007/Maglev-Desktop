if (typeof importScripts==='function') importScripts('shared.js');
const menus=chrome.contextMenus;
chrome.runtime.onInstalled.addListener(()=>{
  menus.removeAll(()=>{
    for (const [id,title,contexts] of [
      ['link','Send link to Maglev for review',['link']],
      ['image','Download image with Maglev…',['image']],
      ['selection','Review selected links in LinkGrabber…',['selection']],
      ['scan','Inspect downloadable links…',['page']],
      ['open','Show Maglev Desktop',['page']]
    ]) menus.create({id,title,contexts,documentUrlPatterns:['http://*/*','https://*/*']});
  });
});
const PENDING_PREFIX='pending:';
const PENDING_TTL_MS=60000;
function validPageUrl(raw){
  if (typeof raw!=='string') return '';
  try {
    const u=new URL(raw);
    return u.protocol==='http:'||u.protocol==='https:'?u.href:'';
  } catch {return '';}
}
async function sweepPending(now=Date.now()){
  const all=await api.storage.session.get(null);
  const stale=Object.entries(all)
    .filter(([k,v])=>k==='pending'||(k.startsWith(PENDING_PREFIX)&&(!v||typeof v.at!=='number'||now-v.at>PENDING_TTL_MS)))
    .map(([k])=>k);
  if (stale.length) await api.storage.session.remove(stale);
}
menus.onClicked.addListener(async (item,tab)=>{
  if (!tab || tab.incognito || (await api.storage.local.get('disabled')).disabled) return;
  if (item.menuItemId==='open') {
    await Maglev.send('focus').catch(()=>{});
    return;
  }
  const isScan=item.menuItemId==='scan';
  let urls=[];
  if (item.menuItemId==='link') {
    if (typeof item.linkUrl==='string' && item.linkUrl.trim()) urls=[item.linkUrl.trim()];
  } else if (item.menuItemId==='image') {
    if (typeof item.srcUrl==='string' && item.srcUrl.trim()) urls=[item.srcUrl.trim()];
  } else if (item.menuItemId==='selection') {
    urls=Maglev.extractSelection(item.selectionText);
  }
  const now=Date.now();
  await sweepPending(now);
  const id=crypto.randomUUID();
  const key=PENDING_PREFIX+id;
  const pageUrl=validPageUrl(item.pageUrl)||validPageUrl(tab.url);
  let origin='';
  try {origin=pageUrl?new URL(pageUrl).origin:'';} catch {}
  // Only extension pages can consume this one-use, memory-only review.
  await api.storage.session.set({[key]:{id,urls,scan:isScan,tab:tab.id,pageUrl,origin,at:now}});
  try {
    await api.windows.create({type:'popup',url:chrome.runtime.getURL('popup.html#'+id),width:390,height:565});
  } catch {
    await api.storage.session.remove(key).catch(()=>{});
  }
});
