// Smoke Q5b (беспорядки и улучшение города) в headless Chromium → кадры docs/smoke/q5b/:
//   01 — страница «Город»: подсказка кнопки «Улучшить город» (в 1.05 вручную не улучшают, цена и выгода
//        следующего уровня — справкой);
//   02 — настроения (H) в спокойном городе: средства погашены;
//   03 — Shift+D (консоль `disorder`): беспорядки, «Слово» погашено — не хватает золота (NoGold);
//   04 — подсказка «Казнить» во время беспорядков (−50 % жителей, 1 очко Силы);
//   05 — после казни: город спокоен, сообщение с ценой;
//   06 — снова беспорядки, Shift+F (+5000 золота): «Пиво» погашено — нужна таверна (постройка 0x1f);
//   07 — «Слово» дано: беспорядки отложены на 600 с;
//   08 — таверна построена, снова беспорядки: «Пиво» доступно;
//   09 — пиво выкачено: город спокоен;
//   10 — подсказка группы «Династия»: фактор всей державы, одинаков во всех провинциях.
// Окружение — как у web/smoke.cjs: PWCORE, CHROME, URL; SMOKE_LOGS=1 — вывести консоль.
//
//   PWCORE=/path/to/node_modules/playwright-core CHROME=... URL=http://127.0.0.1:8080/ \
//     node web/smoke_unrest.cjs docs/smoke/q5b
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

  // экран 1024×768 по центру 1280×900: смещение (128, 66); окно города — с y = 51
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const wait = (ms) => page.waitForTimeout(ms);
  const slot = (i) => at(20 + 70 * (i % 3) + 33, 51 + 147 + 51 * Math.floor(i / 3) + 20);
  const cell = (i) => at(251 + 14 + 72 * (i % 5) + 33, 147 + 87 + 43 * Math.floor(i / 5) + 20);
  const tab = (i) => at(251 + [6, 129, 255][i] + 60, 147 + 32 + 22);
  // закладки страниц справа от колонки: 0 — постройки, 1 — город, 2 — настроения
  const pageTab = (i) => at(250 + 23, 118 + 44 * i + 20);
  const upgrade = at(125, 51 + 162 + 11);
  // средства от беспорядков на странице настроений: 72×20 с x = 14 + 76·i, y = 456
  const remedy = (i) => at(14 + 76 * i + 36, 51 + 456 + 10);
  const buy = at(201 + 21, 51 + 528 + 15);
  const key = async (k) => {
    await page.keyboard.press(k);
    await wait(250);
  };
  // Shift держим через несколько кадров: иначе Bevy видит отпускание Shift в том же кадре, что и букву
  const shiftKey = async (k) => {
    await page.keyboard.down('Shift');
    await wait(400);
    await page.keyboard.down(k);
    await wait(400);
    await page.keyboard.up(k);
    await wait(300);
    await page.keyboard.up('Shift');
    await wait(300);
  };
  const hover = async (p) => {
    await page.mouse.move(p[0] + 30, p[1] + 30);
    await wait(150);
    await page.mouse.move(...p);
    await wait(500);
  };

  // пауза на всё время: такты не идут, состояние меняют только действия
  await key('KeyP');
  await key('Space');
  await wait(900);

  await page.mouse.click(...pageTab(1));
  await wait(500);
  await hover(upgrade);
  await shot('01_town_page_upgrade_info');

  await key('KeyH');
  await wait(400);
  await hover(remedy(0));
  await shot('02_mood_calm_remedies_off');

  await shiftKey('KeyD');
  await wait(300);
  await hover(remedy(2));
  await shot('03_riot_word_no_gold');

  await hover(remedy(0));
  await shot('04_riot_kill_tooltip');

  await page.mouse.click(...remedy(0));
  await wait(400);
  await hover(remedy(0));
  await shot('05_after_kill');

  await shiftKey('KeyD');
  await shiftKey('KeyF');
  await wait(300);
  await hover(remedy(1));
  await shot('06_riot_beer_needs_inn');

  await page.mouse.click(...remedy(2));
  await wait(400);
  await hover(remedy(2));
  await shot('07_word_promised');

  // таверна (вкладка «экономические», вторая ячейка) — мгновенно за золото
  await page.mouse.click(...pageTab(0));
  await wait(400);
  await page.mouse.click(...slot(17));
  await wait(400);
  await page.mouse.click(...tab(1));
  await wait(300);
  await page.mouse.click(...cell(1));
  await wait(400);
  await shiftKey('KeyF');
  await page.mouse.click(...buy);
  await wait(500);
  await page.mouse.click(...pageTab(2));
  await wait(400);
  await shiftKey('KeyD');
  await hover(remedy(1));
  await shot('08_inn_built_beer_ready');

  await page.mouse.click(...remedy(1));
  await wait(400);
  await hover(remedy(1));
  await shot('09_after_beer');

  // строка «Династия» (под «Державой» с одной строкой «Сила державы»): фактор всей державы (Q23d)
  await hover(at(120, 51 + 90 + 39 + 15 + 20));
  await shot('10_dynasty_kingdom_wide');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|ERROR/.test(l));
  if (bad.length) console.log('ошибки:\n' + bad.join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
