// Exercise the curated room with muted audio. No device output is required.
const { chromium } = require('../../desktop/node_modules/playwright');
const assert = require('node:assert/strict');
const { pathToFileURL } = require('node:url');

(async () => {
  const browser = await chromium.launch({args:['--mute-audio']});
  try {
    const page = await browser.newPage({hasTouch:true});
    page.setDefaultTimeout(5000);
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    const url=new URL(process.argv[2] || pathToFileURL('reference/index.html'));
    const el=id=>page.locator('#'+id);
    const ready=()=>page.waitForFunction(()=>audio.readyState>=2 && !audio.error);
    const playing=()=>page.waitForFunction(()=>!audio.paused && audio.readyState>=2 && audio.currentTime>0);
    const pick=async(group,index)=>{
      await el('change').tap();
      await el('group').selectOption({label:group});
      await page.locator('#choices button').nth(index).click();
      await ready();
      assert(!await el('picker').isVisible());
    };
    await page.goto(url.href);
    await ready();
    assert(await page.evaluate(()=>audio.paused && audio.volume===.25));
    assert(!await el('picker').isVisible());
    const active=await page.evaluate(()=>item.key);
    if(await page.evaluate(()=>music.some(row=>row.key==='direct'))){
      assert.equal(active,'direct');
      assert(await page.evaluate(()=>audio.src.endsWith('/Burea-6-Native.wav')));
    }
    await el('change').click();
    assert(await el('picker').isVisible());
    await el('close').tap();
    assert(!await el('picker').isVisible());

    await el('volume').press('Home');
    assert.equal(await page.evaluate(()=>audio.volume),0);
    await el('seek').press('PageUp');
    const start=await page.evaluate(()=>audio.currentTime);
    assert(start>0);
    await el('loop').tap();
    assert.equal(await el('loop').getAttribute('aria-pressed'),'true');
    await el('play').click();
    await playing();
    await page.evaluate(()=>audio.currentTime=loopStart+3.91);
    await page.waitForFunction(t=>audio.currentTime>=t && audio.currentTime<t+.6,start);
    if(await el('switches').isVisible()){
      await el('b').tap();
      await playing();
      assert(await page.evaluate(t=>side===1 && audio.currentTime>=t &&
        audio.currentTime<t+4 && audio.src.endsWith(current().url),start));
      await el('play').click();
      await el('a').click();
      await ready();
      assert(await page.evaluate(()=>audio.paused && side===0));
    }else await el('play').click();
    await el('loop').tap();
    assert.equal(await el('loop').getAttribute('aria-pressed'),'false');
    await page.setViewportSize({width:360,height:640});
    const groups=await page.evaluate(()=>Array.from(document.querySelectorAll('#group option'),o=>o.label));
    for(const group of groups.filter(name=>!name.endsWith(' · Stops') && name!=='Saved')){
      await el('change').tap();
      await el('group').selectOption({label:group});
      const count=await page.locator('#choices button').count();
      await page.keyboard.press('Escape');
      for(let i=0;i<count;i++){
        await pick(group,i);
        assert(await page.evaluate(()=>audio.paused && audio.src.endsWith(current().url)));
        assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
        if(await el('switches').isVisible()){
          await el('b').tap();
          await ready();
          assert(await page.evaluate(()=>audio.paused && side===1 && audio.src.endsWith(current().url)));
        }
      }
    }
    const stops=groups.find(g=>g.endsWith(' · Stops'));
    await pick(stops,0);
    assert(!await el('switches').isVisible());
    const stop=await page.evaluate(()=>audio.src);
    await el('save').tap();
    await page.reload();
    await pick('Saved',0);
    assert.equal(await page.evaluate(()=>audio.src),stop);
    await el('save').tap();
    await el('change').tap();
    await el('group').selectOption({label:'Saved'});
    assert.equal(await page.locator('#choices button').count(),0);
    await el('close').click();

    for(const key of await page.evaluate(()=>[...new Set(music.map(m=>m.key))])){
      url.searchParams.set('piece',key);
      await page.goto(url.href);
      await ready();
      assert(await page.evaluate(key=>item.key===key && audio.paused,key));
      if(key.startsWith('direct')){
        await el('b').click();
        await ready();
        assert(await page.evaluate(key=>audio.paused && audio.src.endsWith(
          key==='direct-pitea'?'Pitea-6-Direct.wav':'Burea-6-Direct.wav'),key));
      }
    }
    if(await page.evaluate(()=>music.some(row=>row.key==='widor' && row.labels[1]==='GrandOrgue'))){
      url.search='?piece=widor&pair=engines';
      await page.goto(url.href);
      await el('b').tap();
      await ready();
      assert(await page.evaluate(()=>audio.src.endsWith('Burea-6-GO.wav') && audio.paused));
    }
    assert.deepEqual(errors,[]);
    console.log('Listening controls passed with muted Chromium');
  } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exitCode=1});
