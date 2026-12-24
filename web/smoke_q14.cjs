// Smoke армий (Q14) в headless Chromium → кадры docs/smoke/q14/: старт кампании за Францию (меню, как
// web/smoke_q15.cjs), армия маршала у ворот столицы (Tab), вход в город (ПКМ по замку), окно «Нанять армию» с
// подсказкой, покупка четырёх отрядов, найм второго маршала на верхней панели (место → «нанять рыцаря» → полководец →
// провинция), поход (Numpad 7 + ПКМ): армия идёт по провинциям, путь отмечен точками. Склад города на старте пуст
// (Q40), поэтому до найма ждём еду на скорости ×10. Запуск как у web/smoke.cjs (PWCORE, CHROME, ANGLE, URL;
// SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8080/ node web/smoke_q14.cjs docs/smoke/q14
const { chromium } = require(process.env.PWCORE || 'playwright-core');

(async () => {
  const out = process.argv[2] || '.';
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    args: [`--use-angle=${process.env.ANGLE || 'swiftshader'}`, '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const page = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: 1 });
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

  // окно 1024×768: панели пристыкованы к краям окна (4bab91c)
  const off = { x: 0, y: 0 };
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

  // 0. старт кампании: «Один игрок» → «Европа» → Франция → «Играть»
  await click(890, 271, 900);
  await click(880, 271, 1500);
  await click(400, 370, 900);
  const before = logs.length;
  await click(...mid(861, 687, 126, 53), 600);
  await waitLog('карта партии', before);
  await page.waitForTimeout(2500);

  // 1. Tab — армия маршала у ворот столицы, панель армии
  await key('Tab', 1200);
  await shot('01_army_at_gates');

  // 2. ПКМ по замку — армия входит; ждём еду на складе (на старте он пуст), панель города с армией
  await click(430, 290, 3000, 'right');
  await key('Tab', 1200);
  await key('NumpadMultiply', 150);
  await page.waitForTimeout(Number(process.env.FOOD_WAIT_MS || 30000));
  await key('NumpadMultiply', 150);
  await key('p', 300); // пауза: кадры сравнимы
  await shot('02_army_in_town');

  // 3. «Вербовать войска»: подсказка отряда, покупка, отряды в армии
  await click(573, 660, 1200);
  await page.mouse.move(...at(591, 434));
  await page.waitForTimeout(700);
  await shot('03_recruit_dialog');
  for (const x of [591, 591, 591, 683]) await click(x, 434, 700);
  await page.mouse.move(...at(900, 300));
  await page.waitForTimeout(700);
  await shot('04_recruited_squads');
  await click(759, 620, 600); // закрыть найм

  // 4. второй маршал: пустое место двора → «нанять рыцаря» → полководец → провинция
  await click(333, 55, 700);
  await shot('05_court_members');
  await click(405, 111, 700);
  await shot('06_court_posts');
  await click(241, 112, 700);
  await shot('07_marshal_place');
  await click(321, 152, 900); // первая провинция списка — Анжу: полководец выходит у её города
  await key('Tab', 1200);
  await shot('08_second_marshal');

  // 5. поход по своей земле: первая армия (Tab), карта мельче, Numpad 7, ПКМ — путь точками; армия выходит из города
  await key('Tab', 1200);
  for (let i = 0; i < 7; i++) await key('Minus', 150);
  await page.waitForTimeout(500);
  await key('Numpad7', 400);
  const [tx, ty] = (process.env.TARGET || '111,544').split(',').map(Number);
  await click(tx, ty, 800, 'right');
  await shot('09_march_ordered_path');
  for (let i = 0; i < 6; i++) await key('Equal', 150); // крупнее: фигурки отрядов видны
  await key('p', 200);
  await key('BracketRight', 150); // ×2
  for (let s = 1; s <= 2; s++) {
    await page.waitForTimeout(Number(process.env.STEP_MS || 4000));
    await key('Tab', 250); // первая армия → вторая → снова первая: камера на походе
    await key('Tab', 700);
    await shot(`${9 + s}_marching_${s}`);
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
