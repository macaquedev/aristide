import { test, expect, type Page } from '@playwright/test';

// Runs against a real aristide-server with an organ loaded and its own
// config directory, e.g. ARISTIDE_LIVE=1 bunx playwright test console-live
test.skip(!process.env.ARISTIDE_LIVE, 'needs a running engine');

const state = async (page: Page) => (await page.request.get('/api/state')).json();
const device = async (page: Page, manual: number) => (await state(page)).midi.keyboards[manual]?.device;

test('one console feeds several divisions while an unrelated note stays held', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Play', exact: true })).toBeVisible();
  const organ = await state(page);
  for (const manual of organ.manuals) await page.request.post(`/api/midi/assign?manual=${manual.idx}&device=`);
  const [first, second] = organ.manuals.filter((m: { pedal: boolean }) => !m.pedal);
  const stop = organ.stops.find((s: { midx: number }) => s.midx === first.idx);
  await page.request.post(`/api/stop?id=${stop.id}&on=1`);
  await page.request.post(`/api/note?manual=${first.idx}&key=60&on=1`);

  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'Console' }).click();
  const row = page.getByRole('row', { name: /Keyboard 2/ });
  await row.getByRole('button', { name: 'Detect' }).click();
  await expect(row.getByText('Press a key on Keyboard 2.')).toBeVisible();
  await page.keyboard.press('KeyZ');
  await expect.poll(() => device(page, 2)).toBe('Computer keyboard');
  await page.getByRole('combobox', { name: 'Keyboard 1 MIDI device' }).click();
  await page.getByRole('option', { name: 'Computer keyboard' }).click();
  await expect.poll(() => device(page, 1)).toBe('Computer keyboard');
  expect(await device(page, 2)).toBeUndefined();

  await page.getByRole('button', { name: 'Detect all' }).click();
  const sheet = page.getByRole('dialog');
  await expect(sheet.getByText('Press a key on Keyboard 1.')).toBeVisible();
  await page.keyboard.press('KeyX');
  for (const name of ['Keyboard 2', 'Keyboard 3', 'Pedal']) {
    await expect(sheet.getByText(`Press a key on ${name}.`)).toBeVisible();
    await sheet.getByRole('button', { name: 'Skip' }).click();
  }
  await expect(sheet.getByText('1 of 4 keyboards assigned.')).toBeVisible();
  await sheet.getByRole('button', { name: 'Done' }).click();
  await page.getByRole('button', { name: 'Organ', exact: true }).click();
  await page.getByRole('button', { name: 'Connections' }).click();
  const route = page.getByRole('button', { name: `Keyboard 1 plays ${second.name}` });
  await route.click();
  await expect(route).toHaveAttribute('aria-pressed', 'true');
  const held = async (idx: number) => (await state(page)).manuals[idx].held;
  await page.keyboard.down('KeyZ');
  await expect.poll(() => held(second.idx)).toHaveLength(1);
  await expect.poll(() => held(first.idx)).toHaveLength(2);
  await route.click();
  await expect(route).toHaveAttribute('aria-pressed', 'false');
  expect(await held(second.idx)).toHaveLength(1);
  await page.keyboard.up('KeyZ');
  await expect.poll(() => held(second.idx)).toEqual([]);
  await page.getByRole('button', { name: `Reset ${second.name}` }).click();
  await page.getByRole('button', { name: 'Close connections' }).click();

  // Nothing above stopped the held note.
  expect((await state(page)).manuals[first.idx].held).toContain(60);
  await page.request.post(`/api/note?manual=${first.idx}&key=60&on=0`);
});

test('Panic clears a held chord across manuals from another panel and playing resumes', async ({ page }) => {
  await page.goto('/');
  const organ = await state(page);
  const [first, second] = organ.manuals.filter((m: { pedal: boolean }) => !m.pedal);
  const held = async () => (await state(page)).manuals.flatMap((m: { held: number[] }) => m.held).sort();
  const press = async (manual: number, key: number, on: number) => {
    const response = await page.request.post(`/api/note?manual=${manual}&key=${key}&on=${on}`);
    expect(response.ok()).toBeTruthy();
  };
  const stops = [first, second].map(manual => organ.stops.find((s: { midx: number }) => s.midx === manual.idx));
  for (const stop of stops) {
    await page.request.post(`/api/stop?id=${stop.id}&on=1`);
  }
  try {
    await press(first.idx, 60, 1);
    await press(first.idx, 64, 1);
    await press(second.idx, 60, 1);
    await page.getByRole('button', { name: 'Tuning', exact: true }).click();
    await expect(page.getByRole('navigation', { name: 'Tuning scopes' })).toBeVisible();
    expect(await held()).toEqual([60, 60, 64]);
    await page.getByRole('button', { name: 'Panic', exact: true }).click();
    await expect.poll(held).toEqual([]);
    await press(first.idx, 60, 1);
    expect(await held()).toEqual([60]);
    await press(first.idx, 60, 0);
    expect(await held()).toEqual([]);
  } finally {
    await page.request.post('/api/panic');
    for (const stop of stops) {
      if (!stop.on) await page.request.post(`/api/stop?id=${stop.id}&on=0`);
    }
  }
});
