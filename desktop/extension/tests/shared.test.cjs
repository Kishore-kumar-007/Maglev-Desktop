const {test}=require('node:test');
const assert=require('node:assert/strict');
require('../src/shared.js');
test('no active content, credentials, private fragments or manifests',()=>{
  for(const raw of ['javascript:alert(1)','file:///a.zip','blob:https://a/b','https://a:b@test/a.zip','https://test/a.zip#key','https://test/a.ts','https://test/x.mpd','https://test/a.zip\nhttps://other']){
    assert.equal(Maglev.classify(raw,true),undefined);
  }
});
test('classification preserves distinct queries without displaying them',()=>{
  const a=Maglev.classify('https://example.invalid/manual.pdf?token=a');
  const b=Maglev.classify('https://example.invalid/manual.pdf?token=b');
  assert.notEqual(a.url,b.url);assert.equal(a.name,'manual.pdf');
  assert.equal(a.kind,'Document');
  assert.equal(Maglev.classify('magnet:?xt=urn:btih:'+'a'.repeat(40)).kind,'Magnet');
});
test('limit enforced before messaging',async()=>{
  assert.match(await Maglev.send('stage',Array(101).fill('https://test/a.zip'),'batch'),/fewer/);
});
test('extensionless URLs are not misclassified or dropped as playlists',()=>{
  assert.equal(Maglev.classify('https://example.invalid/zip',false),undefined);
  const z=Maglev.classify('https://example.invalid/zip',true);
  assert.equal(z.kind,'Link');assert.equal(z.ext,'');
  const m=Maglev.classify('https://example.invalid/m3u8',true);
  assert.equal(m.kind,'Link');assert.equal(m.ext,'');
  assert.equal(Maglev.classify('https://example.invalid/stream.m3u8',true),undefined);
  const d=Maglev.classify('https://example.zip/',true);
  assert.equal(d.kind,'Link');assert.equal(d.ext,'');
});
test('leading dots in ignore extensions are stripped',()=>{
  assert.deepEqual(Maglev.parseExtensions('.zip  PDF .tar.gz .'),['zip','pdf','tar.gz']);
});
test('uppercase and invalid magnets handled consistently',()=>{
  const upper='MAGNET:?xt=URN:BTIH:'+'A'.repeat(40);
  const parsed=Maglev.classify(upper);
  assert.equal(parsed.kind,'Magnet');
  assert.equal(parsed.name,'Magnet · '+'A'.repeat(40));
  const b32='magnet:?xt=URN:BTIH:'+'A'.repeat(32);
  assert.equal(Maglev.classify(b32).kind,'Magnet');
  assert.equal(Maglev.classify('magnet:?xt=urn:btih:bad'),undefined);
  assert.equal(Maglev.classify('magnet:?xt=urn:btih:bad&xt=urn:btih:'+'a'.repeat(40)),undefined);
  assert.equal(Maglev.classify('magnet:?xt=urn:sha1:'+'a'.repeat(40)),undefined);
});
test('UTF-8 byte budget skips oversized URLs and keeps trailing shorter URLs',()=>{
  const base='https://example.invalid/';
  const big=i=>base+String(i).padStart(2,'0')+'-'+'x'.repeat(8100-base.length-3);
  const urls=Array.from({length:16},(_,i)=>big(i));
  const tail='https://example.invalid/short-tail.zip';
  urls.push(urls[0],tail);
  const fitted=Maglev.fitByteBudget(urls,8192,128000,500);
  assert.equal(fitted.length,16);
  assert.equal(fitted.includes(tail),true);
  assert.equal(fitted.includes(big(15)),false);
  // Multi-byte UTF-8 URL under UTF-16 length cap but over UTF-8 byte cap is skipped
  const utf8Over=base+'\u20ac'.repeat(3000);
  assert.equal(utf8Over.length<=8192,true);
  assert.deepEqual(Maglev.fitByteBudget([utf8Over,tail],8192,128000,500),[tail]);
});
test('extractSelection trims/filters tokens without slicing URLs mid-query',()=>{
  const prose=Array.from({length:120},(_,i)=>'word'+i).join(' ');
  const tail='https://example.invalid/file.zip?token=abcdef';
  const result=Maglev.extractSelection(`  \n${prose}\t${tail}\n${tail}\n`);
  assert.deepEqual(result,[tail]);
  const huge='https://example.invalid/'+'a'.repeat(8200)+'?q=1';
  assert.deepEqual(Maglev.extractSelection(huge+' '+tail),[tail]);
});
