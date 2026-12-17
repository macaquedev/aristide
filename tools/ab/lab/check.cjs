// Local fixture test. Always mute Chromium, even during explicit play actions.
const {chromium}=require('../../../desktop/node_modules/playwright');
const assert=require('node:assert/strict');
const {pathToFileURL}=require('node:url');
const url=process.argv[2]||pathToFileURL('reference/index.html').href;
(async()=>{
 const b=await chromium.launch({args:['--mute-audio']});
 try{
  const p=await b.newPage({hasTouch:true,viewport:{width:1080,height:800}});
  p.setDefaultTimeout(6000);
  const errors=[];
  p.on('pageerror',e=>errors.push(e.message));
  p.on('dialog',async d=>{errors.push(d.message());await d.dismiss()});
  await p.goto(url);
  await p.getByText('Blind tests',{exact:true}).click();
  if(await p.evaluate(()=>music.length>0)){
   await p.waitForFunction(()=>players.A.duration>30&&players.B.duration===players.A.duration);
   assert(await p.evaluate(()=>study.value==='concert'&&!active&&music.length===6));
   await p.screenshot({path:'/tmp/music-desktop.png'});
   await p.click('#programme summary');
   assert(await p.evaluate(()=>$('#stops').textContent.includes('Pedal')&&$('#references a').href.includes('JSBach')));
   await p.click('#programme summary');
   for(const id of await p.evaluate(()=>music)){
    await p.selectOption('#track',id);
    await p.waitForFunction(()=>Object.values(players).every(a=>a.duration===Number(seek.max)&&a.paused));
    assert(await p.evaluate(()=>players.A.src!==players.B.src&&players[x].src===players.X.src));
   }
   await p.click('#next');
   assert(await p.evaluate(()=>track.value===music[0]));
   if(await p.locator('#study option[value=blend]').count()){
    for(const name of ['blend','slow']){
     await p.selectOption('#study',name);
     const ids=await p.evaluate(()=>eligible(study.value));
     assert.equal(ids.length,name==='slow'?2:6);
     for(const id of ids){
      await p.selectOption('#track',id);
      await p.waitForFunction(()=>players.A.duration===Number(seek.max)&&players.B.duration===Number(seek.max));
      assert(await p.evaluate(()=>['A','B'].every(k=>players[k].src.endsWith('Tight.wav')===(names[k]==='Tighter tuning'))));
      if(id==='music0'||id==='music6'){
       await p.getByRole('button',{name:'High D',exact:true}).tap();
       assert(await p.evaluate(()=>Math.abs(Number(seek.value)-(track.value==='music0' ? 0.95 : 1.8)*(study.value==='slow'?2:1))<.01));
      }
      await p.locator('[data-at]').last().tap();
      assert(await p.evaluate(()=>Math.abs(Number(seek.value)-Number(seek.max)+7)<.01));
     }
    }
   }
   if(await p.locator('#study option[value=release]').count()){
    await p.selectOption('#study','release');
    for(const id of await p.evaluate(()=>music)){
     await p.selectOption('#track',id);
     await p.waitForFunction(()=>players.A.duration===Number(seek.max)&&players.B.duration===Number(seek.max));
     assert(await p.evaluate(()=>['A','B'].every(k=>players[k].src.endsWith(names[k]==='Recorded pitch'?'-Unbent.wav':'-Still.wav'))));
    }
    await p.click('#next');
   }
   for(const name of ['space','pressure','colour','concert']){
    await p.selectOption('#study',name);
    assert(await p.evaluate(()=>players.A.src!==players.B.src&&track.value===music[0]));
   }
   await p.setViewportSize({width:390,height:844});
   await p.screenshot({path:'/tmp/music-mobile.png',fullPage:true});
   for(const button of await p.locator('[data-at]').all()){
    await button.tap();
    assert(await p.evaluate(at=>Math.abs(Number(seek.value)-at)<.01,Number(await button.getAttribute('data-at'))));
   }
   for(const key of 'ABX'){
    await p.tap('[data-source='+key+']');
    await p.waitForFunction(k=>heard.has(k)&&current().currentTime>30,key);
   }
   await p.tap('#pause');
   for(const k of ['A','B','=']){
    await p.tap('[data-real="'+k+'"]');
    assert(await p.evaluate(k=>real===k,k));
   }
   await p.tap('[data-guess=A]');
   await p.tap('[data-prefer=B]');
   await p.tap('#reveal');
   assert(await p.evaluate(()=>log[0].realism==='Tie'&&log[0].preference===names.B));
   await p.tap('[data-page=results]');
   assert(await p.evaluate(()=>$('#history').textContent.includes('Tie')));
   await p.tap('[data-page=report]');
   const links=await p.locator('#pieces button').all();
   assert.equal(links.length,6);
   for(const [i,button] of links.entries()){
    await button.tap();
    assert(await p.evaluate(i=>track.value===music[i]&&!$('#listen').hidden,i));
    await p.tap('[data-page=report]');
   }
   // Start the diagnostic checks with fresh storage in this temporary browser.
   await p.evaluate(()=>localStorage.clear());
   await p.setViewportSize({width:1080,height:800});
   await p.goto(new URL('?study=go&track=8',p.url()).href);
  }
  await p.waitForFunction(()=>players.A.duration===19&&players.B.duration===19);
  assert(await p.evaluate(()=>!active&&volume.value==='0.2'&&Object.values(players).every(a=>a.paused)));
  assert(await p.isDisabled('#reveal'));
  assert(await p.evaluate(()=>players[x].src===players.X.src&&players.A.src!==players.B.src));
  await p.screenshot({path:'/tmp/abx-desktop.png'});
  await p.click('[data-at="6.6"]');
  const play=async k=>{
   await p.tap('[data-source='+k+']');
   await p.waitForFunction(id=>heard.has(id)&&active===id&&!current().paused,k);
  };
  await play('A');
  await p.waitForFunction(()=>current().currentTime>6.65);
  await play('B');
  assert(await p.evaluate(()=>current().currentTime>=6.65&&players.A.paused));
  await p.click('#pause');
  await p.locator('#volume').press('ArrowRight');
  assert(await p.evaluate(()=>current().paused&&Math.abs(current().volume-.21*current().gain)<1e-6));
  for(const t of [0,2.05,3.2,6.6,12]){
   await p.click('[data-at="'+t+'"]');
   await p.waitForFunction(t=>Math.abs(current().currentTime-t)<.01,t);
  }
  await p.locator('#seek').press('Home');
  await p.click('#pause');
  await p.waitForFunction(()=>!current().paused&&current().currentTime<2);
  await play('X');
  await p.click('[data-page=report]');
  assert(await p.evaluate(()=>!current().paused));
  await p.selectOption('#explore','room');
  assert.equal(await p.locator('#changes button').count(),32);
  await p.screenshot({path:'/tmp/abx-report.png'});
  await p.click('[data-page=listen]');
  await p.click('[data-source=X]');
  assert(await p.evaluate(()=>current().paused));
  for(const k of ['A','B','?']){
   await p.click('[data-guess="'+k+'"]');
   assert(await p.evaluate(k=>guess===k,k));
  }
  assert(await p.isDisabled('#reveal'));
  for(const k of ['A','B','=']){
   await p.click('[data-prefer="'+k+'"]');
   assert(await p.evaluate(k=>prefer===k,k));
  }
  await p.click('#reveal');
  assert(await p.evaluate(()=>log.length===1&&log[0].guess==='?'&&log[0].preference==='Neither'&&$('#verdict').textContent.includes('X was '+x)));
  await p.screenshot({path:'/tmp/abx-reveal.png',fullPage:true});
  await p.click('[data-page=results]');
  const download=p.waitForEvent('download');
  await p.click('#save');
  assert.equal((await download).suggestedFilename(),'aristide-listening.json');
  await p.reload();
  await p.waitForFunction(()=>log.length===1);
  await p.click('#next');
  assert(await p.evaluate(()=>track.value!=='8'&&!heard.size));
  await p.selectOption('#study','expression');
  assert.equal(await p.locator('#track option').count(),20);
  await p.selectOption('#track','21');
  await p.setViewportSize({width:390,height:844});
  await play('A');
  await p.screenshot({path:'/tmp/abx-touch.png',fullPage:true});
  await p.tap('#again');
  assert(await p.evaluate(()=>!active&&!heard.size&&track.value==='21'&&document.body.scrollWidth<=innerWidth));
  await p.tap('[data-page=report]');
  await p.selectOption('#explore','pitch');
  await p.locator('#changes button').last().tap();
  assert(await p.evaluate(()=>study.value==='pitch'&&track.value==='32'&&!$('#listen').hidden));
  await p.locator('nav a').tap();
  await p.waitForSelector('#title');
  assert.deepEqual(errors,[]);
  console.log('Blind tests passed',url);
 }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
