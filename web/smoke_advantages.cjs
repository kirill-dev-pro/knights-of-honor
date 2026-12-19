// Smoke товаров и преимуществ (Q8) в headless Chromium → кадры docs/smoke/q8/:
//   01 — окно преимуществ (F7): десять силуэтов, подсказка картины «Севооборот» (чего не хватает);
//   02 — Shift+V над «Севооборотом» (отладка: производители достроены) — картина в цвете с галочкой,
//        сообщение «Преимущество получено»;
//   03 — подсказка товара «Лошади»: большая картинка, описание, «кто производит»;
//   04 — окно города столицы после Shift+I (отладка: адмиралтейство, казна на заказ): подсказка
//        адмиралтейства «Щелчок — импорт редких товаров»;
//   05 — щелчок по адмиралтейству: табличка импорта, подсказка ячейки «Шёлк» (цена, срок, содержание);
//   06 — заказ шёлка: полоса ввоза в ячейке и на слоте, панель «в пути»;
//   07 — товар прибыл (ровно 30 с игры): сообщение, значок шёлка на слоте, содержание 100.
// На старте ни у одной державы нет ни товаров, ни адмиралтейств — отсюда отладочные клавиши (как Shift+E у
// событий). Окружение — как у web/smoke.cjs: PWCORE, CHROME, URL; SMOKE_LOGS=1 — вывести консоль.
//
//   URL=http://127.0.0.1:8098/ node web/smoke_advantages.cjs docs/smoke/q8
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
  const ready = () => has('стратегическая карта готова') && has('экономика:') && has('преимущества:');
  for (let i = 0; i < 240 && !ready() && !logs.some((l) => /pageerror|panicked/.test(l)); i++) {
    await page.waitForTimeout(1000);
  }
  if (!ready()) throw new Error('игра не загрузилась:\n' + logs.join('\n'));
  await page.waitForTimeout(2000);

  // экран 1024×768 по центру 1280×900: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const wait = (ms) => page.waitForTimeout(ms);
  const shot = (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const move = async (x, y, ms = 600) => {
    await page.mouse.move(...at(x, y));
    await wait(ms);
  };
  const click = async (x, y, ms = 700) => {
    await page.mouse.click(...at(x, y));
    await wait(ms);
  };
  // клавиша с паузой: два нажатия за один кадр Bevy считает одним `just_pressed`
  const key = async (k, ms = 500) => {
    await page.keyboard.press(k);
    await wait(ms);
  };
  // Shift и клавишу держим по нескольку кадров (при 3–4 к/с быстрое сочетание теряется) и повторяем,
  // пока в консоли не появится строка отладки
  const shift = async (k, ms = 1200) => {
    const before = logs.filter((l) => l.includes('Отладка:')).length;
    for (let i = 0; i < 4; i++) {
      await page.keyboard.down('Shift');
      await wait(400);
      await page.keyboard.down(k);
      await wait(700);
      await page.keyboard.up(k);
      await wait(300);
      await page.keyboard.up('Shift');
      await wait(ms);
      if (logs.filter((l) => l.includes('Отладка:')).length > before) return;
    }
    throw new Error(`Shift+${k}: нет строки отладки в консоли`);
  };

  // частота кадров: при < 4 к/с часы игры идут медленнее реального времени (кадр ядра ≤ 250 мс)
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
  console.log(`кадров/с ≈ ${fps.toFixed(1)}, доля времени ядра ${eff.toFixed(2)}`);

  // геометрия из advantages.in2 (тест card_geometry_from_advantages_in2): «Севооборот» — восьмая картина
  const crop = { x: 452, y: 476, w: 123, h: 146 };
  const horses = { x: 552, y: 654 }; // четвёртый значок под картиной
  // слот i колонки города: 66×41 в (20 + 70·col, 198 + 51·row); номер слота адмиралтейства — из строки
  // отладки Shift+I «… (слот N) …»
  const slotRect = (i) => ({ x: 20 + 70 * (i % 3), y: 198 + 51 * Math.floor(i / 3) });
  let admiralty = null;
  let table = null;
  // табличка импорта: x = 304, y = слот − 24 (в пределах 56…538); ячейка i — (4 + 33·(i mod 4), 23 + 33·(i div 4))
  const cell = (i) => [table.x + 4 + 33 * (i % 4) + 16, table.y + 23 + 33 * Math.floor(i / 4) + 16];
  const SILK = 1; // заморские по порядку: самоцветы, шёлк, эбен, слоновая кость, пряности, сахар, янтарь

  // пауза ядра на время кадров
  await key('KeyP', 300);

  // 1. F7 — окно преимуществ, все силуэты; подсказка «Севооборота»
  await key('F7', 900);
  await move(crop.x + 60, crop.y + 70, 900);
  await shot('01_advantages_silhouettes_tooltip');

  // 2. Shift+V над картиной — производители достроены, картина получена
  await shift('KeyV');
  await move(crop.x + 62, crop.y + 72, 700);
  await shot('02_advantage_earned_crop_rotation');

  // 3. подсказка товара: лошади — кто производит
  await move(horses.x + 15, horses.y + 15, 900);
  await shot('03_goods_tooltip_horses_producers');

  // 4. Esc, Пробел — своя столица (окно города открывается само); Shift+I — адмиралтейство; подсказка слота
  await key('Escape', 600);
  await key('Space', 1200);
  await shift('KeyI');
  const m = logs.filter((l) => l.includes('Отладка: адмиралтейство')).pop().match(/слот (\d+)/);
  const r = slotRect(Number(m[1]) - 1);
  admiralty = [r.x + 33, r.y + 20];
  table = { x: 304, y: Math.min(538, Math.max(56, r.y - 24)) };
  await move(...admiralty, 900);
  await shot('04_town_admiralty_tooltip');

  // 5. щелчок по адмиралтейству — табличка импорта; подсказка ячейки шёлка
  await click(...admiralty, 900);
  await move(...cell(SILK), 900);
  await shot('05_import_dialog_silk_tooltip');

  // 6. заказ шёлка (3000 золота), ~10 с игры — полоса в ячейке и на слоте
  await click(...cell(SILK), 600);
  await key('KeyP', 200);
  await wait(Math.ceil(10000 / eff));
  await key('KeyP', 400);
  await move(...cell(SILK), 700);
  await shot('06_import_in_transit_timer');

  // 7. товар пришёл (ровно 30 с игры): ждём строку «Прибыл редкий товар» в консоли — сообщение, значок
  //    на слоте, содержание
  await key('KeyP', 200);
  for (let i = 0; i < 120 && !has('Прибыл редкий товар'); i++) await wait(500);
  await key('KeyP', 400);
  if (!has('Прибыл редкий товар')) throw new Error('шёлк не прибыл');
  await move(...cell(SILK), 700);
  await shot('07_import_arrived');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|ERROR|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
