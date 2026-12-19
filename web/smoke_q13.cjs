// Smoke шпионов (Q13) в headless Chromium → кадры docs/smoke/q13/: старт кампании, найм шпиона, засылка ко двору
// чужой державы (провинция соседа выбрана на карте — Shift+J пишет в консоль, чья она), внедрение (Shift+H: у ИИ
// пока нет найма — Q18), карточка внедрённого шпиона с приказами раздела `spy_<роль>` и подсказкой шансов,
// исполнение миссии (исход — по логу «шпионы: миссия …»), пойманный чужой шпион в нашей тюрьме (Shift+T) с
// пыткой и выкупом по Q23e, режим «Шпионы и журнал».
// Запуск как у web/smoke.cjs (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8122/ node web/smoke_q13.cjs docs/smoke/q13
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
  const lastLog = (s, from) => logs.slice(from).filter((l) => l.includes(s)).pop();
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
  // Shift держим отдельно: на медленных кадрах swiftshader отпускание Shift иначе попадает в кадр нажатия
  const shiftKey = async (k, wait = 700) => {
    await page.keyboard.down('Shift');
    await page.waitForTimeout(150);
    await page.keyboard.press(k, { delay: 250 });
    await page.waitForTimeout(250);
    await page.keyboard.up('Shift');
    await page.waitForTimeout(wait);
  };
  // окно двора (132, 104) — src/game/court.rs: места 3 × 3 от (24, 72) шагом (76, 84); «Нанять рыцаря» (24, 470),
  // «Шпионы и журнал» (24, 500); правая часть с x = 280: профессии найма по 42 от y = 80, приказы по 38 на y = 464
  const W = { x: 132, y: 104 };
  const win = (x, y) => [W.x + x, W.y + y];
  const slot = (i) => win(24 + (i % 3) * 76 + 29, 72 + Math.floor(i / 3) * 84 + 37);
  const orderBtn = (i) => win(280 + i * 38 + 16, 464 + 16);
  const hireBtn = win(24 + 110, 470 + 12);
  const spiesBtn = win(24 + 110, 500 + 12);
  const hireConfirm = win(280 + 80, 464 + 12);
  const profSpy = win(280 + 5 * 42 + 16, 80 + 16);

  // старт кампании: «Один игрок» → «Европа» → «Начать» (держава по умолчанию — как в web/smoke_start.cjs)
  await click(890, 271, 900);
  await click(880, 271, 1500);
  let mark = logs.length;
  await click(861 + 63, 687 + 26, 600);
  await waitLog('карта партии', mark);
  await waitLog('дипломатия: отношения заведены', mark, 30);
  await page.waitForTimeout(2500);
  // пауза ядра: ходы ИИ не мешают кадрам (действия игрока и отладка работают и на паузе)
  await key('p', 400);
  await hover(1000, 400, 300);
  await shot('01_campaign_start');

  // 1. чужая провинция: щёлкаем по карте вокруг столицы, пока Shift+J не скажет «чужая»
  // отдаляем карту (−), чтобы в кадр попали соседи
  for (let i = 0; i < 3; i++) await key('Minus', 300);
  const probes = [[150, 200], [880, 200], [880, 520], [150, 560], [520, 150], [300, 420], [750, 300], [60, 400]];
  let foreign = null;
  for (const [x, y] of probes) {
    await click(x, y, 600);
    mark = logs.length;
    await shiftKey('J', 500);
    const l = lastLog('шпионы: выбрана провинция', mark) || '';
    if (l.includes('(чужая)')) {
      foreign = [x, y];
      break;
    }
  }
  if (!foreign) throw new Error('чужой провинции не нашлось:\n' + logs.slice(-40).join('\n'));
  await hover(1000, 400, 300);
  await shot('02_foreign_province_selected');

  // 2. K — двор; «Нанять рыцаря» → профессия «шпион» → нанять
  await key('k', 900);
  await click(...hireBtn, 900);
  await click(...profSpy, 700);
  await hover(...profSpy, 500);
  await shot('03_hire_spy');
  await click(...hireConfirm, 900);

  // 3. шпион на втором месте; приказ «Заслать лазутчиком» (первый) — ко двору державы выбранной провинции
  await click(...slot(1), 900);
  await hover(...orderBtn(0), 700);
  await shot('04_spy_card_infiltrate_tip');
  await click(...orderBtn(0), 900);
  await hover(1000, 700, 300);
  await shot('05_spy_sent');

  // 4. Shift+H — держава цели нанимает рыцаря, наш шпион занимает его место (личина)
  await key('Escape', 500);
  await click(...foreign, 600);
  mark = logs.length;
  await shiftKey('H', 900);
  await waitLog('наш шпион внедрён: true', mark, 10);

  // 5. карточка внедрённого шпиона: приказы раздела spy_<роль>; сразу после внедрения шпион не готов (60 с)
  await key('k', 900);
  await click(...slot(1), 900);
  await hover(...orderBtn(0), 800);
  await shot('06_infiltrated_card_not_ready');
  // время: снять паузу, ускорить (]), дождаться готовности, снова пауза
  await key('Escape', 400);
  await key('p', 300);
  for (let i = 0; i < 4; i++) await key(']', 150);
  await page.waitForTimeout(Number(process.env.READY_WAIT_MS || 25000));
  await key('p', 400);
  for (let i = 0; i < 4; i++) await key('[', 150);
  await click(...foreign, 600);
  await key('k', 900);
  await click(...slot(1), 900);
  await hover(...orderBtn(1), 800);
  await shot('07_mission_odds_tip');

  // 6. исполнение миссии: первый доступный приказ (недоступный — без лога), исход в логе и в окне
  let done = -1;
  for (let i = 0; i < 4 && done < 0; i++) { // последний приказ — «Отозвать»
    mark = logs.length;
    await click(...orderBtn(i), 900);
    if (lastLog('шпионы: миссия', mark)) done = i;
  }
  if (done < 0) throw new Error('ни одна миссия не выполнилась:\n' + logs.slice(-30).join('\n'));
  await hover(1000, 700, 600);
  await shot('08_mission_result');

  // 7. Shift+T — шпион державы цели схвачен при нашем дворе: пленник с выкупом и пыткой (Q23e)
  await key('Escape', 500);
  await click(...foreign, 600);
  mark = logs.length;
  await shiftKey('T', 900);
  await waitLog('схвачен при нашем дворе', mark, 10);
  await key('k', 900);
  // пленник — последнее занятое место (после рыцарей)
  const prisonerSlot = Number(process.env.PRISONER_SLOT || 2);
  await click(...slot(prisonerSlot), 900);
  await hover(1000, 700, 300);
  await shot('09_prisoner_card_ransom_torture');
  const tortureIdx = Number(process.env.TORTURE_IDX || 0);
  await click(...orderBtn(tortureIdx), 900);
  await hover(...orderBtn(tortureIdx), 700);
  await shot('10_prisoner_tortured');

  // 8. режим «Шпионы и журнал»
  await click(...spiesBtn, 900);
  await hover(1000, 700, 300);
  await shot('11_spies_mode_log');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  else console.log(logs.filter((l) => l.includes('шпион')).join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l) && !/Failed to load resource|I\/O error/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
