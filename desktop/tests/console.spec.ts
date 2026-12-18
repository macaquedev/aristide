import { expect, test } from '@playwright/test';

test('Detect all reports three assigned divisions when the pedal is skipped', async ({ page }) => {
  const manuals = ['Pedal', 'Great', 'Swell', 'Choir'].map((name, idx) => ({
    name, idx, pedal: idx === 0, held: [],
  }));
  const state = {
    organ: 'Test organ', manuals, stops: [], couplers: [], trems: [], library: [], generals: [], gain: 0.1,
    midi: { ports: [{ id: 1, name: 'Console' }], manuals: manuals.map(({ idx, name }) => ({
      idx, name, inputs: idx ? [{ slot: 0, device: 'Console', channel: idx, connected: true }] : [],
    })) },
  };
  await page.route('**/api/**', route => route.fulfill({ json: state }));
  await page.goto('/');
  await page.getByRole('button', { name: 'Settings' }).click();
  await page.getByRole('button', { name: 'Detect all' }).click();
  const sheet = page.getByRole('dialog');
  for (const manual of manuals) {
    await expect(sheet.getByText(`Press any key on the keyboard for ${manual.name}.`)).toBeVisible();
    await sheet.getByRole('button', { name: 'Skip' }).click();
  }
  await expect(sheet.getByText('3 of 4 divisions assigned.')).toBeVisible();
  await expect(sheet.getByText('Unassigned')).toHaveCount(1);
  await page.screenshot({ path: 'test-results/console-summary.png' });
  await sheet.getByRole('button', { name: 'Done' }).click();
  await expect(sheet).toBeHidden();
});
