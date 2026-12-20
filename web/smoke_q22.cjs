// Smoke концовок, счёта и сохранений (Q22) в headless Chromium → кадры docs/smoke/q22/: старт кампании → Esc-меню
// → окно «Сохранить игру» (название с клавиатуры, сохранение; повторно — перезапись выбранного слота с
// подтверждением) → «Сохраненные игры» в партии (загрузка с подтверждением) → «Настройки»: автосохранение
// 15 мин → Shift+A (автосохранение сейчас) → «Отставка» с подтверждением → картина «Отставка!» → «Далее...» →
// «Счёт игры» (Всего, Армия, Знать) → «Выход» в главное меню → загрузка сохранения со стартового экрана →
// Shift+Z (все провинции игроку) → картина военной победы → счёт (Экономика) → главное меню.
// Музыка экранов (Q24 `MusicOverride`): отставка — «Echo in Eternity», победа — «March of Honor» + вестник
// «coquer europe», счёт — «Pride or Pain», главное меню — снова menu (`data-koh-music`).
// Запуск как у web/smoke.cjs (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8123/ node web/smoke_q22.cjs docs/smoke/q22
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
  await page.reload({ waitUntil: 'load' });
  const waitLog = async (s, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      if (logs.slice(from).some((l) => l.includes(s))) return;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет «${s}» в консоли:\n` + logs.join('\n'));
  };
  // музыка экранов (Q24 `data-koh-music` = «состояние:трек», `data-koh-voice` — последняя реплика)
  const attr = (name) => page.evaluate((n) => document.documentElement.getAttribute(n) || '', name);
  const waitAttr = async (name, prefix, secs = 20) => {
    for (let i = 0; i < secs * 4; i++) {
      const v = await attr(name);
      if (v.startsWith(prefix) || (name === 'data-koh-voice' && v.includes(prefix))) {
        console.log(`${name} = ${v}`);
        return v;
      }
      await page.waitForTimeout(250);
    }
    throw new Error(`${name}: нет «${prefix}», сейчас «${await attr(name)}»`);
  };
  const print = (from, re) => logs.slice(from).filter((l) => re.test(l)).forEach((l) => console.log(l));
  await waitLog('стратегическая карта готова');
  await waitLog('концовки:');
  await page.waitForTimeout(2000);

  // экран 1024×768 по центру окна 1280×900: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const click = async (x, y, wait = 700) => {
    await page.mouse.click(...at(x, y));
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 700) => {
    await page.keyboard.press(k, { delay: 60 });
    await page.waitForTimeout(wait);
  };
  const shiftKey = async (k, wait = 900) => {
    await page.keyboard.down('Shift');
    await page.waitForTimeout(120);
    await page.keyboard.press(k, { delay: 100 });
    await page.waitForTimeout(120);
    await page.keyboard.up('Shift');
    await page.waitForTimeout(wait);
  };
  // отладочная клавиша, пока в консоли не появится отклик (в медленном кадре headless нажатие бывает потеряно)
  const shiftKeyUntil = async (k, s, wait = 1200) => {
    const from = logs.length;
    for (let i = 0; i < 4; i++) {
      await shiftKey(k, wait);
      if (logs.slice(from).some((l) => l.includes(s))) return;
    }
    throw new Error(`Shift+${k}: нет «${s}»`);
  };
  // Esc-меню `menu.in2` 408×510 по центру (308, 129): пункты 74 + 267/2, y = 67/126/185/244 + 30
  const MENU = { prefs: [515, 226], save: [515, 285], load: [515, 344], retire: [515, 403] };
  const menu = async (item, wait = 900) => {
    await key('Escape', 700);
    await click(...MENU[item], wait);
  };
  // окна сохранения `save_dlg.in2` / `load_dlg.in2` (299, 163): строка 0 списка, кнопка «Сохранить»/«Загрузить»
  const ROW0 = [299 + 16 + 120, 163 + 86 + 10];
  const DLG_OK = [299 + 159 + 50, 163 + 341 + 11];
  // подтверждение `confirm_dlg.in2` 297×171 по центру (363, 298): «Да» 25,127 120×26, «Нет» 151,127
  const YES = [363 + 25 + 60, 298 + 127 + 13];

  // старт кампании: «Один игрок» → «Европа» → «Начать» (держава по умолчанию — как в web/smoke_start.cjs)
  await click(890, 271, 900);
  await click(880, 271, 1500);
  let n = logs.length;
  await click(861 + 63, 687 + 26, 600);
  await waitLog('карта партии', n);
  // мир идёт: такты копят счётчики (окна сохранения и подтверждения его останавливают)
  await page.waitForTimeout(12000);
  await shot('01_campaign');

  // 1. «Сохранить игру»: название по умолчанию стираем, набираем своё, «Сохранить»
  await menu('save');
  await shot('02_save_dialog_default_name');
  for (let i = 0; i < 70; i++) await page.keyboard.press('Backspace');
  await page.keyboard.type('Smoke Q22 - first save', { delay: 40 });
  await page.waitForTimeout(500);
  await shot('03_save_dialog_typed');
  n = logs.length;
  await click(...DLG_OK, 900);
  await waitLog('сохранено в koh.save.1: Smoke Q22 - first save', n, 20);
  await shot('04_saved_toast');

  // 2. повторно: выбрать строку → название из слота → «Сохранить» → подтверждение перезаписи → «Да»
  await menu('save');
  await click(...ROW0, 700);
  await shot('05_save_dialog_row_selected');
  await click(...DLG_OK, 900);
  await shot('06_overwrite_confirm');
  n = logs.length;
  await click(...YES, 900);
  await waitLog('сохранено в koh.save.1', n, 20);

  // 3. «Сохраненные игры» в партии: строка → «Загрузить» → «Да»
  await menu('load');
  await click(...ROW0, 700);
  await shot('07_load_dialog');
  await click(...DLG_OK, 900);
  await shot('08_load_confirm');
  n = logs.length;
  await click(...YES, 900);
  await waitLog('загружено koh.save.1', n, 30);
  await waitLog('карта партии', n, 30);
  await page.waitForTimeout(12000);

  // 4. «Настройки»: автосохранение 15 мин (кружок `autosave_int_1` 131,211 от окна 299,99), Esc; Shift+A
  await menu('prefs');
  n = logs.length;
  await click(299 + 131 + 8, 99 + 211 + 10, 700);
  await waitLog('автосохранение: каждые 15 игровых мин.', n, 10);
  await shot('09_prefs_autosave_15');
  await key('Escape', 700);
  n = logs.length;
  await shiftKeyUntil('A', 'отладка: Shift+A');
  await waitLog('автосохранение в koh.save.auto', n, 20);
  await shot('10_autosave_toast');
  await menu('save');
  await shot('11_save_dialog_with_autosave');
  await key('Escape', 700);

  // 5. «Отставка» → подтверждение → картина «Отставка!» → «Далее...» → счёт
  await menu('retire');
  await shot('12_retire_confirm');
  n = logs.length;
  await click(...YES, 1500);
  await waitLog('концовка: отставка', n, 20);
  await waitLog('счёт:', n, 10);
  print(n, /концовка:|счёт:/);
  await page.waitForTimeout(1500);
  await shot('13_end_retire');
  await waitAttr('data-koh-music', 'retire:Echo in Eternity');
  await click(465 + 50, 662 + 10, 1500);
  await shot('14_score_total');
  await waitAttr('data-koh-music', 'score:Pride or Pain');
  await click(102 + 42, 187 + 42, 900); // «Армия»
  await shot('15_score_military');
  await click(844 + 42, 297 + 42, 900); // «Знать»
  await shot('16_score_knights');
  n = logs.length;
  await click(861 + 63, 687 + 26, 1500); // «Выход»
  await waitLog('счёт: выход в главное меню', n, 10);
  await shot('17_main_menu');
  await waitAttr('data-koh-music', 'menu:');

  // 6. «Один игрок» → «Сохраненные игры» → первое (новейшее — автосохранение) → Shift+Z → военная победа
  await click(890, 271, 900);
  await click(880, 311, 1200);
  await shot('18_load_list_main_menu');
  n = logs.length;
  await click(712 + 150, 240 + 10, 900);
  await waitLog('загружено koh.save.auto', n, 30);
  await waitLog('карта партии', n, 30);
  await page.waitForTimeout(2500);
  n = logs.length;
  await shiftKeyUntil('Z', 'отладка: Shift+Z', 2500);
  await waitLog('концовка: военная победа', n, 30);
  print(n, /отладка: Shift\+Z|концовка:|счёт:/);
  await page.waitForTimeout(1500);
  await shot('19_end_military_victory');
  await waitAttr('data-koh-music', 'victory:March of Honor');
  await waitAttr('data-koh-voice', 'вестник: coquer europe');
  await key('Enter', 1500);
  await shot('20_score_victory_total');
  await waitAttr('data-koh-music', 'score:Pride or Pain');
  await click(102 + 42, 297 + 42, 900); // «Экономика»
  await shot('21_score_economy');
  await click(844 + 42, 187 + 42, 900); // «Держава»
  await shot('22_score_kingdom');
  n = logs.length;
  await click(861 + 63, 687 + 26, 1500);
  await waitLog('счёт: выход в главное меню', n, 10);

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  // ошибки загрузки (favicon 404, обрыв соединений python http.server при закрытии) — не игра
  const net = logs.filter((l) => /Failed to load resource/.test(l));
  if (net.length) console.log(`ошибки загрузки ресурсов: ${net.length} (favicon, обрывы соединений сервера)`);
  const bad = logs.filter((l) => /pageerror|panicked/.test(l) || (/error:/.test(l) && !/Failed to load resource/.test(l)));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  await browser.close();
  if (bad.length) process.exit(2);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
