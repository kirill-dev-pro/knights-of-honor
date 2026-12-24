// Smoke веры (Q12) в headless Chromium → кадры docs/smoke/q12/: старт кампании (католики, держава по
// умолчанию — Англия), окно «Церковь» (C): вера державы и папство; своя провинция — обращение (подсказка цены и
// шансов), ассимиляция, смена веры; благочестие копится на скорости 10 — пожертвование папе (лог консоли
// «вера: Donate»); религиозный вид Num4 по живой вере.
// Запуск как у web/smoke.cjs (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8121/ node web/smoke_q12.cjs docs/smoke/q12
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
  const waitLog = async (s, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      if (logs.slice(from).some((l) => l.includes(s))) return;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет «${s}» в консоли:\n` + logs.join('\n'));
  };
  await waitLog('стратегическая карта готова');
  await waitLog('карта партии');
  await page.waitForTimeout(2500);

  // экран 1024×768 по центру окна 1280×900: смещение (128, 66)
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
  // окно «Церковь» (162, 96) 700×560 — src/game/religion.rs: левая колонка x = 16 (папство: кнопки
  // «Пожертвовать» / «Просить прощения» на y = 204), правая x = 360 (провинция: «Обратить» y = 103,
  // «Ассимилировать» y = 127; смена веры с y = 270, шаг 24)
  const W = { x: 162, y: 96 };
  const win = (x, y) => [W.x + x, W.y + y];

  // старт кампании: «Один игрок» → «Европа» → «Начать»
  await click(890, 271, 900);
  await click(880, 271, 1500);
  const before = logs.length;
  await click(861 + 63, 687 + 26, 600);
  await waitLog('карта партии', before);
  await waitLog('вера: заведена', before, 30);
  await page.waitForTimeout(2500);
  await key('p', 400);
  await hover(1000, 400, 300);
  await shot('01_campaign_start');

  // 1. C — окно «Церковь» без выбранной провинции: вера, папа, счёт отлучения
  await key('c', 1200);
  await hover(...win(96, 213), 900);
  await shot('02_church_papacy_donate_tip');
  await key('c', 500);

  // 2. своя провинция (центр карты у столицы) → «Церковь»: обращение, ассимиляция, смена веры
  await click(512, 384, 900);
  await key('Escape', 400);
  await key('c', 1200);
  await hover(...win(520, 112), 900);
  await shot('03_province_convert_tip');
  await hover(...win(520, 279), 900);
  await shot('04_change_religion_tip');
  await key('c', 500);

  // 3. благочестие копится: скорость 10 (Numpad *), ~40 с (порог 1000; замеры 960–1040 — на 32 с
  // погранично: раз в три прогона не хватает), пауза → пожертвование папе
  await key('p', 300);
  await key('NumpadMultiply', 300);
  await page.waitForTimeout(40000);
  await key('p', 400);
  await key('c', 1200);
  const n = logs.length;
  const gave = () => logs.slice(n).some((l) => l.includes('вера: Donate') && l.includes('принято'));
  await click(...win(96, 213), 1200);
  // идёт крестовый поход — в окне лишняя строка, кнопка на строку ниже
  if (!gave()) await click(...win(96, 229), 1200);
  const donated = gave();
  logs.slice(n).filter((l) => l.includes('вера:')).forEach((l) => console.log(l));
  await hover(...win(600, 500), 600);
  await shot('05_donated_to_pope');
  await key('c', 500);

  // 4. Num4 — религиозный вид по живой вере (цвета состояний, штриховка иноверных провинций)
  await key('Numpad4', 1500);
  await hover(512, 300, 300);
  await page.mouse.wheel(0, 300);
  await page.waitForTimeout(1500);
  await hover(1000, 700, 600);
  await shot('06_religion_view');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  await browser.close();
  if (!donated) {
    console.log('пожертвование не прошло (мало благочестия?)');
    process.exit(2);
  }
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
