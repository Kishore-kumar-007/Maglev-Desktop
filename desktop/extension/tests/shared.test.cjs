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
