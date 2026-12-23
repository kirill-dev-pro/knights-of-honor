// Смоук осад и штурма (Q17) в headless Chromium → кадры docs/smoke/q17/: старт кампании за Францию
// (меню, как web/smoke_q16.cjs), Tab — армия короля, Shift+S — отладочная осада ближайшего чужого
// города (армия получает отряды и машины: лестницы, таран, катапульта, требюше; город — стены, башни,
// гарнизон): панель боя с запасом и строкой работ, атрит башен с 10-й секунды; второй Shift+S —
// штурм: свиток «Веду сам», боевой вид со стенами по участкам, воротами, башнями, лестницами и
// машинами; Space — бой: машины ломают стену / таран — ворота (пролом), город взят — табличка исхода
// «Город взят — взятие власти», карта: фиолетовый знак взятия власти над замком с отсчётом, полит-карта
// (F10): провинция фиолетовая со штриховкой цветом нового хозяина. Взятая провинция — своя: щелчок по её земле
// выбирает её, Shift+J пишет живого владельца (кадр 09b).
//
// Отладочная осада закрыта для подмоги ИИ (`Combat::sealed`, Q33): иначе армия, бредущая мимо, входит в бой молча
// (130 защитников на панели — 541 в исходе), и штурм проваливается через раз.
//
//   python3 web/serve.py 8117 web/dist
//   URL=http://127.0.0.1:8117/ node web/smoke_q17.cjs docs/smoke/q17
const { chromium } = require(process.env.PWCORE || 'playwright-core');

