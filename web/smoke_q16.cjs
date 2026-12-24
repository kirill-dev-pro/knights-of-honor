// Смоук боевого вида (Q16) в headless Chromium → кадры docs/smoke/q16/: старт кампании за Францию
// (меню, как web/smoke_q15.cjs), армия короля (Tab) нанимает 3 отряда, Shift+B — отладочный бой с
// мятежниками: свиток «Веду сам» / «Наблюдать» (отчёт 957), «Веду сам» — боевой вид с фазой
// развёртывания; выбор отряда ЛКМ, перетаскивание ПКМ (построение и направление), Space — бой
// начался, фильтры F5…F9, построение Q (квадрат), медальоны и табличка сверху, табличка исхода
// Q15, возврат на карту и Shift+G — отладочный бой сразу в боевом виде. Запуск как у web/smoke_q15:
//
//   URL=http://127.0.0.1:8116/ node web/smoke_q16.cjs docs/smoke/q16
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
  await page.goto(process.env.URL || 'http://127.0.0.1:8116/', { waitUntil: 'load' });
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
  const shot = (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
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
  const start = async () => {
    await click(890, 271, 900);
    await click(880, 271, 1500);
    await click(400, 370, 900);
    const before = logs.length;
    await click(...mid(861, 687, 126, 53), 600);
    await waitLog('карта партии', before);
    await page.waitForTimeout(2500);
  };
  await start();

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

  // 2. Shift+B — мятежники у армии; свиток «Веду сам» / «Наблюдать» (свиток боя, отчёт 957)
  // (повторы, как у Shift+G ниже: на медленном headless нажатие иногда не попадает в кадр Bevy)
  const b0 = logs.length;
  for (let attempt = 0; attempt < 4 && !has('бой Q15: отладочный бой', b0); attempt++) {
    await page.keyboard.down('Shift');
    await page.waitForTimeout(250);
    await page.keyboard.press('KeyB');
    await page.waitForTimeout(250);
    await page.keyboard.up('Shift');
    for (let i = 0; i < 16 && !has('бой Q15: отладочный бой', b0); i++) {
      await page.waitForTimeout(250);
    }
  }
  await waitLog('бой Q15: отладочный бой', b0, 20);
  await waitLog('бой Q16: свиток', b0, 20);
  await page.waitForTimeout(600);
  await shot('02_lead_scroll');
  // 3. «Веду сам» — боевой вид: фаза развёртывания (LEAD 312,190 400×380)
  await click(312 + 48 + 70, 220 + 250 + 18, 900);
  await waitLog('бой Q16: боевой вид', b0, 20);
  await page.waitForTimeout(900);
  await shot('03_deploy');
  // 4. выбор отряда значком в нижней панели и протяжка ПКМ: место и направление строя (realtime-бой Q28)
  await click(370, 700, 500);
  await page.mouse.move(...at(300, 200));
  await page.waitForTimeout(200);
  await page.mouse.down({ button: 'right' });
  for (let i = 1; i <= 8; i++) {
    await page.mouse.move(...at(300 + i * 20, 200 + i * 18));
    await page.waitForTimeout(60);
  }
  await page.waitForTimeout(300);
  await page.mouse.up({ button: 'right' });
  await page.waitForTimeout(900);
  await shot('04_formation_drag');
  // 5. квадрат (Q) и плотность (N); Space — развёртывание кончено, бой идёт
  await key('KeyQ', 500);
  await key('KeyN', 400);
  await shot('05_square');
  await key('Space', 700);
  await waitLog('бой Q16: бой начат', b0, 20);
  // 6. фильтры F5…F9 пока вид активен — сразу после начала, до конца боя
  await key('F7', 500);
  await shot('07_filter_arrows');
  await key('F9', 500);
  // realtime-бой идёт минуты: Numpad * — ×10 до сшибки, камера за отрядом (значок дважды), кадр схватки
  await key('NumpadMultiply', 200);
  await waitLog('бой Q28: контакт', b0, 120);
  await click(370, 700, 400);
  await click(370, 700, 600);
  await shot('06_battle_melee');
  // 7. исход: табличка исхода Q15 поверх карты
  // мы стоим без приказов, и бой изредка не кончается сам: последний отряд врага с моралью 4 без конца подходит и
  // отходит (Q36, 3 боя из 60) — тогда «Отступить»
  for (let i = 0; i < 90 * 4 && !has('бой Q15: исход', b0); i++) await page.waitForTimeout(250);
  if (!has('бой Q15: исход', b0)) {
    console.log('бой не кончился за 90 с — отступаем');
    await click(275, 728, 400);
  }
  await waitLog('бой Q15: исход', b0, 240);
  await key('NumpadMultiply', 200);
  await page.waitForTimeout(900);
  await shot('08_outcome_plaque');
  await click(272 + 240, 170 + 330 - 24, 900); // «Хорошо»
  await page.waitForTimeout(900);
  await shot('09_map_after');
  // 8. новая партия (король мог пасть вместе с армией); Shift+G — отладочный бой сразу в боевом виде (повторы: на медленном headless
  // нажатие иногда не попадает в кадр Bevy)
  const r0 = logs.length;
  await page.reload({ waitUntil: 'load' });
  await waitLog('стратегическая карта готова', r0);
  await waitLog('карта партии', r0);
  await waitLog('армии: граф карты', r0);
  await page.waitForTimeout(2500);
  await start();
  const b1 = logs.length;
  for (let attempt = 0; attempt < 4; attempt++) {
    await page.keyboard.down('Shift');
    await page.waitForTimeout(250);
    await page.keyboard.press('KeyG');
    await page.waitForTimeout(250);
    await page.keyboard.up('Shift');
    for (let i = 0; i < 16; i++) {
      if (has('бой Q16: боевой вид', b1)) break;
      await page.waitForTimeout(250);
    }
    if (has('бой Q16: боевой вид', b1)) break;
  }
  await waitLog('бой Q16: боевой вид', b1, 20);
  await page.waitForTimeout(1200);
  await shot('10_debug_scene');
  // 9. Shift+W в развёртывании (бой стоит) — погода боя ясно → дождь → снег: листы particles.in2,
  // как над картой (Q26); бой мог выпасть уже с дождём — жмём, пока не встанет нужная
  for (const [name, want] of [['10a_battle_rain', 'Rain'], ['10b_battle_snow', 'Snow']]) {
    const w0 = logs.length;
    for (let attempt = 0; attempt < 8 && !has(`— ${want} (Shift+W)`, w0); attempt++) {
      const n = logs.length;
      await page.keyboard.down('Shift');
      await page.waitForTimeout(250);
      await page.keyboard.press('KeyW');
      await page.waitForTimeout(250);
      await page.keyboard.up('Shift');
      for (let i = 0; i < 12 && !has('погода боя', n); i++) await page.waitForTimeout(250);
    }
    await waitLog(`— ${want} (Shift+W)`, w0, 10);
    await page.waitForTimeout(1500);
    await shot(name);
  }
  await key('Space', 900);
  await page.waitForTimeout(2500);
  await shot('11_debug_battle');
  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  console.log(logs.filter((l) => /бой Q1[56]/.test(l)).join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});