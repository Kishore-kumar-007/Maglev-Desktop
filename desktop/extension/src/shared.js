globalThis.api = globalThis.browser ?? globalThis.chrome;
globalThis.Maglev = (() => {
  const groups = {
    Archive: 'zip 7z tar gz xz bz2 rar', Image: 'jpg jpeg png avif gif webp',
    Audio: 'mp3 wav flac m4a ogg opus', Video: 'mp4 webm mkv mov avi',
    Document: 'pdf epub doc docx csv xlsx', Disk: 'iso img', Installer: 'exe msi deb rpm appimage apk',
    Torrent: 'torrent', File: 'bin'
  };
  const extensions = Object.values(groups).flatMap(s => s.split(' '));
  function parseExtensions(value) {
    return String(value || '').toLowerCase().split(/\s+/)
      .map(x => x.replace(/^\.+/, ''))
      .filter(Boolean);
  }
  function classify(raw, explicit = false) {
    try {
      if (typeof raw !== 'string' || !raw || raw.length > 8192 || /[\s\\\u0000-\u001f\u007f\u202a-\u202e\u2066-\u2069]/u.test(raw)) return;
      const u = new URL(raw);
      if (u.protocol === 'magnet:') {
        const xts = u.searchParams.getAll('xt');
        const btih = xts.filter(x => /^urn:btih:/i.test(x));
        if (btih.length && btih.every(x => /^urn:btih:([a-f0-9]{40}|[a-z2-7]{32})$/i.test(x)))
          return {url:raw, name:'Magnet · '+btih[0].slice(9), host:'BitTorrent', kind:'Magnet', ext:''};
        return;
      }
      if (!/^https?:\/\//i.test(raw) || u.username || u.password || raw.includes('#')) return;
      const leaf = u.pathname.split('/').pop();
      const dot = leaf.lastIndexOf('.');
      const ext = dot > 0 && dot < leaf.length - 1 ? leaf.slice(dot + 1).toLowerCase() : '';
      if (['m4s','ts','cmfa','cmfv','m3u8','mpd'].includes(ext)) return;
      const kind = Object.keys(groups).find(k => groups[k].split(' ').includes(ext));
      const name = leaf || u.hostname;
      if (kind || explicit) return {url:u.href, host:u.hostname, name:name.slice(0,140), kind:kind||'Link', ext};
    } catch {}
  }
  function fitByteBudget(urls, maxUrlLen = 8192, maxBytes = 128000, maxCount = 500) {
    const enc = new TextEncoder();
    const out = [];
    const seen = new Set();
    let bytes = 0;
    for (const raw of urls) {
      if (out.length >= maxCount) break;
      if (typeof raw !== 'string' || !raw || raw.length > maxUrlLen || seen.has(raw)) continue;
      const len = enc.encode(raw).length;
      if (len > maxUrlLen || bytes + len > maxBytes) continue;
      seen.add(raw);
      bytes += len;
      out.push(raw);
    }
    return out;
  }
  function extractSelection(text, maxCount = 100, maxUrlLen = 8192, maxBytes = 120000) {
    if (typeof text !== 'string') return [];
    const enc = new TextEncoder();
    const out = [];
    const seen = new Set();
    let bytes = 0;
    const re = /\S+/g;
    let m;
    while ((m = re.exec(text)) !== null) {
      const token = m[0];
      if (!/^(?:https?:|magnet:)/i.test(token) || token.length > maxUrlLen || seen.has(token)) continue;
      const len = enc.encode(token).length;
      if (len > maxUrlLen || bytes + len > maxBytes) continue;
      seen.add(token);
      bytes += len;
      out.push(token);
      if (out.length >= maxCount) break;
    }
    return out;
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
  return {classify,send,parseExtensions,fitByteBudget,extractSelection,extensions};
})();
