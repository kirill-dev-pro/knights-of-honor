// Smoke дипломатии (Q11) в headless Chromium → кадры docs/smoke/q11/: старт кампании, аудиенция (D) с соседом,
// панель «Предложить…» с оценкой ответа, торговый договор (согласие — по логу консоли; при отказе берём
// следующую державу списка), лестница договоров, слухи (Shift+F7) и бегущая строка, значок торговли у
// столицы соседа на политкарте (Num9 — «Дип. отношения»), раскраска по отношениям (Num8).
// Запуск как у web/smoke.cjs (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8131/ node web/smoke_q11.cjs docs/smoke/q11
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
  // чистый localStorage: старые сохранения не мешают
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
  // окно аудиенции (162, 96) 700×560 — src/game/diplomacy.rs: список держав слева (строки по 15 от y = 66),
  // кнопки действий в правой части: колонка x = 244, строки y = 196 + 23·i, ширина 214
  const W = { x: 162, y: 96 };
  const win = (x, y) => [W.x + x, W.y + y];
  const action = (i, col = 0) => win(244 + col * 222 + 107, 196 + i * 23 + 9);
  const listRow = (i) => win(110, 66 + i * 15 + 6);

  // старт кампании: «Один игрок» → «Европа» → «Начать» (держава по умолчанию — как в web/smoke_start.cjs)
  await click(890, 271, 900);
  await click(880, 271, 1500);
  const before = logs.length;
  await click(861 + 63, 687 + 26, 600);
  await waitLog('карта партии', before);
  await waitLog('дипломатия: отношения заведены', before, 30);
  await page.waitForTimeout(2500);
  // пауза ядра: ходы ИИ не мешают кадрам
  await key('p', 400);
  await hover(1000, 400, 300);
  await shot('01_campaign_start');

  // 1. D — аудиенция с соседом
  await key('d', 1200);
  await shot('02_audience_neighbour');

  // 2. «Предложить…» → торговый договор; подсказка оценки ответа в нижней строке окна
  let accepted = false;
  for (let row = 0; row < 12 && !accepted; row++) {
    if (row > 0) await click(...listRow(row), 900);
    await click(...action(0), 900);
    await hover(...action(0), 900);
    if (row === 0) await shot('03_offer_panel_trade_verdict');
    const n = logs.length;
    await click(...action(0), 1200);
    const said = logs.slice(n).filter((l) => l.includes('дипломатия: Propose(Trade)'));
    said.forEach((l) => console.log(l));
    accepted = said.some((l) => l.includes('согласие'));
  }
  if (!accepted) console.log('торговый договор никто не принял — кадры дальше без значка');
  await hover(...win(600, 140), 700);
  await shot('04_trade_signed_ladder');

  // 3. Shift+F7 — слухи (справа), бегущая строка внизу карты
  await page.keyboard.down('Shift');
  await page.waitForTimeout(150);
  await page.keyboard.press('F7', { delay: 100 });
  await page.waitForTimeout(150);
  await page.keyboard.up('Shift');
  await page.waitForTimeout(900);
  await shot('05_rumors');
  // окна по центру и справа взаимоисключающие (ui.rs): открытые слухи закрыли аудиенцию — один Esc
  await key('Escape', 500);

  // 4. Num9 — политкарта «Дип. отношения»: значок торговли у столицы соседа
  await key('Numpad9', 1500);
  // отдалить: столица соседа (Шотландии у Англии) уходит за верхний край
  await hover(512, 300, 300);
  await page.mouse.wheel(0, 200);
  await page.waitForTimeout(1200);
  await hover(512, 120, 600);
  await shot('06_polit_stance_trade_icon');

  // 5. Num8 — раскраска по отношениям к нам
  await key('Numpad8', 1500);
  await shot('07_polit_relations');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  logs.filter((l) => l.includes('дипломатия:')).forEach((l) => console.log(l));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  await browser.close();
  if (!accepted) process.exit(2);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
