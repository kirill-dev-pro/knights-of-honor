// Smoke дипломатии (Q11) в headless Chromium → кадры docs/smoke/q11/: старт кампании, свиток «Аудиенция» (D) с
// соседом, «Предложить…» → договор: торговля или, если она уже есть, пакт (просит прибавки — платим), ответ и бегущая строка, политкарта:
// Num9 — «Дип. отношения», Num8 — раскраска по отношению и значок договора у соседа.
// Код возврата 2 — договор не подписан (по логу консоли).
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
  const loaded = async (from) => {
    await waitLog('стратегическая карта готова', from);
    await waitLog('карта партии', from);
    await page.waitForTimeout(2500);
  };
  await loaded(0);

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
  // свиток «Аудиенция» (242, 184) 540×400 — src/game/audience.rs: строки по правому краю x = 734, по 25 от y = 370
  const line = (i) => [719, 382 + i * 25];

  // зерно партии — от часов: сосед может уже торговать с нами (тогда предложат пакт), воевать или отказать.
  // Не подписал — новая партия, до трёх попыток
  let accepted = false;
  for (let k = 0; k < 3 && !accepted; k++) {
    if (k > 0) {
      const from = logs.length;
      await page.reload({ waitUntil: 'load' });
      await loaded(from);
    }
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

    // 2. «Предложить…» → вторая строка: следующая ступень договоров (торговля, пакт, союз)
    await click(...line(0), 900);
    await hover(...line(1), 700);
    await shot('03_offer_lines');
    const n = logs.length;
    const said = (s) =>
      logs.slice(n).some((l) => /аудиенция: (Trade|NonAggression|Alliance)/.test(l) && l.includes(s));
    await click(...line(1), 1200);
    // ответа в логе нет — просят прибавки: «согласен»
    if (!said('→')) await click(...line(0), 1200);
    accepted = said('Accepted');
    await shot('04_treaty_answer');
    if (!accepted) console.log(`попытка ${k + 1}: договор не подписан`);
  }
  // «Хорошо» возвращает к началу разговора, Esc закрывает свиток
  await click(...line(0), 700);
  await shot('05_back_to_talk');
  await key('Escape', 500);

  // 3. Политкарта: Num9 — договоры; карта отдалена и сдвинута на север, к соседу
  await key('Numpad9', 1500);
  await hover(512, 300, 300);
  await page.mouse.wheel(0, 200);
  await page.waitForTimeout(1200);
  await page.keyboard.down('ArrowUp');
  await page.waitForTimeout(700);
  await page.keyboard.up('ArrowUp');
  await page.waitForTimeout(600);
  await shot('06_polit_stance');

  // 4. Num8 — раскраска по отношению к нам, значки договоров
  await key('Numpad8', 1500);
  await shot('07_polit_relations');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  logs.filter((l) => /дипломатия:|аудиенция:/.test(l)).forEach((l) => console.log(l));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  await browser.close();
  if (!accepted) process.exit(2);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
