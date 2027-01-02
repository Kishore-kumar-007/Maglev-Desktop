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
menus.onClicked.addListener(async (item,tab)=>{
  if (!tab || tab.incognito || (await api.storage.local.get('disabled')).disabled) return;
  if (item.menuItemId==='open') {await Maglev.send('focus');return;}
  const urls=item.menuItemId==='scan'?[]:(item.linkUrl && item.menuItemId==='link'?item.linkUrl:
    item.menuItemId==='image'?item.srcUrl:(item.selectionText||'')).slice(0,120000).split(/\s+/).slice(0,100);
  const id=crypto.randomUUID();
  // Only extension pages can consume this one-use, memory-only review.
  await api.storage.session.set({pending:{id,urls,tab:tab.id,at:Date.now()}});
  await api.windows.create({type:'popup',url:chrome.runtime.getURL('popup.html#'+id),width:390,height:565});
});
