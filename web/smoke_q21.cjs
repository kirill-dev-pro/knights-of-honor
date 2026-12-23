// Smoke ИИ королевств (Q21) в headless Chromium → кадры docs/smoke/q21/: старт кампании, ускорение ×10
// (Numpad*), ожидание строк «ИИ: минута N, …» (флаг «AI tick» — src/game/ai.rs) с постройками, наймом,
// армиями ИИ и войнами; кадры стратегической карты с армиями ИИ, политкарты «Дип. отношения» (Num9:
// значки войн/договоров ИИ) и слухов (Shift+F7: войны и взятые города ИИ).
// Запуск как у web/smoke.cjs (PWCORE, CHROME, URL; SMOKE_LOGS=1 — вся консоль; AI_MIN — сколько игровых
// минут ждать, по умолчанию 6):
//
//   URL=http://127.0.0.1:8131/ node web/smoke_q21.cjs docs/smoke/q21
const { chromium } = require(process.env.PWCORE || 'playwright-core');

(async () => {
  const out = process.argv[2] || '.';
  const wantMin = Number(process.env.AI_MIN || 6);
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    args: [`--use-angle=${process.env.ANGLE || 'swiftshader'}`, '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 });
  const logs = [];
  page.on('console', (m) => logs.push(m.type() + ': ' + m.text()));
  page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
  await page.goto(process.env.URL || 'http://127.0.0.1:8080/', { waitUntil: 'load' });
  await page.evaluate(() => localStorage.clear());
  const waitLog = async (s, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      if (logs.slice(from).some((l) => (s instanceof RegExp ? s.test(l) : l.includes(s)))) return;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет «${s}» в консоли:\n` + logs.slice(-60).join('\n'));
  };
  await waitLog('стратегическая карта готова');
  await waitLog('карта партии');
  await page.waitForTimeout(2500);

  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const click = async (x, y, wait = 700) => {
    await page.mouse.click(...at(x, y));
    await page.waitForTimeout(wait);
  };
  const hover = async (x, y, wait = 700) => {
    await page.mouse.move(...at(x, y));
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 700) => {
    await page.keyboard.press(k, { delay: 80 });
    await page.waitForTimeout(wait);
  };

  // старт кампании: «Один игрок» → «Европа» → «Начать»
  await click(890, 271, 900);
  await click(880, 271, 1500);
  const before = logs.length;
  await click(861 + 63, 687 + 26, 600);
  await waitLog('карта партии', before);
  await waitLog('дипломатия: отношения заведены', before, 30);
  await page.waitForTimeout(1500);
  await hover(1000, 400, 300);
  await shot('01_campaign_start');

  // ×10: Numpad* на нормальной скорости включает турбо (src/sim/clock.rs)
  await key('NumpadMultiply', 500);
  const t0 = Date.now();
  await waitLog(new RegExp(`ИИ: минута ${wantMin}\\b`), before, 900);
  console.log(`игровых минут: ${wantMin} за ${Math.round((Date.now() - t0) / 1000)} с`);
  await key('p', 600);
  await hover(1000, 400, 300);
  await shot('02_ai_armies_strategic');

  // Shift+F7 — слухи: войны ИИ, мир, взятые города
  await page.keyboard.down('Shift');
  await page.waitForTimeout(150);
  await page.keyboard.press('F7', { delay: 100 });
  await page.waitForTimeout(150);
  await page.keyboard.up('Shift');
  await page.waitForTimeout(900);
  await shot('03_rumors_ai_wars');
  await key('Escape', 500);

  // Num9 — политкарта «Дип. отношения»: значки войн/договоров ИИ; отдалить
  await key('Numpad9', 1500);
  await hover(512, 300, 300);
  await page.mouse.wheel(0, 300);
  await page.waitForTimeout(1200);
  await hover(512, 120, 600);
  await shot('04_polit_stances_ai');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const ai = logs.filter((l) => /ИИ[ :]/.test(l));
  ai.forEach((l) => console.log(l));
  const last = ai.filter((l) => l.includes('ИИ: минута')).pop() || '';
  const num = (re) => Number((last.match(re) || [])[1] || 0);
  const builds = num(/построек (\d+)/);
  const hires = num(/наймов (\d+)/);
  const armies = num(/армий (\d+)/);
  console.log(`итог: построек ${builds}, наймов ${hires}, армий ${armies}`);
  // 404/RESET ресурсов от однопоточного http.server — не ошибки игры: печатаем, но не валим
  const res = logs.filter((l) => /Failed to load resource/.test(l));
  if (res.length) console.log(`незагруженных ресурсов: ${res.length}`);
  const bad = logs.filter((l) => /pageerror|panicked/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  await browser.close();
  if (bad.length || !builds || !hires || !armies) process.exit(2);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
