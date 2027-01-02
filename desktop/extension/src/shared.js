globalThis.api = globalThis.browser ?? globalThis.chrome;
globalThis.Maglev = (() => {
  const groups = {
    Archive: 'zip 7z tar gz xz bz2 rar', Image: 'jpg jpeg png avif gif webp',
    Audio: 'mp3 wav flac m4a ogg opus', Video: 'mp4 webm mkv mov avi',
    Document: 'pdf epub doc docx csv xlsx', Disk: 'iso img', Installer: 'exe msi deb rpm appimage apk',
    Torrent: 'torrent', File: 'bin'
  };
  function classify(raw, explicit = false) {
    try {
      if (!raw || raw.length > 8192 || /[\s\\\u0000-\u001f\u007f\u202a-\u202e\u2066-\u2069]/u.test(raw)) return;
      const u = new URL(raw);
      if (u.protocol === 'magnet:' && /^urn:btih:([a-f0-9]{40}|[a-z2-7]{32})$/i.test(u.searchParams.get('xt')))
        return {url:raw, name:'Magnet · '+u.searchParams.get('xt').slice(9),host:'BitTorrent',kind:'Magnet'};
      if (!/^https?:\/\//i.test(raw) || u.username || u.password || raw.includes('#')) return;
      const name = u.pathname.split('/').pop() || u.hostname;
      const ext = name.split('.').pop().toLowerCase();
      if (['m4s','ts','cmfa','cmfv','m3u8','mpd'].includes(ext)) return;
      const kind = Object.keys(groups).find(k=>groups[k].split(' ').includes(ext));
      if (kind || explicit) return {url:u.href,host:u.hostname,name:name.slice(0,140),kind:kind||'Link',ext};
    } catch {}
  }
  async function send(op, links=[], id=crypto.randomUUID()) {
    const req={v:1,id,op,links};
    if (links.length>100 || new TextEncoder().encode(JSON.stringify(req)).length>120000)
      return 'Select fewer links (100 links or 120 kB maximum).';
    try {
      const response=await api.runtime.sendNativeMessage('org.maglev.desktop',req);
      if (response?.v!==1 || response.id!==id) return 'Incompatible native host';
      if(response.status==='ok') return response;
      return ({disconnected:'Disconnected · open Maglev and enable browser integration',disabled:'Integration disabled',
        review_requested:'Magnet review requested', unsupported:'Desktop integration unavailable',
        starting:'Desktop starting',version_mismatch:'Protocol version mismatch',stage_failed:'Could not save links'})[response.status]||'Request rejected';
    } catch (error) {
      return /not found|no such native|not registered/i.test(error.message) ? 'Native host missing' : 'Native host unavailable · check registration';
    }
  }
  return {classify,send};
})();
