// Smoke-проверка в headless Chromium: стратегическая карта (Q3b) и политический вид (Q3) → 12 скриншотов:
// старт у столицы, замок крупно, вся Европа, переход по миникарте, панель провинции, марш армии,
// политический вид, фильтр «Религии», возврат F10, окна F5 и B.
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
  // стратегическая карта собрана — strat_loading пишет это в консоль (после неё вид сам переключается)
  const ready = () => logs.some((l) => l.includes('стратегическая карта готова'));
  for (let i = 0; i < 180 && !ready() && !logs.some((l) => /pageerror|panicked/.test(l)); i++) {
    await page.waitForTimeout(1000);
  }
  if (!ready()) throw new Error('стратегическая карта не загрузилась:\n' + logs.join('\n'));
  await page.waitForTimeout(2000);

  // экран 1024×768 вписан по центру окна 1280×900 с масштабом 1: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) => page.screenshot({ path: `${out}/${name}.png` });

  // 1. старт: столица игрока посередине, города, деревни, облака, армия игрока у замка
  await page.mouse.move(...at(512, 300));
  await shot('01_strat_start');

  // 2. замок крупно: колесо вверх до масштаба 2
  await page.mouse.move(...at(512, 384));
  for (let i = 0; i < 4; i++) { await page.mouse.wheel(0, -100); await page.waitForTimeout(150); }
  await page.waitForTimeout(800);
  await shot('02_castle_closeup');

  // 3. отдаление до 1/8: вся западная Европа, границы государств цветом владельца
  for (let i = 0; i < 12; i++) { await page.mouse.wheel(0, 100); await page.waitForTimeout(120); }
  await page.waitForTimeout(1200);
  await shot('03_zoomed_out');

  // 4. обратно почти к 1:1 (шаг колеса ×1,25: упор в 2, затем три шага вниз — 1,024) и щелчок
  //    по миникарте (Центральная Европа): вид и рамка переезжают
  for (let i = 0; i < 16; i++) { await page.mouse.wheel(0, -100); await page.waitForTimeout(60); }
  for (let i = 0; i < 3; i++) { await page.mouse.wheel(0, 100); await page.waitForTimeout(120); }
  await page.mouse.click(...at(880, 690));
  await page.waitForTimeout(1000);
  await page.mouse.move(...at(300, 300));
  await shot('04_minimap_jump');

  // 5. клик по провинции — панель Q3 справа и золотой контур выбранной
  await page.mouse.click(...at(300, 420));
  await page.waitForTimeout(900);
  await shot('05_province');
  await page.keyboard.press('Escape');

  // 6. Пробел — своя столица в x = 212 (FREE_AREA_CENTER), панель провинции закрыть; армия игрока —
  //    под замком (CAMP_OFFSET 0,100 × масштаб): выбрать и правым щелчком послать в соседнюю область
  await page.keyboard.press('Space');
  await page.waitForTimeout(300);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(800);
  const army = { x: 212, y: 384 + 102 };
  await page.mouse.click(...at(army.x, army.y));
  await page.waitForTimeout(300);
  await page.mouse.click(...at(army.x + 650, army.y - 300), { button: 'right' }); // за границей государства
  await page.waitForTimeout(2500);
  await shot('06_army_march');

  // 7–9. политический вид (F10), фильтр «Религии» (Num4), возврат в стратегический (F10)
  await page.keyboard.press('F10');
  await page.waitForTimeout(1000);
  await shot('07_political');
  await page.keyboard.press('Numpad4');
  await page.waitForTimeout(1000);
  await shot('08_religion');
  await page.keyboard.press('Numpad7');
  await page.keyboard.press('Escape');
  await page.keyboard.press('F10');
  await page.waitForTimeout(1000);
  await shot('09_back_to_strat');

  // 10–11. окна: династия (F5), окно города выбранной провинции (B)
  await page.keyboard.press('F5');
  await page.waitForTimeout(800);
  await shot('10_dynasty');
  await page.keyboard.press('F5');
  await page.mouse.click(...at(400, 420));
  await page.waitForTimeout(500);
  await page.keyboard.press('KeyB');
  await page.waitForTimeout(800);
  await shot('11_town');
  await page.keyboard.press('Escape');

  // 12. частота кадров (SwiftShader, программный WebGL2 — нижняя граница)
  const fps = await page.evaluate(() => new Promise((res) => {
    let n = 0; const t0 = performance.now();
    const f = () => { n++; if (performance.now() - t0 < 2000) requestAnimationFrame(f); else res(n / ((performance.now() - t0) / 1000)); };
    requestAnimationFrame(f);
  }));
  await shot('12_fps');

  const errors = logs.filter((l) => /pageerror|panicked|ERROR/.test(l));
  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  console.log(errors.length ? errors.join('\n') : `ok: 01_strat_start … 12_fps.png в ${out}; ${fps.toFixed(1)} кадр/с`);
  await browser.close();
  process.exit(errors.length ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
