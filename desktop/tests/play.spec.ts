import { test, expect, type Page } from '@playwright/test';
import type { Stop } from '../src/api';

async function rig(page: Page, extraStops: Stop[] = []) {
  const requests: string[] = [];
  const state = {
    organ: 'Test organ', sample_end_fade: true,
    stops: [
      { id: 1, name: 'Bourdon', midx: 0, manual: 'Great', on: false, pitch: { native: 8, footage: null, cents: 0, gain: 0, own: false }, ranks: [{ id: 1, name: 'Bourdon' }] },
      { id: 2, name: 'Principal', midx: 1, manual: 'Pedal', on: false, pitch: { native: 16, footage: null, cents: 0, gain: 0, own: false }, ranks: [{ id: 2, name: 'Principal' }] },
      ...extraStops,
    ],
    manuals: [{ idx: 0, name: 'Great', pedal: false, held: [] }, { idx: 1, name: 'Pedal', pedal: true, held: [] }],
    couplers: [] as { idx: number; name: string; on: boolean; routes: { from: number }[] }[], trems: [], generals: [] as number[], setter: false, gain: 0.178,
    combinations: { matching_generals: [] as number[], divisionals: {}, matching_divisionals: {}, frame: 0, frames: 0 },
    library: [{ name: 'Test organ', path: '/fixtures/demo.organ' }],
    midi: { ports: [], manuals: [] },
  };
  await page.route('**/api/**', async route => {
    const url = new URL(route.request().url());
    if (route.request().method() === 'POST') {
      requests.push(url.pathname + url.search);
      if (url.pathname === '/api/sample_end_fade') state.sample_end_fade = url.searchParams.get('on') === '1';
      if (url.pathname === '/api/stop') state.stops.find(s => s.id === Number(url.searchParams.get('id')))!.on = url.searchParams.get('on') === '1';
      if (url.pathname === '/api/coupler') state.couplers[0].on = url.searchParams.get('on') === '1';
      if (url.pathname === '/api/cancel') state.stops.forEach(stop => { stop.on = false; });
      if (url.pathname === '/api/stepper') state.combinations.frame += url.searchParams.get('go') === 'next' ? 1 : -1;
      if (url.pathname === '/api/setter') state.setter = url.searchParams.get('on') === '1';
      if (url.pathname === '/api/general' && state.setter) { state.generals.push(Number(url.searchParams.get('n'))); state.setter = false; }
    }
    if (url.pathname === '/api/rule') {
      const stop = state.stops.find(s => s.id === Number(url.searchParams.get('stop')))!;
      return route.fulfill({ json: {
        stop: { id: stop.id, name: stop.name, manual: stop.manual, midx: stop.midx }, custom: false, voices: 1,
        stamps: [{ id: 'down', anchor: 'down', ms: 0 }, { id: 'up', anchor: 'up', ms: 0 }],
        events: [{ source: { stop: stop.id, rank: null }, cents: 0, level: 0, start: 'down', end: null }],
        sources: state.stops.map(s => ({ stop: s.id, name: s.name, manual: s.manual, midx: s.midx, ranks: s.ranks })),
      } });
    }
    await route.fulfill({ json: state });
  });
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Bourdon' })).toBeVisible();
  return { requests, state };
}

test('stop drawing and Set work on Play', { tag: '@smoke' }, async ({ page }) => {
  const { requests } = await rig(page);
  const stop = page.getByRole('button', { name: 'Bourdon' });
  await expect(stop).toHaveCSS('height', '36px');
  await stop.click();
  await expect(stop).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: 'Set', exact: true }).click();
  await page.getByRole('button', { name: 'General 1', exact: true }).click();
  await expect.poll(() => requests.includes('/api/general?n=1')).toBe(true);
  expect(requests.some(url => url.includes('recall=1'))).toBe(false);
});

