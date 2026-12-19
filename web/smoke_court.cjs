// Smoke двора (Q9) в headless Chromium → кадры docs/smoke/q9/: места на верхней панели, окно двора с карточкой
// короля (навыки, подсказка навыка), найм маршала (жалованье 10 → 30), второй маршал, зодчий-наместник,
// окно города Q6 со страницей «Город» (наместник). Запуск как у web/smoke.cjs (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8097/ node web/smoke_court.cjs docs/smoke/q9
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
  const ready = () =>
    logs.some((l) => l.includes('стратегическая карта готова')) && logs.some((l) => l.includes('двор:'));
  for (let i = 0; i < 240 && !ready() && !logs.some((l) => /pageerror|panicked/.test(l)); i++) {
    await page.waitForTimeout(1000);
  }
  if (!ready()) throw new Error('игра не загрузилась:\n' + logs.join('\n'));
  await page.waitForTimeout(2500);

  // экран 1024×768 по центру окна 1280×900: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) => page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const click = async (x, y, wait = 600) => {
    await page.mouse.click(...at(x, y));
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 600) => {
    await page.keyboard.press(k);
    await page.waitForTimeout(wait);
  };
  // окно двора: (132, 104); правая часть с x = 280
  const W = { x: 132, y: 104 };
  const win = (x, y) => [W.x + x, W.y + y];
  const slot = (i) => [244 + 60 * i + 29, 23 + 33];

  // пауза ядра, чтобы такты не мешали сравнению
  await key('p', 300);

  // 1. старт: король на первом месте верхней панели, подсказка места
  await page.mouse.move(...at(...slot(0)));
  await page.waitForTimeout(700);
  await shot('01_bar_king_tooltip');

  // 2. K: окно двора, карточка короля (навыки Завоеватель 2, Грозный 2), подсказка навыка
  await click(...slot(0), 900);
  await page.mouse.move(...at(...win(280 + 34, 206 + 28)));
  await page.waitForTimeout(700);
  await shot('02_court_king_card_skill_tooltip');

  // 3. найм: «Нанять рыцаря» → полководец, жалованье 0 → 10, три кандидата
  await click(...win(24 + 110, 470 + 12), 900);
  await page.mouse.move(...at(...win(280 + 80, 464 + 12)));
  await page.waitForTimeout(500);
  await shot('03_hire_marshal_wage_0_to_10');

  // 4. нанять второго кандидата (в казне ровно 1000); затем копим золото на ×8 и снова окно найма —
  //    жалованье 10 → 30 (+20, Q23a)
  await click(...win(280 + 150 + 49, 170 + 59), 400);
  await click(...win(280 + 80, 464 + 12), 900);
  await shot('04_marshal_hired_card');
  await key('Escape', 300);
  await key('p', 200);
  for (let i = 0; i < 4; i++) await key(']', 150);
  await page.waitForTimeout(Number(process.env.GOLD_WAIT_MS || 150000));
  await key('p', 500);
  await key('k', 900);
  await click(...win(24 + 110, 470 + 12), 900);
  await shot('05_hire_second_marshal_wage_10_to_30');
  await click(...win(280 + 80, 464 + 12), 900);

  // 5. зодчий: профессия «зодчий» (5-я кнопка), нанять
  await click(...win(24 + 110, 470 + 12), 700);
  await click(...win(280 + 4 * 42 + 16, 80 + 16), 700);
  await shot('06_hire_builder');
  await click(...win(280 + 80, 464 + 12), 900);

  // 6. Пробел — столица выбрана (окно двора закрывается панелью провинции), K — снова двор,
  //    зодчий выбран; «Назначить наместником» (первая кнопка приказов)
  await key('Space', 900);
  await key('k', 900);
  await click(...slot(3), 900);
  await click(...win(280 + 16, 464 + 16), 900);
  await page.mouse.move(...at(...win(280 + 16, 464 + 16)));
  await page.waitForTimeout(600);
  await shot('07_builder_governor_card');

  // 7. верхняя панель: четыре места, у зодчего значок наместника
  await key('Escape', 600);
  await page.mouse.move(...at(...slot(3)));
  await page.waitForTimeout(700);
  await shot('08_bar_four_knights_governor');

  // 8. окно города Q6 (B), страница «Город» (вторая закладка справа от колонки): «Наместник: зодчий»
  await key('b', 1200);
  await click(250 + 23, 118 + 44 + 20, 1200);
  await page.mouse.move(...at(700, 400));
  await page.waitForTimeout(500);
  await shot('09_town_page_governor');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
