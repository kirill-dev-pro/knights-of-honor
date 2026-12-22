// Смоук realtime-боя (Q28) в headless Chromium → кадры docs/smoke/q28/: кампания за Францию (как
// web/smoke_q16.cjs), Shift+G — отладочный бой сразу в боевом виде: расстановка на карте-шаблоне, выбор
// рамкой, протяжка ПКМ (место и сторона строя), Space — бой, приказ «бить» по отряду врага, схватка,
// фильтры, камера по миникарте; затем Shift+S дважды — осада и штурм города со стеной. Запуск:
//
//   python3 web/serve.py 8128 web/dist &
//   URL=http://127.0.0.1:8128/ PWCORE=… CHROME=… node web/smoke_q28.cjs docs/smoke/q28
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
  await page.goto(process.env.URL || 'http://127.0.0.1:8128/', { waitUntil: 'load' });
  await page.evaluate(() => localStorage.clear());
  const has = (s, from = 0) => logs.slice(from).some((l) => l.includes(s));
  const waitLog = async (s, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      if (has(s, from)) return;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет «${s}» в консоли:\n` + logs.slice(-40).join('\n'));
  };
  await waitLog('стратегическая карта готова');
  await waitLog('карта партии');
  await waitLog('армии: граф карты');
  await page.waitForTimeout(2500);

  // экран 1024×768 по центру окна 1280×900: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const click = async (x, y, wait = 600, button = 'left') => {
    await page.mouse.move(...at(x, y));
    await page.mouse.down({ button });
    await page.waitForTimeout(120);
    await page.mouse.up({ button });
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 600) => {
    await page.keyboard.down(k);
    await page.waitForTimeout(120);
    await page.keyboard.up(k);
    await page.waitForTimeout(wait);
  };
  const drag = async (x0, y0, x1, y1, button, name) => {
    await page.mouse.move(...at(x0, y0));
    await page.waitForTimeout(120);
    await page.mouse.down({ button });
    for (let i = 1; i <= 8; i++) {
      await page.mouse.move(...at(x0 + ((x1 - x0) * i) / 8, y0 + ((y1 - y0) * i) / 8));
      await page.waitForTimeout(60);
    }
    if (name) await shot(name);
    await page.mouse.up({ button });
    await page.waitForTimeout(500);
  };
  // Shift+клавиша с повторами: на медленном headless нажатие иногда не попадает в кадр Bevy
  const shiftKey = async (k, s, from, tries = 5) => {
    for (let a = 0; a < tries && !has(s, from); a++) {
      await page.keyboard.down('Shift');
      await page.waitForTimeout(250);
      await page.keyboard.press(k);
      await page.waitForTimeout(250);
      await page.keyboard.up('Shift');
      for (let i = 0; i < 16 && !has(s, from); i++) await page.waitForTimeout(250);
    }
    await waitLog(s, from, 20);
  };

  // 0. старт кампании: «Один игрок» → «Европа» → Франция → «Играть»
  await click(890, 271, 900);
  await click(880, 271, 1500);
  await click(400, 370, 900);
  const before = logs.length;
  await click(861 + 63, 687 + 26, 600);
  await waitLog('карта партии', before);
  await page.waitForTimeout(2500);
  // Tab — армия короля; найм 3 отрядов из стартовой казны (вкладка «Край»), как в smoke_q16
  await key('Tab', 1200);
  await click(190 + 33, 617 + 24, 900);
  await click(560 + 292, 354, 700);
  for (const i of (process.env.ROWS || '0,0,0').split(',').map(Number)) {
    await click(560 + 318, 300 + 80 + 26 * i, 700);
  }
  await click(560 + 416, 540, 600);

  // 1. Shift+G — бой в боевом виде: поле по карте-шаблону, расстановка
  const b0 = logs.length;
  await shiftKey('KeyG', 'бой Q28: поле', b0);
  await waitLog('бой Q28: карта', b0, 60);
  await page.waitForTimeout(3000);
  await shot('01_deploy');
  // 2. рамка по полю — свои отряды; протяжка ПКМ ставит строй лицом
  await drag(60, 110, 960, 620, 'left', '02_band');
  await shot('03_selected');
  await drag(500, 330, 600, 330, 'right', '04_place_facing');
  await page.waitForTimeout(600);
  await shot('05_placed');
  // 3. Space — бой; A — все, камера — на врага по миникарте, ПКМ по полю — вперёд
  await key('Space', 700);
  await waitLog('бой Q16: бой начат', b0, 20);
  await key('KeyA', 300);
  await click(909 + 40, 703, 900);
  await shot('06_enemy_half');
  await click(480, 330, 150, 'right');
  await click(480, 330, 300, 'right');
  await waitLog('бой Q28: приказ', b0, 20);
  const fps = await page.evaluate(
    () =>
      new Promise((done) => {
        let n = 0;
        const t0 = performance.now();
        const step = () => {
          n += 1;
          const dt = performance.now() - t0;
          if (dt < 4000) requestAnimationFrame(step);
          else done((n * 1000) / dt);
        };
        requestAnimationFrame(step);
      }),
  );
  console.log(`кадров/с (SwiftShader): ${fps.toFixed(1)}`);
  await shot('07_march');
  const n = Number(process.env.MELEE || 10);
  for (let i = 0; i < n; i++) {
    await page.waitForTimeout(4000);
    await shot(`08_battle_${String(i).padStart(2, '0')}`);
    if (has('бой Q15: исход', b0)) break;
  }
  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  console.log(logs.filter((l) => /бой Q(1[56]|28)|осада Q17/.test(l)).join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
