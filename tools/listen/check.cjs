// Run from the repo root after building the local listening collection.
// Uses the desktop workspace's existing Playwright installation.
const { chromium } = require('../../desktop/node_modules/playwright');
const assert = require('node:assert/strict');
const { pathToFileURL } = require('node:url');

(async () => {
  const browser = await chromium.launch({args:['--mute-audio']});
  try {
    const page = await browser.newPage({hasTouch:true});
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on('pageerror', e=>errors.push(e.message));
    const url = process.argv[2] || pathToFileURL('reference/index.html').href;
    await page.goto(url);
    const button = name => page.getByRole('button',{name,exact:true});
    const started = () => page.waitForFunction(()=>!audio.paused && audio.currentTime>0);
    await page.waitForFunction(()=>audio.duration === 58);
    assert(await page.evaluate(()=>audio.paused && audio.volume === 0.25));
    await button('Play').click();
    await started();
    await button('Pause').click();
    await page.locator('#seek').press('End');
    await page.waitForFunction(()=>audio.currentTime>57);
    await button('Next recording').click();
    await page.waitForFunction(()=>audio.duration === 19 && audio.currentTime>0);
    await button('Pause').click();
    await page.locator('#seek').press('Home');
    await page.locator('#seek').press('PageUp');
    const t = await page.evaluate(()=>audio.currentTime);
    assert(t>1);
    await button('B · Solignac').click();
    await page.waitForFunction(t=>audio.readyState>=2 && audio.paused && Math.abs(audio.currentTime-t)<0.05,t);
    await button('Play').click();
    await button('A · GrandOrgue demo').click();
    await started();
    assert(await page.evaluate(()=>audio.currentTime>=1 && clips[current].organ==='GrandOrgue demo'));
    await button('Previous recording').click();
    await page.waitForFunction(()=>audio.duration===58);
    await page.locator('#advance').check();
    await page.evaluate(()=>audio.currentTime=57.95);
    await page.waitForFunction(()=>audio.duration===19 && !audio.paused);
    await page.locator('#advance').uncheck();
    await page.locator('#volume').press('Home');
    assert.equal(await page.evaluate(()=>audio.volume),0);
    await button('Studies').click();
    for(const row of await page.locator('#rows .row').all()){
      for(const b of await row.getByRole('button').all()){
        await b.click();
        await started();
        assert.equal(await page.locator('#rows [aria-pressed=true]').count(),1);
      }
    }
    await button('Stops').click();
    await page.getByLabel('Organ',{exact:true}).selectOption('Solignac');
    assert.equal(await page.locator('.track').count(),9);
    await page.locator('.track').first().click();
    await started();
    await page.locator('[aria-label^="Save "]').first().click();
    await page.reload();
    await page.setViewportSize({width:360,height:760});
    await button('Saved').tap();
    assert.equal(await page.locator('.track').count(),1);
    await page.locator('.track').tap();
    await started();
    await page.locator('[aria-label^="Remove "]').tap();
    assert.equal(await page.locator('.track').count(),0);
    await button('Compare').tap();
    await button('Bourdon 8′ · Solignac').tap();
    await started();
    assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    await button('Pause').tap();
    if(await button('Music').count()){
      await button('Music').tap();
      assert(await page.locator('#rows .row').first().isVisible());
      const bach=new URL(url);
      if(await button('Solignac · Plein jeu').count()){
        bach.searchParams.set('piece','542');
        await page.goto(bach.href);
        await page.waitForFunction(()=>audio.duration>40 && audio.paused);
        assert(await page.evaluate(()=>audio.src.endsWith('Solignac-Foundations.wav')));
        await page.evaluate(()=>audio.currentTime=13);
        await button('Play').tap();
        await started();
        await button('B · Plein jeu').tap();
        await page.waitForFunction(()=>audio.src.endsWith('Solignac-PleinJeu.wav') &&
          audio.readyState>=2 && audio.currentTime>=13 && !audio.paused);
        assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
        await button('A · 8′ + 4′').tap();
        await page.waitForFunction(()=>audio.src.endsWith('Solignac-Foundations.wav') && audio.currentTime>=13);
      }
      for(const b of await page.locator('#rows button').all()){
        if(await b.getAttribute('aria-pressed')==='true')continue;
        await page.evaluate(()=>audio.currentTime=13);
        const previous=await page.evaluate(()=>queue[index].work);
        await b.tap();
        await started();
        assert.equal(await b.getAttribute('aria-pressed'),'true');
        assert(await page.evaluate(previous=>queue[index].work===previous?
          audio.currentTime>=13:audio.currentTime<3,previous));
        assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
      }
      for(const key of await page.evaluate(()=>[...new Set(music.map(m=>m.key))])){
        bach.searchParams.set('piece',key);
        await page.goto(bach.href);
        await page.waitForFunction(key=>queue[index].key===key && audio.paused && audio.duration>30,key);
        await page.locator('#switches button').last().click();
        await page.waitForFunction(()=>audio.paused && audio.readyState>=2 && side===1);
        await button('Play').click();
        await started();
        assert(await page.evaluate(()=>audio.src.endsWith(clips[queue[index].ids[1]].url)));
      }
    }
    assert.deepEqual(errors,[]);
    console.log('Listening controls passed with muted Chromium');
  } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exitCode=1});
