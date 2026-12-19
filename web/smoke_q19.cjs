// Smoke выборов императора (Q19) в headless Chromium → кадры docs/smoke/q19/: строка «Выборы императора через …»
// под «Силой державы», окно Y без выборов (рейтинг Силы), плановые выборы по Shift+Y (отладочный хук вместо
// полутора часов игры): кандидаты и выборщики с очками, голос игрока, если он выборщик (или выдвижение, если
// кандидат), подсказка со слагаемыми формулы, итог; затем F5 → «Заявить о своих правах» → итог заявки (7
// выборщиков, единогласие) и войны в строке сообщений.
// Запуск как у web/smoke.cjs (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8123/ node web/smoke_q19.cjs docs/smoke/q19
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
  const shiftKey = async (k, wait = 900) => {
    await page.keyboard.down('Shift');
    await page.waitForTimeout(120);
    await page.keyboard.press(k, { delay: 100 });
    await page.waitForTimeout(120);
    await page.keyboard.up('Shift');
    await page.waitForTimeout(wait);
  };
  // окно выборов (162, 96) 700×560 — src/game/elections.rs: строки выборщиков y = 204 + 24·i,
  // кнопки стадии y = 486 (высота 22): x = 24 + 212·i шириной 200 (голос), 24 / 236 (выдвижение), 24 / 256 (ответ)
  const W = { x: 162, y: 96 };
  const win = (x, y) => [W.x + x, W.y + y];
  const BTN_Y = 486 + 11;

  // старт кампании: «Один игрок» → «Европа» → «Начать» (держава по умолчанию — как в web/smoke_start.cjs)
  await click(890, 271, 900);
  await click(880, 271, 1500);
  const before = logs.length;
  await click(861 + 63, 687 + 26, 600);
  await waitLog('карта партии', before);
  await waitLog('дипломатия: отношения заведены', before, 30);
  await page.waitForTimeout(2500);
  // пауза ядра: такты не мешают кадрам (выборы по Shift+Y идут и на паузе)
  await key('p', 400);
  await hover(1000, 400, 300);
  await shot('01_campaign_hud_next_elections');

  // 1. Y — окно без выборов: срок и рейтинг Силы (два кандидата и пять выборщиков ближайших выборов)
  await key('y', 1200);
  await hover(...win(300, 120 + 2 * 24 + 6), 800);
  await shot('02_power_board');
  await key('y', 600);

  // 2. Shift+Y — плановые выборы сейчас
  let n = logs.length;
  await shiftKey('KeyY', 1500);
  await waitLog('выборы:', n, 20);
  const started = logs.slice(n).filter((l) => l.includes('выборы:'));
  started.forEach((l) => console.log(l));
  await hover(...win(300, 204 + 8), 900);
  await shot('03_election_window_scores_tip');

  // 3. ход игрока: кандидат — выдвинуться; выборщик — голос за первого кандидата
  const stage = started.join('\n');
  n = logs.length;
  if (/стадия Nomination/.test(stage)) {
    await hover(...win(124, BTN_Y), 700);
    await shot('04_player_nomination');
    await click(...win(124, BTN_Y), 1500);
  } else if (/стадия Voting/.test(stage)) {
    await hover(...win(124, BTN_Y), 700);
    await shot('04_player_vote_tip');
    await click(...win(124, BTN_Y), 1500);
  } else {
    console.log('игрок на этих выборах не участвует — итог сразу');
  }
  // проигрыш игрока-кандидата — ответ: отказаться и воевать
  await page.waitForTimeout(600);
  if (logs.slice(n).some((l) => l.includes('стадия Answer'))) {
    await hover(...win(256 + 110, BTN_Y), 700);
    await shot('04b_answer_refuse_tip');
    await click(...win(256 + 110, BTN_Y), 1500);
  }
  await waitLog('выборы: итог', before, 20);
  logs.filter((l) => l.includes('выборы: итог')).forEach((l) => console.log(l));
  await hover(1000, 700, 600);
  await shot('05_election_result');
  // «Закрыть»
  await click(...win(350, BTN_Y), 800);

  // 4. F5 → «Заявить о своих правах» (плашка окна семьи 281,248 283×53 от окна 87,64)
  await key('F5', 1200);
  await hover(87 + 281 + 141, 64 + 248 + 26, 900);
  await shot('06_family_claim_tip');
  n = logs.length;
  await click(87 + 281 + 141, 64 + 248 + 26, 1800);
  await waitLog('выборы: итог', n, 20);
  logs.slice(n).filter((l) => l.includes('выборы:')).forEach((l) => console.log(l));
  await hover(...win(300, 204 + 3 * 24 + 8), 900);
  await shot('07_claim_result');
  await click(...win(350, BTN_Y), 800);
  await hover(1000, 700, 600);
  await shot('08_after_claim_hud');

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
