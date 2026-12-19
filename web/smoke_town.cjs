// Smoke окна города (Q6) в headless Chromium → кадры docs/smoke/q6/:
//   01 — окно города своей столицы (пустые слоты, особенности провинции);
//   02 — попап «Доступные улучшения» с подсказкой постройки;
//   03 — стройка идёт (процент в слоте, полоса, +молоты) и подсказка «Форсировать строительство»;
//   04 — отмена (золото назад), новая стройка и мгновенная постройка: колонка с постройкой;
//   05 — страница «Город» (уровень, склад, население, доход, наместник);
//   06 — панель настроений (H) с подсказкой средства от беспорядков.
// Окружение — как у web/smoke.cjs: PWCORE, CHROME, URL; SMOKE_LOGS=1 — вывести консоль.
//
//   PWCORE=/path/to/node_modules/playwright-core CHROME=... URL=http://127.0.0.1:8080/ \
//     node web/smoke_town.cjs docs/smoke/q6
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
  const has = (s) => logs.some((l) => l.includes(s));
  const ready = () => has('стратегическая карта готова') && has('экономика:') && has('окно города:');
  for (let i = 0; i < 180 && !ready() && !logs.some((l) => /pageerror|panicked/.test(l)); i++) {
    await page.waitForTimeout(1000);
  }
  if (!ready()) throw new Error('не загрузилось:\n' + logs.join('\n'));
  await page.waitForTimeout(1500);

  // экран 1024×768 по центру 1280×900: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const wait = (ms) => page.waitForTimeout(ms);
  // слот i колонки (окно с y = 51): иконка 66×41 в (20 + 70·col, 198 + 51·row)
  const slot = (i) => at(20 + 70 * (i % 3) + 33, 51 + 147 + 51 * Math.floor(i / 3) + 20);
  // ячейка попапа (251,147): 14 + 72·col, 87 + 43·row
  const cell = (i) => at(251 + 14 + 72 * (i % 5) + 33, 147 + 87 + 43 * Math.floor(i / 5) + 20);

  // частота кадров: при < 4 к/с такт идёт медленнее реального времени (кадр ядра ≤ 250 мс)
  const fps = await page.evaluate(
    () =>
      new Promise((r) => {
        let n = 0;
        const t0 = performance.now();
        const f = () => (++n, performance.now() - t0 < 2000 ? requestAnimationFrame(f) : r(n / 2));
        requestAnimationFrame(f);
      }),
  );
  const eff = Math.min(1, 0.25 * fps);
  // сколько ждать (мс реального времени), чтобы прошло `ticks` тактов (5,87 с) при скорости `speed`
  const ticksWait = (ticks, speed) => Math.ceil((ticks * 5870) / (speed * eff));
  console.log(`кадров/с ≈ ${fps.toFixed(1)}, доля времени ядра ${eff.toFixed(2)}`);

  const buy = at(201 + 21, 51 + 528 + 15);
  const cancel = at(7 + 20, 51 + 528 + 15);
  const tab = (i) => at(251 + [6, 129, 255][i] + 60, 147 + 32 + 22);
  // клавиша с паузой: два нажатия за один кадр Bevy считает одним `just_pressed`
  const key = async (k) => {
    await page.keyboard.press(k);
    await wait(250);
  };

  // пауза, пока ставим кадр; Пробел — своя столица: выбор своей провинции открывает окно города
  await key('KeyP');
  await key('Space');
  await wait(900);
  await page.mouse.move(...slot(17));
  await wait(400);
  await shot('01_town_window_empty');

  // попап со свободного слота, вкладка «военные», подсказка Казарм
  await page.mouse.click(...slot(17));
  await wait(500);
  await page.mouse.click(...tab(0));
  await wait(400);
  await page.mouse.move(...cell(0));
  await wait(500);
  await shot('02_available_improvements_tooltip');

  // заложить Казармы (500 золота), ×4, несколько тактов — процент в слоте, полоса, «+4»
  await page.mouse.click(...cell(0));
  await wait(400);
  await key('KeyP');
  await key('BracketRight');
  await key('BracketRight');
  await wait(ticksWait(3, 4));
  await page.keyboard.press('KeyP');
  await page.mouse.move(...buy);
  await wait(500);
  await shot('03_construction_instant_tooltip');

  // отмена: золото возвращается целиком; затем Таверна (300 золота, 100 молотов) на ×10 (Numpad *
  // с 1,0 — Q23c) и мгновенная постройка на ~75 %
  await page.mouse.click(...cancel);
  await wait(400);
  await page.mouse.click(...slot(17));
  await wait(400);
  await page.mouse.click(...tab(1));
  await wait(300);
  await page.mouse.click(...cell(1));
  await wait(400);
  await key('NumpadMultiply'); // 4 → 1
  await key('NumpadMultiply'); // 1 → 10
  await key('KeyP');
  await wait(ticksWait(18, 10));
  await page.keyboard.press('KeyP');
  await page.mouse.move(...buy);
  await wait(400);
  await page.mouse.click(...buy);
  await wait(500);
  await page.mouse.move(...slot(0));
  await wait(500);
  await shot('04_town_with_buildings');

  // страница «Город» — вторая закладка справа от колонки
  await page.mouse.click(...at(250 + 23, 118 + 44 + 20));
  await wait(600);
  await page.mouse.move(...at(125, 51 + 162 + 11));
  await wait(500);
  await shot('05_town_page');

  // H — настроения; подсказка «Казнить» (средства от беспорядков, Q23c)
  await page.keyboard.press('KeyH');
  await wait(600);
  await page.mouse.move(...at(14 + 36, 51 + 456 + 10));
  await wait(500);
  await shot('06_happiness_panel');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|ERROR/.test(l));
  if (bad.length) console.log('ошибки:\n' + bad.join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
