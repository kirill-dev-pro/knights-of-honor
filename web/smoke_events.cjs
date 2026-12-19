// Smoke событий (Q20) в headless Chromium → кадры docs/smoke/q20/: иконки событий справа на HUD (новое — с
// печатью, прочитанные — без, подсказка со сроком), свиток события (чума: иллюстрация, печать, RU-текст, кнопки,
// описание наведённой кнопки), свиток задания (Грааль) и его принятие клавишей 1, журнал (J) в стиле events.htm с
// таблицей планировщика, свиток воссоединения (Россия) с печатью и журнал после него; с меню Q4 — сохранение и
// загрузка (планировщик из `SaveGame.extras["events"]`, журнал после загрузки). Запуск как у web/smoke.cjs
// (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль); с меню Q4 — адрес с `?play`:
//
//   URL=http://127.0.0.1:8120/?play node web/smoke_events.cjs docs/smoke/q20
//
// Сначала ждёт первое «живое» событие планировщика на скорости ×10 (NATURAL_WAIT_MS, по умолчанию 150 с), затем
// пауза и отладочные вызовы: Shift+E — 13 квестов по кругу, Shift+U — воссоединения текущей эпохи по кругу.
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
  // чистый localStorage: в списке загрузки — только сохранение этого прогона
  await page.evaluate(() => localStorage.clear());
  const broken = () => logs.some((l) => /pageerror|panicked/.test(l));
  const waitLog = async (re, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      const hit = logs.slice(from).find((l) => re.test(l));
      if (hit) return hit;
      if (broken()) break;
      await page.waitForTimeout(250);
    }
    return null;
  };
  for (const re of [/стратегическая карта готова/, /планировщик событий/]) {
    if (!(await waitLog(re))) throw new Error(`нет ${re} в консоли:\n` + logs.join('\n'));
  }
  await page.waitForTimeout(2500);

  // экран 1024×768 по центру окна 1280×900: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) => page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const move = async (x, y, wait = 500) => {
    await page.mouse.move(...at(x, y));
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 700) => {
    await page.keyboard.press(k);
    await page.waitForTimeout(wait);
  };
  // Shift держим дольше кадра: при низком FPS SwiftShader `press('Shift+KeyE')` отпускает его в том же кадре
  const shift = async (k, wait = 700) => {
    await page.keyboard.down('Shift');
    await page.waitForTimeout(150);
    await page.keyboard.press(k, { delay: 100 });
    await page.waitForTimeout(150);
    await page.keyboard.up('Shift');
    await page.waitForTimeout(wait);
  };
  // иконки: x 942…1018, первая сверху y 108, шаг 56, высота 52; свиток 514×432 с (255, 150), колонка текста x 502…732
  const icon = (i) => [980, 108 + 56 * i + 26];
  const journalLine = (re, from) => logs.slice(from).find((l) => l.includes('событие ') && re.test(l));
  // центры кнопок открытого свитка — из строки консоли «свиток #N «…»: кнопки y 280,322»
  const buttonsY = (from) => {
    const l = logs.slice(from).reverse().find((x) => x.includes('свиток #'));
    const m = l && l.match(/кнопки y ([\d,]+)/);
    return m ? m[1].split(',').map(Number) : [];
  };

  // 1. живое событие планировщика: ×10 и ждём первое предложение (журнал печатается в консоль)
  await key('NumpadMultiply', 300);
  const natural = await waitLog(/событие .*(СОБЫТИЕ|ЗАДАНИЕ):/, 0, Number(process.env.NATURAL_WAIT_MS || 150000) / 1000);
  console.log(natural ? 'живое событие: ' + natural : 'живого события не дождались — только отладочные');
  await key('p', 600);
  await move(600, 700, 300);

  // 2. Shift+E — «Чума»: свиток события, наведение на первую кнопку → описание под пергаментом
  let mark = logs.length;
  await shift('KeyE', 1200);
  await move(600, (buttonsY(mark)[0] || 330), 900);
  await shot('02_event_scroll_plague');
  await key('Escape', 500);

  // 3. ещё одно — «Брак»; закрыть. Иконки справа: живое (с печатью) и два прочитанных, подсказка
  await shift('KeyE', 900);
  await key('Escape', 500);
  await move(...icon(0), 900);
  await shot('01_hud_icons_tooltip');

  // 4. до «Грааля» (10-й в круге): свиток задания, принять клавишей 1 — монах при дворе, война с язычниками
  for (let i = 2; i < 9; i++) {
    await shift('KeyE', 500);
    await key('Escape', 300);
  }
  mark = logs.length;
  await shift('KeyE', 1200);
  await move(600, 700, 600);
  await shot('03_quest_scroll_grail');
  await key('Digit1', 1200);
  const chosen = journalLine(/выбрано/, mark);
  console.log('Грааль: ' + (chosen || 'нет строки «выбрано»'));

  // 5. журнал (J): таблица планировщика и последние строки
  await key('KeyJ', 1200);
  await move(600, 740, 400);
  await shot('04_journal');
  await key('Escape', 500);

  // 6. Shift+U до «России» (Средневековье: Болгария, Византия, Османы, Россия, Испания)
  let russia = null;
  for (let i = 0; i < 8 && !russia; i++) {
    mark = logs.length;
    await shift('KeyU', 1100);
    russia = journalLine(/Росси/, mark);
    if (!russia) await key('Escape', 300);
  }
  console.log('воссоединение: ' + (russia || 'нет России в круге эпохи'));
  await move(600, (buttonsY(mark)[0] || 330), 900);
  await shot('05_unite_scroll_russia');

  // 7. принять — держава получает имя; журнал после воссоединения
  mark = logs.length;
  await key('Digit1', 1200);
  const united = await waitLog(/ВОССОЕДИНЕНИЕ:.*отныне/, mark, 5);
  console.log('итог: ' + (united || 'нет строки «отныне носит название»'));
  await key('KeyJ', 1200);
  await move(600, 740, 400);
  await shot('06_journal_after_unite');
  await key('Escape', 400);

  // 8. сохранения Q4 (если есть меню партии): Esc → «Сохранить игру»; ещё одно событие; Esc → «Загрузить игру» →
  //    первое сохранение — планировщик из `SaveGame.extras["events"]`: иконки и журнал как при сохранении
  if (logs.some((l) => l.includes('карта партии'))) {
    await key('Escape', 900);
    mark = logs.length;
    await page.mouse.click(...at(308 + 74 + 133, 129 + 126 + 30));
    const saved = await waitLog(/сохранено в/, mark, 20);
    console.log('сохранение: ' + (saved || 'нет'));
    await page.waitForTimeout(1500);
    await shift('KeyE', 900);
    await key('Escape', 400);
    await key('Escape', 900);
    await page.mouse.click(...at(308 + 74 + 133, 129 + 185 + 30));
    await page.waitForTimeout(1000);
    mark = logs.length;
    await page.mouse.click(...at(712 + 150, 240 + 12));
    const restored = await waitLog(/планировщик событий из сохранения/, mark, 60);
    console.log('загрузка: ' + (restored || 'планировщик не восстановлен'));
    await waitLog(/карта партии/, mark, 60);
    await page.waitForTimeout(2000);
    await key('p', 400);
    await key('KeyJ', 1200);
    await move(600, 740, 400);
    await shot('07_loaded_journal');
    await key('Escape', 400);
  }

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