test('density can override the pointer default and return to Auto', async ({ page }) => {
  await rig(page);
  for (const [label, height] of [['Comfortable', '60px'], ['Compact', '36px'], ['Auto', '36px']] as const) {
    await page.getByRole('button', { name: 'Settings' }).click();
    await page.getByRole('tab', { name: 'Appearance' }).click();
    await page.getByText(label, { exact: true }).click();
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Bourdon' })).toHaveCSS('height', height);
  }
  expect(await page.evaluate(() => localStorage.getItem('aristide-density'))).toBe('auto');
});

test('right-clicking a stop opens it in Organ, and Play is one tap back', async ({ page }) => {
  await rig(page);
  await expect(page.getByRole('button', { name: 'Perform', exact: true })).toHaveCount(0);
  await page.getByRole('button', { name: 'Bourdon' }).click({ button: 'right' });
  await expect(page.locator('.roll-stop-name')).toContainText('Bourdon');
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Bourdon' })).toBeVisible();
});

test('held computer keys survive navigation and release in the other panel', { tag: '@smoke' }, async ({ page }) => {
  const { requests } = await rig(page);
  await page.keyboard.down('a');
  await expect.poll(() => requests.includes('/api/key?code=KeyA&on=1')).toBe(true);
  await page.getByRole('button', { name: 'Library', exact: true }).click();
  await page.keyboard.up('a');
  await expect.poll(() => requests.includes('/api/key?code=KeyA&on=0')).toBe(true);
  expect(requests).toEqual(['/api/key?code=KeyA&on=1', '/api/key?code=KeyA&on=0']);
});

test('touch hold opens a stop in Organ without drawing it', { tag: '@smoke' }, async ({ browser }) => {
  const page = await browser.newPage({ hasTouch: true, viewport: { width: 800, height: 1000 } });
  const { requests } = await rig(page);
  const stop = page.getByRole('button', { name: 'Bourdon' });
  expect((await stop.boundingBox())!.height).toBeGreaterThanOrEqual(60);
  await stop.dispatchEvent('pointerdown', { pointerType: 'touch', pointerId: 2, button: 0 });
  await expect(page.locator('.roll-stop-name')).toContainText('Bourdon');
  expect(requests.filter(url => url.startsWith('/api/stop'))).toHaveLength(0);
  await page.close();
});

test('small screen keeps navigation and pistons inside the viewport', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await rig(page);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await expect(page.getByRole('button', { name: 'Panic', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'General 8' })).toBeInViewport({ ratio: 1 });
  await page.screenshot({ path: 'test-results/play-small.png', fullPage: true });
});

test('medium touchscreen visual review', async ({ page }) => {
  await rig(page);
  await page.getByRole('button', { name: 'Bourdon' }).click();
  await expect(page.getByRole('button', { name: 'Bourdon' })).toHaveAttribute('aria-pressed', 'true');
  await page.screenshot({ path: 'test-results/play-medium.png', fullPage: true });
});


