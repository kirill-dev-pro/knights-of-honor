// Smoke-проверка в headless Chromium: загрузка, зум колесом, перетаскивание, hover, клик по провинции
// (панель), окна F5/F9, окно города (B) → 7 скриншотов.
// Не зависимость проекта: берёт любой установленный playwright-core и Chromium (см. docs/ENGINE.md).
//
//   PWCORE=/path/to/node_modules/playwright-core \
//   CHROME="$HOME/Library/Caches/ms-playwright/chromium-XXXX/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing" \
//   URL=http://127.0.0.1:8080/ node web/smoke.cjs /tmp/koh-smoke
const { chromium } = require(process.env.PWCORE || 'playwright-core');

(async () => {
  const out = process.argv[2] || '.';
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    // WebGL2 без GPU: программный SwiftShader
    args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 });
  const logs = [];
  page.on('console', (m) => logs.push(m.type() + ': ' + m.text()));
  page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
  await page.goto(process.env.URL || 'http://127.0.0.1:8080/', { waitUntil: 'load' });
  // данные карты разобраны — finish_loading пишет это в консоль
  for (let i = 0; i < 120 && !logs.some((l) => l.includes('политкарта')); i++) await page.waitForTimeout(1000);
  if (!logs.some((l) => l.includes('политкарта'))) throw new Error('карта не загрузилась:\n' + logs.join('\n'));
  await page.waitForTimeout(1500);
  await page.screenshot({ path: out + '/01_start.png' });

  // экран 1024×768 вписан по центру окна 1280×900 с масштабом 1: смещение (128, 66)
  const off = { x: 128, y: 66 };
  await page.mouse.move(off.x + 512, off.y + 384);
  for (let i = 0; i < 3; i++) { await page.mouse.wheel(0, -100); await page.waitForTimeout(150); }
  await page.waitForTimeout(500);
  await page.screenshot({ path: out + '/02_zoomed.png' });

  await page.mouse.move(off.x + 600, off.y + 400);
  await page.mouse.down();
  for (let i = 1; i <= 10; i++) { await page.mouse.move(off.x + 600 - 20 * i, off.y + 400 - 10 * i); await page.waitForTimeout(30); }
  await page.mouse.up();
  await page.mouse.move(off.x + 450, off.y + 380);
  await page.waitForTimeout(800);
  await page.screenshot({ path: out + '/03_hover.png' });

  // клик без сдвига по провинции под курсором — панель провинции справа
  await page.mouse.click(off.x + 450, off.y + 380);
  await page.waitForTimeout(800);
  await page.screenshot({ path: out + '/04_province.png' });

  await page.keyboard.press('KeyB');
  await page.waitForTimeout(600);
  await page.screenshot({ path: out + '/05_town.png' });

  await page.keyboard.press('F5');
  await page.waitForTimeout(800);
  await page.screenshot({ path: out + '/06_dynasty.png' });

  await page.keyboard.press('F9');
  await page.waitForTimeout(600);
  await page.screenshot({ path: out + '/07_ranking.png' });
  await page.keyboard.press('Escape');

  const errors = logs.filter((l) => /pageerror|panicked|ERROR/.test(l));
  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  console.log(errors.length ? errors.join('\n') : 'ok: 01_start … 07_ranking.png в ' + out);
  await browser.close();
  process.exit(errors.length ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
