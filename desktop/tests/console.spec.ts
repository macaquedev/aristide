import { expect, test } from '@playwright/test';

test.use({ hasTouch: true });

test('learn keyboards before loading, then connect, disconnect, reset and undo', async ({ page }) => {
  const manuals = ['Pedal', 'Great', 'Swell'].map((name, idx) => ({ name, idx, pedal: idx === 0, held: [] }));
  const midi = {
    ports: [{ id: 1, name: 'Console' }], manuals: [], keyboard_count: 3,
    keyboards: {} as Record<number, {device: string; channel?: number}>,
    learning: undefined as {keyboard: boolean; manual: number} | undefined, detected: 0,
    connections: manuals.map(({ idx }) => ({ manual: idx, keyboards: [idx], custom: false, direct: false })),
  };
  const state = {
    organ: undefined as string | undefined, manuals, stops: [], couplers: [], trems: [], library: [], generals: [], gain: 0.1, midi,
  };
  let rescans = 0;
  await page.route('**/api/**', route => {
    const url = new URL(route.request().url());
    const params = url.searchParams;
    const id = Number(params.get('manual'));
    switch (url.pathname) {
      case '/api/midi/rescan': rescans++; break;
      case '/api/midi/keyboard_count': midi.keyboard_count = Number(params.get('count')); break;
      case '/api/midi/learn':
        midi.learning = params.get('keyboard') === '1' ? { keyboard: true, manual: id } : undefined;
        break;
      case '/api/midi/assign':
        if (params.get('keyboard') === '1') midi.keyboards[id] = { device: params.get('device')!, channel: Number(params.get('ch')) };
        break;
      case '/api/midi/connections': {
        const index = manuals.findIndex(m => m.name === params.get('division'));
        const keys = params.get('keys')!;
        midi.connections[index].custom = keys !== 'default';
        midi.connections[index].keyboards = keys === 'default' ? [index] : keys === 'none' ? [] : keys.split(',').map(Number);
      }
    }
    return route.fulfill({ json: state });
  });
  await page.goto('/');
  const button = (name: string) => page.getByRole('button', { name, exact: true });
  await button('Settings').click();
  await button('Rescan MIDI').click();
  await expect.poll(() => rescans).toBe(1);
  await page.getByRole('combobox', { name: 'Hand keyboards' }).click();
  await page.getByRole('option', { name: '4', exact: true }).click();
  await expect(page.getByText('Keyboard 4', { exact: true })).toBeVisible();
  await page.getByRole('combobox', { name: 'Hand keyboards' }).click();
  await page.getByRole('option', { name: '3', exact: true }).click();
  await page.getByRole('row', { name: /Keyboard 1/ }).getByRole('button', { name: 'Detect' }).tap();
  await expect(page.getByText('Press a key on Keyboard 1.')).toBeVisible();
  await button('Cancel').click();
  await expect.poll(() => midi.learning).toBeUndefined();
  await page.getByRole('combobox', { name: 'Keyboard 1 MIDI device' }).click();
  await page.getByRole('option', { name: 'Console' }).click();
  await page.getByRole('combobox', { name: 'Keyboard 1 channel' }).click();
  await page.getByRole('option', { name: '5', exact: true }).click();
  await expect.poll(() => midi.keyboards[1]?.channel).toBe(5);
  await button('Detect all').click();
  const sheet = page.getByRole('dialog');
  await expect.poll(() => midi.learning?.manual).toBe(1);
  await expect(sheet.getByText('Press a key on Keyboard 1.')).toBeVisible();
  midi.learning = undefined;
  await button('Try again').click();
  await expect.poll(() => midi.learning?.manual).toBe(1);
  await button('Stop').click();
  await expect(sheet).toBeHidden();
  await expect.poll(() => midi.learning).toBeUndefined();
  await button('Detect all').click();
  for (const id of [1, 2, 3]) {
    await expect(sheet.getByText(`Press a key on Keyboard ${id}.`)).toBeVisible();
    await expect.poll(() => midi.learning?.manual).toBe(id);
    midi.keyboards[id] = { device: 'Console', channel: id };
    midi.detected++;
    midi.learning = undefined;
  }
  await expect(sheet.getByText('Press a key on Pedal.')).toBeVisible();
  await sheet.getByRole('button', { name: 'Skip' }).tap();
  await expect(sheet.getByText('3 of 4 keyboards assigned.')).toBeVisible();
  await expect(sheet.getByText('Unassigned')).toHaveCount(1);
  await button('Done').click();
  await expect(sheet).toBeHidden();
  await page.screenshot({ path: 'test-results/console-summary.png' });
  state.organ = 'Test organ';
  await expect(page.getByText('Test organ', { exact: true })).toBeVisible();
  await button('Organ').click();
  await button('Connections').tap();
  const swell = button('Keyboard 1 plays Swell');
  await swell.tap();
  await expect(swell).toHaveAttribute('aria-pressed', 'true');
  await expect(button('Keyboard 2 plays Swell')).toHaveAttribute('aria-pressed', 'true');
  await page.screenshot({ path: 'test-results/connections.png' });
  await button('Reset Swell').click();
  await expect(swell).toHaveAttribute('aria-pressed', 'false');
  await button('Keyboard 1 plays Great').click();
  await expect.poll(() => midi.connections[1].keyboards).toEqual([]);
  await button('Close connections').tap();
  await button('Undo').click();
  await expect.poll(() => midi.connections[1].keyboards).toEqual([1]);
  await button('Play').click();
  await expect(button('Play')).toHaveAttribute('aria-current', 'page');
  await page.setViewportSize({ width: 390, height: 844 });
  await button('Connections').tap();
  await button('Keyboard 3 plays Great').tap();
  await expect.poll(() => midi.connections[1].keyboards).toEqual([1, 3]);
  await button('Close connections').tap();
  await page.getByRole('combobox', { name: 'Show division' }).selectOption('1');
  await expect(page.locator('.division-heading:visible')).toContainText('Keyboard 1 + Keyboard 3');
});