test('offline browser offers previews without blaming the audio device', async ({ page }) => {
  await page.route('**/api/**', route => route.abort());
  await page.goto('/');
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Aristide is not connected');
  await expect(dialog).not.toContainText('audio device');
  await expect(dialog).toHaveCSS('opacity', '1');
  await page.screenshot({ path: 'test-results/connection-unavailable.png', fullPage: true });
  await dialog.getByRole('link', { name: 'Preview stop editor' }).click();
  await expect(page.getByText('Not saved', { exact: false })).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('connection recovery clears its modal without restarting', async ({ page }) => {
  await rig(page);
  let offline = true;
  await page.route('**/api/**', route => offline ? route.abort() : route.fallback());
  await expect(page.getByRole('dialog')).toContainText('Aristide is not connected');
  offline = false;
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Panic', exact: true })).toBeEnabled();
});

test('dismissed connection error stays closed until a new outage', async ({ page }) => {
  await rig(page);
  let offline = true;
  await page.route('**/api/**', route => offline ? route.abort() : route.fallback());
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.getByRole('dialog').getByRole('button', { name: 'Close', exact: true }).click();
  await page.waitForTimeout(800);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  offline = false;
  await expect(page.getByRole('button', { name: 'Panic', exact: true })).toBeEnabled();
  offline = true;
  await expect(page.getByRole('dialog')).toContainText('Aristide is not connected');
});

test('with no organ loaded the app opens on the Library', async ({ page }) => {
  await page.route('**/api/**', route => route.fulfill({ json: {
    stops: [], manuals: [], couplers: [], trems: [], generals: [], setter: false, gain: 0.178,
    library: [{ name: 'Test organ', path: '/fixtures/demo.organ' }], midi: { ports: [], manuals: [] },
  } }));
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Library', exact: true })).toHaveAttribute('aria-current', 'page');
  await expect(page.getByRole('button', { name: 'Load Test organ' })).toBeVisible();
});

test('stop pitches show footage as organ fractions', async ({ page }) => {
  await rig(page, [
    { id: 3, name: 'Twelfth', midx: 0, manual: 'Great', on: false, pitch: { native: 8 / 3, footage: null, cents: 0, gain: 0, own: false }, ranks: [{ id: 3, name: 'Twelfth' }] },
    { id: 4, name: 'Septième', midx: 0, manual: 'Great', on: false, pitch: { native: 8, footage: 8 / 7, cents: 0, gain: 0, own: false }, ranks: [{ id: 4, name: 'Septième' }] },
  ]);
  await expect(page.getByRole('button', { name: 'Twelfth' })).toContainText('2⅔′');
  await expect(page.getByRole('button', { name: 'Septième' })).toContainText('1⅐′');
  await page.screenshot({ path: 'test-results/footage.png' });
});

test('a stop without footage names only a mixture\'s ranks', async ({ page }) => {
  await rig(page, [
    { id: 3, name: 'Fourniture', midx: 0, manual: 'Great', on: false, pitch: { native: null, footage: null, cents: 0, gain: 0, own: false }, ranks: [{ id: 3, name: 'I' }, { id: 4, name: 'II' }, { id: 5, name: 'III' }] },
    { id: 6, name: 'Blank', midx: 0, manual: 'Great', on: false, pitch: { native: null, footage: null, cents: 0, gain: 0, own: false }, ranks: [] },
  ]);
  await expect(page.getByRole('button', { name: 'Fourniture' })).toContainText('3 ranks');
  await expect(page.getByRole('button', { name: 'Blank', exact: true }).locator('.stop-pitch')).toHaveText('');
  await page.screenshot({ path: 'test-results/blank-stop.png' });
});

test('editing a stop keeps its events\' pitch windows', async ({ page }) => {
  const { requests } = await rig(page);
  const windowed = { source: { stop: 2, rank: null }, cents: 1200, level: 0, start: 'down', end: null, played: { high: 300 }, sounding: { low: -1200 } };
  await page.route('**/api/rule?*', route => route.fulfill({ json: {
    stop: { id: 1, name: 'Bourdon', manual: 'Great', midx: 0 }, custom: true, voices: 1,
    stamps: [{ id: 'down', anchor: 'down', ms: 0 }, { id: 'up', anchor: 'up', ms: 0 }],
    events: [windowed],
    sources: [{ stop: 1, name: 'Bourdon', manual: 'Great', midx: 0, ranks: [{ id: 1, name: 'Bourdon' }] }, { stop: 2, name: 'Principal', manual: 'Pedal', midx: 1, ranks: [{ id: 2, name: 'Principal' }] }],
  } }));
  await page.getByRole('button', { name: 'Bourdon' }).click({ button: 'right' });
  await page.getByRole('button', { name: 'Add event', exact: true }).click();
  await expect.poll(() => requests.find(url => url.startsWith('/api/organ/rule'))).toBeTruthy();
  const posted = JSON.parse(new URL(requests.find(url => url.startsWith('/api/organ/rule'))!, 'http://x').searchParams.get('rule')!);
  expect(posted.events[0].played).toEqual({ high: 300 });
  expect(posted.events[0].sounding).toEqual({ low: -1200 });
  expect(posted.events[1].played).toBeNull();
});

test('an event\'s limits open from Any and clear back to it', async ({ page }) => {
  const { requests } = await rig(page);
  let rule = {
    stop: { id: 1, name: 'Bourdon', manual: 'Great', midx: 0 }, custom: false, voices: 1,
    stamps: [{ id: 'down', anchor: 'down', ms: 0 }, { id: 'up', anchor: 'up', ms: 0 }],
    events: [{ source: { stop: 1, rank: null }, cents: 0, level: 0, start: 'down', end: null, played: null, sounding: null }],
    sources: [{ stop: 1, name: 'Bourdon', manual: 'Great', midx: 0, ranks: [{ id: 1, name: 'Bourdon' }] }],
  };
  await page.route('**/api/rule?*', route => route.fulfill({ json: rule }));
  await page.route('**/api/organ/rule?*', route => {
    const url = new URL(route.request().url());
    requests.push(url.pathname + url.search);
    rule = { ...rule, ...JSON.parse(url.searchParams.get('rule')!), custom: true };
    return route.fulfill({ json: rule });
  });
  await page.getByRole('button', { name: 'Bourdon' }).click({ button: 'right' });
  const posted = () => requests.filter(url => url.startsWith('/api/organ/rule')).map(url => JSON.parse(new URL(url, 'http://x').searchParams.get('rule')!).events[0]);
  await page.getByRole('button', { name: 'Key to: any', exact: true }).click();
  await expect.poll(() => posted().at(-1)?.played).toEqual({ high: 0 });
  await expect(page.getByRole('button', { name: 'Key to: 0 ¢', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Sounding from: any', exact: true }).click();
  await expect.poll(() => posted().at(-1)?.sounding).toEqual({ low: 0 });
  await page.screenshot({ path: 'test-results/event-limits.png' });
  await page.setViewportSize({ width: 900, height: 900 });
  await page.screenshot({ path: 'test-results/event-limits-medium.png', fullPage: true });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: 'test-results/event-limits-phone.png', fullPage: true });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByRole('button', { name: 'Clear Key to', exact: true }).click();
  await expect.poll(() => posted().at(-1)?.played).toBeNull();
  await expect(page.getByRole('button', { name: 'Key to: any', exact: true })).toBeVisible();
});

test('an event can press another keyboard, as if coupled', async ({ page }) => {
  const { requests } = await rig(page);
  let rule = {
    stop: { id: 1, name: 'Bourdon', manual: 'Great', midx: 0 }, custom: false, voices: 1,
    stamps: [{ id: 'down', anchor: 'down', ms: 0 }, { id: 'up', anchor: 'up', ms: 0 }],
    events: [{ source: { stop: 1, rank: null } as object, cents: 0, level: 0, start: 'down', end: null, played: null, sounding: null }],
    sources: [{ stop: 1, name: 'Bourdon', manual: 'Great', midx: 0, ranks: [{ id: 1, name: 'Bourdon' }] }],
    keyboards: [{ midx: 0, name: 'Great' }, { midx: 1, name: 'Pedal' }],
  };
  await page.route('**/api/rule?*', route => route.fulfill({ json: rule }));
  await page.route('**/api/organ/rule?*', route => {
    const url = new URL(route.request().url());
    requests.push(url.pathname + url.search);
    rule = { ...rule, ...JSON.parse(url.searchParams.get('rule')!), custom: true };
    return route.fulfill({ json: rule });
  });
  await page.getByRole('button', { name: 'Bourdon' }).click({ button: 'right' });
  await page.getByRole('button', { name: 'Source: Bourdon', exact: true }).click();
  await page.getByRole('button', { name: /^Pedal, as if coupled/ }).click();
  await expect.poll(() => requests.filter(url => url.startsWith('/api/organ/rule')).map(url => JSON.parse(new URL(url, 'http://x').searchParams.get('rule')!).events[0].source).at(-1)).toEqual({ keyboard: 1 });
  await expect(page.getByRole('button', { name: 'Source: Pedal · as coupled', exact: true })).toBeVisible();
  await page.screenshot({ path: 'test-results/keyboard-source.png' });
});

test('Organ can disable and undo the sample ending fade', async ({ browser }) => {
  const page = await browser.newPage({ hasTouch: true });
  try {
    const { requests } = await rig(page);
    await page.getByRole('button', { name: 'Organ', exact: true }).tap();
    const fade = page.getByRole('switch', { name: 'Fade sample endings' });
    await expect(fade).toBeChecked();
    await fade.tap();
    await expect(fade).not.toBeChecked();
    await page.screenshot({ path: 'test-results/sample-end-fade.png' });
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    await expect(fade).toBeChecked();
    expect(requests.filter(r => r.startsWith('/api/sample_end_fade'))).toEqual([
      '/api/sample_end_fade?on=0', '/api/sample_end_fade?on=1',
    ]);
  } finally { await page.close(); }
});

test('Play keeps registration and sequence controls within reach', async ({ page }) => {
  const { state, requests } = await rig(page);
  const button = (name: string) => page.getByRole('button', { name, exact: true });
  await expect(button('Next')).toHaveCount(0);
  state.couplers.push({ idx: 0, name: 'I / P', on: false, routes: [{ from: 1 }] });
  state.combinations.frames = 3;
  state.combinations.frame = 1;
  state.combinations.divisionals = { 1: [3] };
  for (let i = 0; i < 16; i++) state.stops.push({ ...state.stops[0], id: i + 10, name: `Flute ${i} 8'` });
  await button('I / P').click();
  await expect(button('I / P')).toHaveAttribute('aria-pressed', 'true');
  await button('Pedal piston 3').click();
  await expect.poll(() => requests.includes('/api/divisional?manual=1&n=3')).toBe(true);
  const last = button('Flute 15 8′');
  await last.click();
  await expect(page.locator('.division-heading').first()).toBeInViewport();
  await expect(page.locator('.division-heading').first()).toContainText('1 / 17');
  await expect(last).toHaveAttribute('aria-pressed', 'true');
  await button('Cancel').click();
  await expect(last).toHaveAttribute('aria-pressed', 'false');
  await button('Next').click();
  await expect(page.locator('.stepper')).toContainText('2 / 3');
  await button('Prev').click();
  await expect(page.locator('.stepper')).toContainText('1 / 3');
});

test('large organs keep stable columns and registrations across division jumps', async ({ page }) => {
  const { state, requests } = await rig(page);
  const index = page.getByRole('navigation', { name: 'Divisions' });
  await expect(index).toHaveCount(0);
  for (let i = 2; i < 8; i++) {
    state.manuals.push({ idx: i, name: 'Manual ' + i, pedal: false, held: [] });
    state.stops.push({ ...state.stops[0], midx: i, id: 100 + i, name: 'Reed ' + i });
  }
  const jump = (name: string) => index.getByRole('button', { name });
  for (let i = 0; i < 40; i++) state.stops.push({ ...state.stops[0], midx: 4, id: 200 + i, name: 'Long list ' + i });
  await jump('Manual 7').click();
  const last = page.getByRole('button', { name: 'Reed 7' });
  await expect(last).toBeInViewport();
  const position = await last.boundingBox();
  await last.click();
  await expect(jump('Manual 7')).toContainText('1');
  await page.getByRole('button', { name: 'Long list 39' }).scrollIntoViewIfNeeded();
  await expect(page.getByRole('button', { name: 'Reed 4' })).not.toBeInViewport();
  expect(await last.boundingBox()).toEqual(position);
  await jump('Manual 4').click();
  await expect(page.getByRole('button', { name: 'Reed 4' })).toBeInViewport();
  await expect(last).toHaveAttribute('aria-pressed', 'true');
  expect(await last.boundingBox()).toEqual(position);
  await jump('Great').click();
  await expect(last).toBeHidden();
  await expect(page.getByRole('button', { name: 'Bourdon' })).toBeInViewport();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole('combobox', { name: 'Show division' }).selectOption('7');
  await expect(last).toBeInViewport();
  await expect(last).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('button', { name: 'General 8' })).toBeInViewport();
  expect(requests).toEqual(['/api/stop?id=107&on=1']);
});
