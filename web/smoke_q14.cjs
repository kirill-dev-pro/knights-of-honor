// Smoke армий (Q14) в headless Chromium → кадры docs/smoke/q14/: старт кампании за Францию (меню, как
// web/smoke_start.cjs), армия короля у столицы (Tab), найм маршала при дворе (K) — его армия встаёт у столицы, окно найма (вкладки, цены, серые /
// красные причины), найм 2–3 отрядов, поход (Numpad 7 + ПКМ по провинции в нескольких переходах), армия идёт
// по провинциям с фигурками отрядов, путь отмечен точками. Запуск как у web/smoke.cjs (PWCORE, CHROME, URL;
// SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8080/ node web/smoke_q14.cjs docs/smoke/q14
const { chromium } = require(process.env.PWCORE || 'playwright-core');

(async () => {
  const out = process.argv[2] || '.';
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 });
  const logs = [];
  page.on('console', (m) => logs.push(m.type() + ': ' + m.text()));
  page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
  await page.goto(process.env.URL || 'http://127.0.0.1:8080/', { waitUntil: 'load' });
  await page.evaluate(() => localStorage.clear());
  const has = (s, from = 0) => logs.slice(from).some((l) => l.includes(s));
  const waitLog = async (s, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      if (has(s, from)) return;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет «${s}» в консоли:\n` + logs.join('\n'));
  };
  await waitLog('стратегическая карта готова');
  await waitLog('карта партии');
  await waitLog('армии: граф карты');
  await page.waitForTimeout(2500);

  // экран 1024×768 по центру окна 1280×900: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) => page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const click = async (x, y, wait = 600, button = 'left') => {
    await page.mouse.click(...at(x, y), { button });
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 600) => {
    await page.keyboard.press(k);
    await page.waitForTimeout(wait);
  };
  const mid = (x, y, w, h) => [x + w / 2, y + h / 2];

  // 0. старт кампании как у игрока (web/smoke_start.cjs): «Один игрок» → «Европа» → Франция
  //    (Средневековье: семь своих провинций подряд, есть куда идти по своей земле) → «Играть»
  await click(890, 271, 900);
  await click(880, 271, 1500);
  await click(400, 370, 900);
  const before = logs.length;
  await click(...mid(861, 687, 126, 53), 600);
  await waitLog('карта партии', before);
  await page.waitForTimeout(2500);
  // окно двора (132, 104); окно найма (560, 300); панель армии (0, 617)
  const court = (x, y) => [132 + x, 104 + y];
  const rec = (x, y) => [560 + x, 300 + y];
  const panel = (x, y) => [x, 617 + y];
  const row = (i) => rec(214 + 104, 68 + 26 * i + 12);

  await key('p', 300); // пауза: кадры сравнимы

  // 1. Tab — армия короля у столицы, панель армии (портрет, гвардия, обоз, приказы)
  await key('Tab', 1200);
  await shot('01_king_army_panel');

  // 2. двор: нанять маршала (вторая кнопка — кандидат 2) → у столицы встаёт вторая армия
  await key('k', 900);
  await click(...court(24 + 110, 470 + 12), 900);
  await click(...court(280 + 150 + 49, 170 + 59), 500);
  await click(...court(280 + 80, 464 + 12), 900);
  await key('Escape', 500);
  // копим золото на отряды: 8× на время GOLD_WAIT_MS
  await key('p', 200);
  for (let i = 0; i < 4; i++) await key(']', 150);
  await page.waitForTimeout(Number(process.env.GOLD_WAIT_MS || 60000));
  await key('p', 300);
  for (let i = 0; i < 4; i++) await key('[', 100);
  await key('Tab', 1200); // король → армия нового маршала
  await shot('02_marshal_army_at_capital');

  // 3. окно найма: вкладки, цены, причины (подсказка у первой строки)
  await click(...panel(190 + 33, 12 + 12), 900);
  await page.mouse.move(...at(...row(0)));
  await page.waitForTimeout(700);
  await shot('03_recruit_kingdom_tab');
  await click(...rec(214 + 53 + 25, 44 + 10), 700);
  await page.mouse.move(...at(...row(0)));
  await page.waitForTimeout(700);
  await shot('04_recruit_local_tab');

  // 4. нанять 3 отряда (строки списка «Край»); затем «Особые»
  for (const i of (process.env.ROWS || '0,0,0').split(',').map(Number)) {
    await click(...row(i), 700);
  }
  await page.mouse.move(...at(...panel(193 + 20, 92 + 20)));
  await page.waitForTimeout(700);
  await shot('05_recruited_squads');
  await click(...rec(214 + 106 + 25, 44 + 10), 700);
  await page.mouse.move(...at(...row(0)));
  await page.waitForTimeout(700);
  await shot('06_recruit_special_tab');
  await click(...rec(402 + 14, 226 + 14), 600); // закрыть найм

  // 5. поход: карта мельче (− × 7; армия в центре), Numpad 7, ПКМ по Анжу — два перехода по своей земле
  //    (Шампань → Орлеан → Анжу; TARGET — точка экрана); путь — точки у замков
  for (let i = 0; i < 7; i++) await key('Minus', 150);
  await page.waitForTimeout(500);
  await key('Numpad7', 400);
  const [tx, ty] = (process.env.TARGET || '111,544').split(',').map(Number);
  await click(tx, ty, 800, 'right');
  await shot('07_march_ordered_path');
  for (let i = 0; i < 6; i++) await key('Equal', 150); // крупнее: фигурки отрядов видны
  await key('p', 200);
  await key(']', 150); // ×2
  for (let s = 1; s <= 3; s++) {
    await page.waitForTimeout(Number(process.env.STEP_MS || 4000));
    await key('Tab', 250); // армия маршала → король → снова маршал: камера на походе
    await key('Tab', 700);
    await shot(`${String(7 + s).padStart(2, '0')}_marching_${s}`);
  }
  await key('p', 300);

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  console.log(logs.filter((l) => /армии|армия/.test(l)).join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
