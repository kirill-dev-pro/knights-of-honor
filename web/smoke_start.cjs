// Smoke старта кампании (Q4) в headless Chromium → кадры docs/smoke/q4/: главное меню, «Один игрок»,
// экран выбора (карта, подсветка под курсором, смена эпохи, список держав, сложность), старт партии
// (стратегическая карта с настоящими уровнями городов и зон, ряд населения), сохранение из меню Esc,
// загрузка из «Восстановить игру» — вид и казна как при сохранении. Запуск как у web/smoke.cjs
// (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8104/ node web/smoke_start.cjs docs/smoke/q4
//
// Скриптам прочих окон меню не нужно: им — адрес с `?play` (сразу партия по умолчанию).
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
  // чистый localStorage: старые сохранения не мешают списку
  await page.evaluate(() => localStorage.clear());
  const has = (s) => logs.some((l) => l.includes(s));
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
  const shot = (name) => page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const move = async (x, y, wait = 500) => {
    await page.mouse.move(...at(x, y));
    await page.waitForTimeout(wait);
  };
  const click = async (x, y, wait = 700) => {
    await page.mouse.click(...at(x, y));
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 600) => {
    await page.keyboard.press(k);
    await page.waitForTimeout(wait);
  };
  // центр прямоугольника раскладки start_europe.in2
  const mid = (x, y, w, h) => [x + w / 2, y + h / 2];

  // 1. главное меню (кадр VM 01): «Один игрок» под курсором
  await move(890, 271);
  await shot('01_main_menu');

  // 2. «Один игрок» (кадр VM 07)
  await click(890, 271, 900);
  await move(880, 271);
  await shot('02_single_player');

  // 3. «Европа» → экран выбора: Средневековье, Англия выбрана (красная), карта
  await click(880, 271, 1500);
  await move(10, 10, 600);
  await shot('03_select_high_england');

  // 4. подсветка провинции под курсором (Франция) и щелчок — выбор державы
  //    (Пиренеи и прочие горы в realms.bmp — id 0, не провинция)
  await move(400, 370, 700);
  await shot('04_select_hover_france');
  await click(400, 370, 900);
  await move(10, 10, 400);
  await shot('05_select_france');

  // 5. ранняя эпоха (800): та же держава, если она есть, иначе — по умолчанию
  await click(...mid(27, 282, 149, 53), 1200);
  await move(10, 10, 400);
  await shot('06_select_early');

  // 6. список держав (view_list), сложность «тяжело», щелчок по державе в списке
  await click(...mid(876, 132, 85, 85), 900);
  await move(10, 10, 300);
  await shot('07_select_list_early');
  await click(...mid(27, 116, 149, 53), 1000); // поздняя эпоха
  await click(...mid(860, 466, 100, 33), 500); // тяжело
  await click(245 + 140 * 0 + 60, 88 + 33 * 1 + 15, 700); // столбец 1, строка 2
  await move(10, 10, 300);
  await shot('08_select_list_late_hard');

  // 7. снова карта и старт
  await click(...mid(876, 226, 85, 85), 900);
  await move(10, 10, 300);
  await shot('09_select_map_late');
  const before = logs.length;
  await click(...mid(861, 687, 126, 53), 600);
  await waitLog('карта партии', before);
  await page.waitForTimeout(2500);
  await move(1000, 400, 400);
  await shot('10_campaign_start');

  // 8. приблизить к столице (она в центре экрана): город по настоящему уровню, ряд населения над ним
  await move(512, 330, 300);
  for (let i = 0; i < 2; i++) {
    await page.mouse.wheel(0, -200);
    await page.waitForTimeout(250);
  }
  await page.waitForTimeout(1200);
  await shot('11_capital_zoom_population');

  // 9. пауза, затем Esc → меню → «Сохранить игру»: тост и запись в localStorage
  await key('p', 300);
  await key('Escape', 800);
  await shot('12_menu');
  const beforeSave = logs.length;
  await click(308 + 74 + 133, 129 + 126 + 30, 900);
  await waitLog('сохранено в', beforeSave, 20);
  await shot('13_saved_toast');

  // 10. меняем состояние: снять паузу, подождать, отъехать картой, политкарта
  await key('p', 300);
  await page.waitForTimeout(8000);
  await key('m', 900);
  await page.mouse.wheel(0, 900);
  await page.waitForTimeout(1200);
  await shot('14_changed_state');

  // 11. Esc → «Загрузить игру» → список → первое сохранение: вид, окна, казна — как в кадре 13
  await key('Escape', 800);
  await click(308 + 74 + 133, 129 + 185 + 30, 1000);
  await move(712 + 150, 240 + 12, 500);
  await shot('15_load_list');
  const beforeLoad = logs.length;
  await click(712 + 150, 240 + 12, 600);
  await waitLog('загружено', beforeLoad, 20);
  await waitLog('карта партии', beforeLoad, 60);
  await page.waitForTimeout(1500);
  await key('p', 300);
  await move(1000, 400, 400);
  await shot('16_loaded');

  // 12. главное меню после «Выйти из партии»: «Восстановить игру» теперь доступна
  await key('Escape', 800);
  await click(308 + 74 + 133, 129 + 244 + 30, 1000);
  await click(890, 271, 900);
  await move(880, 311, 400);
  await shot('17_single_player_with_save');

  const saves = await page.evaluate(() => localStorage.getItem('koh.saves'));
  console.log('koh.saves =', saves);
  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  else console.log(logs.filter((l) => /партия:|сохранено|загружено|карта партии/.test(l)).join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