(async () => {
  const out = process.argv[2] || '.';
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    // ANGLE=metal — рисует видеокарта: прогон не греет процессор
    args: [`--use-angle=${process.env.ANGLE || 'swiftshader'}`, '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 });
  const logs = [];
  // журнал на диск по мере прибытия: при падении сценария до SMOKE_LOGS-дампа он всё равно останется
  if (process.env.SMOKE_LOGS) {
    const fs = require('fs');
    fs.mkdirSync(out, { recursive: true });
    const dump = () => fs.writeFileSync(`${out}/console.log`, logs.join('\n'));
    page.on('console', (m) => {
      logs.push(m.type() + ': ' + m.text());
      dump();
    });
  } else {
    page.on('console', (m) => logs.push(m.type() + ': ' + m.text()));
  }
  page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
  await page.goto(process.env.URL || 'http://127.0.0.1:8117/', { waitUntil: 'load' });
  await page.evaluate(() => localStorage.clear());
  const has = (s, from = 0) => logs.slice(from).some((l) => l.includes(s));
  const waitLog = async (s, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      if (has(s, from)) return;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет «${s}» в консоли:\n` + logs.join('\n'));
  };
  const waitAny = async (list, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      const hit = list.find((s) => has(s, from));
      if (hit) return hit;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет ни одного из «${list.join('», «')}»:\n` + logs.join('\n'));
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
  // курсор — заранее: нажатие в том же кадре, что и перемещение, Bevy видит в старой точке
  const click = async (x, y, wait = 600, button = 'left') => {
    await page.mouse.move(...at(x, y));
    await page.waitForTimeout(200);
    await page.mouse.click(...at(x, y), { button });
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 600) => {
    await page.keyboard.press(k);
    await page.waitForTimeout(wait);
  };
  const mid = (x, y, w, h) => [x + w / 2, y + h / 2];
  // Shift+клавиша с повторами: на медленном headless нажатие иногда не попадает в кадр Bevy
  const shiftKey = async (code, expect, from) => {
    for (let attempt = 0; attempt < 4; attempt++) {
      await page.keyboard.down('Shift');
      await page.waitForTimeout(250);
      await page.keyboard.press(code);
      await page.waitForTimeout(250);
      await page.keyboard.up('Shift');
      for (let i = 0; i < 16; i++) {
        if (has(expect, from)) return;
        await page.waitForTimeout(250);
      }
    }
    await waitLog(expect, from, 10);
  };

  // 0. старт кампании: «Один игрок» → «Европа» → Франция → «Играть»
  await click(890, 271, 900);
  await click(880, 271, 1500);
  await click(400, 370, 900);
  const before = logs.length;
  await click(...mid(861, 687, 126, 53), 600);
  await waitLog('карта партии', before);
  await page.waitForTimeout(2500);

  // 1. Tab — армия короля
  await key('Tab', 1200);
  await page.mouse.move(...at(900, 300));
  await shot('01_king_army');

  // 2. Shift+S — осада ближайшего чужого города: панель боя, запас, строка работ
  const s0 = logs.length;
  await shiftKey('KeyS', 'осада Q17: осада', s0);
  await page.waitForTimeout(1200);
  await shot('02_siege_panel');
  // 3. атрит башен с 10-й секунды (exe §17): потери осаждающих в строке работ
  await waitLog('атрит', s0, 90);
  await page.waitForTimeout(1500);
  await shot('03_siege_attrition');

  // 4. второй Shift+S — штурм: свиток «Веду сам» / «Наблюдать»
  const s1 = logs.length;
  await shiftKey('KeyS', 'осада Q17: штурм', s1);
  await waitLog('бой Q16: свиток', s1, 20);
  await page.waitForTimeout(1200);
  await shot('04_assault_scroll');
  // 5. «Веду сам» — боевой вид: стены по участкам, ворота, башни, лестницы, машины
  for (let attempt = 0; attempt < 3 && !has('бой Q16: боевой вид', s1); attempt++) {
    await click(312 + 48 + 70, 220 + 250 + 18, 1200);
  }
  await waitLog('бой Q16: боевой вид', s1, 20);
  await page.waitForTimeout(1200);
  await shot('05_assault_deploy_walls');
  // 6. Space — бой: машины бьют стену, таран — ворота
  await key('Space', 700);
  await waitLog('бой Q16: бой начат', s1, 20);
  await page.waitForTimeout(1000);
  await shot('06_assault_fight');
  // realtime-штурм (Q28) идёт минуты: Numpad * — ×10; ЛКМ по середине миникарты — камера к стене
  await key('NumpadMultiply', 200);
  const hit = await waitAny(['пролом в стене', 'ворота выбиты'], s1, 180);
  await click(909, 703, 600);
  await shot('07_breach');
  // всем (A), кроме гвардии короля (Shift+щелчок по первому значку: падёт маршал — уйдёт армия), — бить: ПКМ по
  // метке врага на миникарте (Q28); метки ищем по цвету, ближайшая к выбранным — первая. Приказ — на паузе (P),
  // дальше дерутся 8 с (×10). Исход — только своего боя: рядом идут и чужие штурмы
  const bid = logs.slice(s0).join('\n').match(/осада Q17: осада (\d+)/)[1];
  const done = `бой Q15: исход ${bid} `;
  const foreign = () => logs.slice(s1).filter((l) => l.includes('бой Q15: исход') && !l.includes(done)).length;
  // метки врага на миникарте (`battle_rt_view.rs`: FOE, PICKED; 3×3 px), от ближней к выбранным отрядам
  const MINI = { x: 801, y: 649, width: 216, height: 108 };
  const foes = async () => {
    const png = await page.screenshot({ clip: { ...MINI, x: off.x + MINI.x, y: off.y + MINI.y } });
    const [red, own] = await page.evaluate(async (b64) => {
      const img = await createImageBitmap(await (await fetch('data:image/png;base64,' + b64)).blob());
      const cv = new OffscreenCanvas(img.width, img.height).getContext('2d');
      cv.drawImage(img, 0, 0);
      const d = cv.getImageData(0, 0, img.width, img.height).data;
      const like = (c) => {
        const at = [];
        for (let i = 0; i < d.length; i += 4)
          if (c.every((v, k) => Math.abs(d[i + k] - v) < 6)) at.push([(i / 4) % img.width, Math.floor(i / 4 / img.width)]);
        return at;
      };
      return [like([242, 51, 31]), like([255, 242, 115])];
    }, png.toString('base64'));
    const marks = [];
    for (const p of red) if (!marks.some((m) => Math.hypot(m[0] - p[0] - 1, m[1] - p[1] - 1) < 4)) marks.push([p[0] + 1, p[1] + 1]);
    const mean = (k) => own.reduce((a, p) => a + p[k], 0) / Math.max(own.length, 1);
    const c = own.length ? [mean(0), mean(1)] : [108, 54];
    const far = (m) => Math.hypot(m[0] - c[0], m[1] - c[1]);
    return marks.sort((a, b) => far(a) - far(b)).map(([x, y]) => [MINI.x + x, MINI.y + y]);
  };
  let closed = 0;
  for (let i = 0; i < 40 && !has(done, s1); i++) {
    if (foreign() > closed) {
      closed = foreign();
      await click(272 + 240, 170 + 330 - 24, 600); // табличка чужого боя: «Хорошо»
    }
    await key('KeyP', 200);
    if (has(done, s1)) {
      await key('KeyP', 200); // бой кончился перед самой паузой
      break;
    }
    await key('KeyA', 300);
    await page.keyboard.down('Shift');
    await page.waitForTimeout(200);
    await click(362, 695, 200);
    await page.keyboard.up('Shift');
    await page.waitForTimeout(200);
    const n = logs.length;
    for (const [x, y] of await foes()) {
      await click(x, y, 150, 'right');
      if (has('приказ Attack', n)) break;
    }
    await key('KeyP', 200);
    if (i === 2) await shot('07b_assault_inside');
    await page.waitForTimeout(8000);
  }
  // 7. исход: табличка исхода Q15 — «Город взят — взятие власти»
  await waitLog(done, s1, 60);
  // часы карты — на паузу сразу: пока сценарий ходит по табличкам и ищет провинцию, страт-слой успевал отдать её
  // другому (бывало: Германия аннексирует Шампань) — проверка владельца ловила чужое событие
  await key('KeyP', 200);
  const own = logs.slice(s1).find((l) => l.includes(done));
  // отладочная осада закрыта для подмоги ИИ (Q33): 130 защитников панели — столько же и в исходе
  const help = logs.slice(s0).find((l) => l.includes(`бой Q33: ${bid}, чужая подмога`));
  if (help) throw new Error(`в закрытый бой пришла подмога: ${help}`);
  if (!own.includes('Победа')) throw new Error(`свой штурм не удался: ${own}`);
  await key('NumpadMultiply', 200);
  await page.waitForTimeout(900);
  await shot('08_outcome_plaque');
  await click(272 + 240, 170 + 330 - 24, 900); // «Хорошо»
  await page.waitForTimeout(1500);
  // взятый город поднимает лоялистов (Q18): их бой — «Наблюдать», чтобы свиток не закрывал карту
  let loyal;
  const watch = async () => {
    const m = logs.slice(s1).map((l) => l.match(/бой Q16: свиток (\d+) — «Веду сам»/)).filter((x) => x && x[1] !== bid);
    if (loyal || !m.length) return;
    loyal = m[0][1];
    await click(312 + 212 + 70, 220 + 250 + 18, 900);
  };
  await watch();
  await page.mouse.move(...at(900, 600));
  await page.waitForTimeout(900);
  await shot('09_authority_map');
  // 7b. взятая провинция: щелчок по её земле рядом с армией короля (Tab — камера на армию) выбирает её;
  // владелец — живой (мы), а не стартовый эпохи (Shift+J, spies.rs)
  const pid = (logs.map((l) => l.match(/осада Q17: осада .*, провинция (\d+);/)).find(Boolean) || [])[1];
  if (!pid) throw new Error('нет номера осаждённой провинции в журнале');
  await key('Tab', 1500);
  const want = `выбрана провинция Some(${pid})`;
  const c = [512, 384];
  let line;
  for (const [dx, dy] of [[-90, 0], [0, 90], [0, -90], [-150, 60], [-60, -140], [-140, -60], [60, 140], [-200, 0]]) {
    const from = logs.length;
    await click(c[0] + dx, c[1] + dy, 900);
    await shiftKey('KeyJ', 'шпионы: выбрана провинция', from);
    line = logs.slice(from).find((l) => l.includes(want));
    if (line) break;
  }
  if (!line) throw new Error(`взятая провинция ${pid} не выбралась`);
  console.log(line.replace(/^\w+: /, ''));
  if (!line.includes('(своя)')) throw new Error(`владелец не живой: ${line}`);
  await page.mouse.move(...at(200, 600));
  await page.waitForTimeout(600);
  await shot('09b_taken_province_selected');
  await key('Escape', 600);
  // 8. полит-карта (F10): взятая провинция — фиолетовая «взятия власти» со штриховкой цветом Франции
  await key('F10', 1500);
  await shot('10_authority_polit');

  await key('F10', 900);

  // 9. часы дальше: бой с лоялистами
  await key('KeyP', 1500);
  await watch();
  if (loyal) {
    await key('NumpadMultiply', 200);
    await waitLog(`бой Q15: исход ${loyal} `, s1, 90);
    await key('NumpadMultiply', 200);
    // табличка встаёт не в тот же кадр, что строка исхода: «Хорошо» — с запасом
    await page.waitForTimeout(2000);
    // лоялисты напали на армию игрока: табличка «Победа!» / «Поражение» сходится с «Победил:»
    await shot('08b_loyalists_plaque');
    await click(272 + 240, 170 + 330 - 24, 1500);
  }

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  console.log('первое открытие стен: ' + hit);
  console.log(logs.filter((l) => /осада Q17|бой Q1[56]: (исход|свиток|боевой вид|бой начат)/.test(l)).join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
