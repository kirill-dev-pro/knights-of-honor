// Smoke авторасчёта боя (Q15) в headless Chromium → кадры docs/smoke/q15/: старт кампании за Францию (меню, как
// web/smoke_q14.cjs), армия короля (Tab) нанимает 3 отряда из стартовой казны, Shift+B — отладочный бой с
// мятежниками у армии; панель боя (мораль по отрядам, «Подкрепления» / «Отступить»), вести слева, знак боя на
// карте (клинки и полоска перевеса), табличка исхода, панель армии после боя. Запуск как у web/smoke.cjs
// (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8115/ node web/smoke_q15.cjs docs/smoke/q15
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
  await page.goto(process.env.URL || 'http://127.0.0.1:8115/', { waitUntil: 'load' });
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
  // 1. Tab — король у столицы, входит в неё: панель города с армией (f9bea0c); «Вербовать войска» — ополчение и лучники края
  await key('Tab', 1200);
  // король стоит у ворот (Q38, `x:5fb4f0`): нанимать — войти в город, ПКМ по замку
  await click(430, 290, 3000, 'right');
  await key('Tab', 1200);
  // склад на старте пуст (Q40), а отряду нужна еда: 20 секунд на ×10 (Numpad * — туда и обратно)
  await key('NumpadMultiply', 150);
  await page.waitForTimeout(20000);
  await key('NumpadMultiply', 150);
  await click(573, 660, 1200);
  for (const x of [591, 591, 591, 683]) await click(x, 434, 700);
  await click(759, 620, 600); // закрыть найм
  await page.mouse.move(...at(900, 300));
  await page.waitForTimeout(500);
  await shot('01_king_army_ready');

  // 2. Shift+B — мятежники у армии, бой в поле: панель боя и весть
  const b0 = logs.length;
  // Shift держим отдельно: `press('Shift+B')` отпускает Shift в том же кадре Bevy
  await page.keyboard.down('Shift');
  await page.waitForTimeout(120);
  await page.keyboard.press('KeyB');
  await page.waitForTimeout(120);
  await page.keyboard.up('Shift');
  await waitLog('бой Q15: отладочный бой', b0, 20);
  // свиток боя (Q16) поверх панели: «Наблюдать» — авторасчёт на карте
  await waitLog('бой Q16: свиток', b0, 20);
  await click(594, 488, 700);
  await page.waitForTimeout(Number(process.env.START_MS || 1500));
  await shot('02_battle_panel_approach');
  // 3. схватка: мораль отрядов падает с потерями; пауза (P) — кадры 3–5 на одном раунде
  await page.waitForTimeout(Number(process.env.MID_MS || 1300));
  await key('p', 400);
  await shot('03_battle_panel_melee');
  // 4. знак боя на карте: панель закрыта (Esc), клинки и полоска перевеса над армиями; вести слева
  await key('Escape', 700);
  await shot('04_battle_on_map');
  // 5. щелчок по вести «Бой в поле…» слева — панель снова
  await click(60, 122 + 8, 700);
  await shot('05_battle_panel_from_news');
  await key('p', 300);
  // 6. табличка исхода
  await waitLog('бой Q15: исход', b0, 120);
  await page.waitForTimeout(900);
  await shot('06_outcome_plaque');
  // 7. «Хорошо» — панель армии после боя (опыт отрядов — в подсказке слота)
  await click(272 + 240, 170 + 330 - 24, 700);
  await page.mouse.move(...at(625, 684));
  await page.waitForTimeout(900);
  await shot('07_army_after_battle');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  console.log(logs.filter((l) => /бой Q15|армии/.test(l)).join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
