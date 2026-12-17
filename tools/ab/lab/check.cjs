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
