// Смоук HUD-рамки и курсоров (Q25) в headless Chromium → кадры docs/smoke/q25/: меню (курсор def) → старт
// партии по умолчанию → рама 1024×768, таблички Силы/двора/сокровищницы → подсказка и щелчок по числу Силы →
// золото (F6) и вера (C) с верхней панели → 6 кнопок нижней панели F1, F5–F9 → кнопки миникарты (политический
// обзор, масштаб) → курсоры по состоянию: свой город (deploy), поход (hand-anim), перетаскивание (hand.bmp),
// (Shift+S) осада вражеского замка, штурм «Веду сам»: развёртывание, ворота, стена (лестницы / пролом), враг → вторая партия:
// грабёж деревни, приказ «Атака» над вражеской землёй (assault) → третья партия: бунтовщики (Shift+N) у
// столицы, своя армия выбрана — стратегический sword над вражеской армией → HD ×2 (deviceScaleFactor 2).
// Слои миникарты «Портреты / Значки / Названия» (кнопки 2–4 над миникартой, `koh.layers=` в консоли): портреты
// маршалов с полоской морали над армиями, без рядов населения и подписей городов — кадры 19c–19e.
// Курсор — спрайт в канвасе (на кадрах виден), его смену ремейк пишет в консоль `koh.cursor=<имя>`: цели на
// карте (вражеский замок, деревня, свой город) смоук находит, обводя мышью сетку точек.
// Запуск как у web/smoke.cjs (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   python3 web/serve.py 8125 web/dist
//   URL=http://127.0.0.1:8125/ node web/smoke_q25.cjs docs/smoke/q25
const { chromium } = require(process.env.PWCORE || 'playwright-core');

const seen = [];
const found = {};

// Помощники одной вкладки: экран 1024×768 — во всё окно
function session(page, logs, out) {
  const has = (s, from = 0) => logs.slice(from).some((l) => l.includes(s));
  const waitLog = async (s, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      if (has(s, from)) return;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет «${s}» в консоли:\n` + logs.join('\n'));
  };
  const off = { x: 0, y: 0 }; // окно 1024×768: панели пристыкованы к краям окна (4bab91c)
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const move = async (x, y, wait = 500) => {
    await page.mouse.move(...at(x, y));
    await page.waitForTimeout(wait);
  };
  // курсор — заранее: нажатие в том же кадре, что и перемещение, Bevy видит в старой точке
  const click = async (x, y, wait = 700) => {
    await move(x, y, 250);
    await page.mouse.click(...at(x, y));
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 700) => {
    await page.keyboard.press(k);
    await page.waitForTimeout(wait);
  };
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
  const cursorNow = () => {
    for (let i = logs.length - 1; i >= 0; i--) {
      const m = logs[i].match(/koh\.cursor=([\w-]+)/);
      if (m) return m[1];
    }
    return null;
  };
  // мышь стоит в точке, пока не установится курсор; `want` — ждать именно его
  const cursorAt = async (x, y, want, wait = 1200) => {
    await move(x, y, 150);
    for (let i = 0; i < wait / 100 && want && cursorNow() !== want; i++) await page.waitForTimeout(100);
    const c = cursorNow();
    if (c && !seen.includes(c)) seen.push(c);
    return c;
  };
  // обвести сетку, пока курсор не станет одним из `kinds`; найденную точку — перепроверить
  const scan = async (kinds, [x0, y0, x1, y1], step = 32) => {
    for (let y = y0; y <= y1; y += step) {
      for (let x = x0; x <= x1; x += step) {
        await move(x, y, 110);
        const c = cursorNow();
        if (kinds.includes(c)) {
          const again = await cursorAt(x, y, c, 900);
          if (again === c) return { x, y, c };
        }
      }
    }
    return null;
  };
  const shotCursor = async (name, kinds, box, step) => {
    const hit = await scan(kinds, box, step);
    if (!hit) {
      console.log(`курсор ${kinds.join('/')} не найден в ${box}`);
      return null;
    }
    found[hit.c] = [hit.x, hit.y];
    await page.waitForTimeout(400);
    await shot(name);
    return hit;
  };
  // загрузка и старт кампании: «Один игрок» → «Европа» → «Играть» (держава по умолчанию, как в smoke_q22)
  const start = async (menuShot) => {
    await waitLog('стратегическая карта готова');
    await waitLog('курсоры:');
    await waitLog('армии: граф карты');
    await page.waitForTimeout(2500);
    await click(890, 271, 900);
    if (menuShot) {
      await cursorAt(890, 400);
      await shot(menuShot);
    }
    await click(880, 271, 1500);
    const before = logs.length;
    await click(861 + 63, 687 + 26, 600);
    await waitLog('карта партии', before);
    await page.waitForTimeout(4000);
  };
  return { has, waitLog, shot, move, click, key, shiftKey, cursorNow, cursorAt, scan, shotCursor, start };
}

(async () => {
  const out = process.argv[2] || '.';
  const url = process.env.URL || 'http://127.0.0.1:8125/';
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    args: [`--use-angle=${process.env.ANGLE || 'swiftshader'}`, '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const page = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: 1 });
  const logs = [];
  page.on('console', (m) => logs.push(m.type() + ': ' + m.text()));
  page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
  await page.goto(url, { waitUntil: 'load' });
  await page.evaluate(() => localStorage.clear());
  const { has, waitLog, shot, move, click, key, shiftKey, cursorNow, cursorAt, shotCursor, start } = session(
    page,
    logs,
    out,
  );

  // 0. меню (курсор def), старт кампании
  await start('00_menu_cursor');

  // 1. рама 1024×768, таблички: Сила (число в медальоне, указатель), двор, вера/книги/золото и сальдо
  await cursorAt(600, 420, 'def');
  await shot('01_hud_frame_tablets');
  // 2. подсказка Силы: ступень и цена подъёма; щелчок по числу — подъём (или «не хватает»)
  await cursorAt(26, 31, 'hand-anim');
  await page.waitForTimeout(500);
  await shot('02_power_tooltip_cost');
  let n = logs.length;
  await click(26, 31, 900);
  await waitLog('Q25: ', n, 10);
  await shot('03_power_click_result');
  // 3. золото → «Казна державы» (F6); вера → «Церковь» (C)
  await cursorAt(960, 31, 'hand-anim');
  await page.waitForTimeout(500);
  await shot('04_gold_tooltip');
  await click(960, 31, 1200);
  await shot('05_gold_opens_economy');
  await key('Escape');
  await click(814, 33, 1200);
  await shot('06_piety_opens_religion');
  await key('Escape');

  // 4. нижняя панель: 6 кнопок F1, F5–F9 (`main_world.in2`, кнопки 59×57 с y = 712)
  const F = [
    ['07_f1_library', 95],
    ['08_f5_dynasty', 183],
    ['09_f6_economy', 273],
    ['10_f7_advantages', 451],
    ['11_f8_overview', 541],
    ['12_f9_ranking', 630],
  ];
  for (const [name, x] of F) {
    await click(x + 29, 740, 1300);
    await cursorAt(x + 29, 740, 'hand-anim', 600);
    await shot(name);
    await key('Escape', 600);
  }
  // клавиши F5…F9 на карте открывают те же окна (в боевом виде — фильтры Q16)
  await move(600, 420, 300);
  await key('F7', 1200);
  await shot('13_key_f7_advantages');
  await key('Escape', 600);

  // 5. кнопки миникарты: подсказка; «Политический обзор» (кадр S), «Масштаб»
  await cursorAt(806, 621, 'hand-anim');
  await page.waitForTimeout(500);
  await shot('14_minimap_button_tooltip');
  await click(806, 621, 1500);
  await move(500, 420, 600);
  await shot('15_minimap_political_view');
  await click(967, 736, 1500); // «назад» панели фильтров: на полит-карте она стоит вместо миникарты
  await click(966, 621, 1500);
  await move(500, 420, 600);
  await shot('16_minimap_zoom');
  await click(966, 621, 900);
  await click(966, 621, 1200);

  // 6. курсоры на карте: Tab — армия короля (выбор, камера на армию)
  await key('Tab', 1500);
  const MAP = [16, 110, 760, 590];
  await shotCursor('17_cursor_own_town_deploy', ['deploy'], MAP, 24);
  // поход в чистое поле — «рука» (hand-anim)
  await cursorAt(300, 540, 'hand-anim');
  await shot('18_cursor_march');

  // перетаскивание карты — открытая ладонь (hand.bmp)
  await move(300, 300, 300);
  await page.mouse.down();
  await move(340, 330, 300);
  await move(380, 360, 500);
  if (cursorNow() === 'hand-bmp' && !seen.includes('hand-bmp')) seen.push('hand-bmp');
  await shot('19_cursor_drag_grab');
  await page.mouse.up();
  await page.waitForTimeout(500);
  await key('Tab', 1500);

  // 6b. слои карты (кнопки миникарты 2–4: x 775 + 18 + 40 · i + 13): «Портреты» вкл. — портрет маршала и
  // полоска морали над армией; «Значки» и «Названия» выкл. — без рядов населения и подписей; затем назад
  const layer = async (i, expect) => {
    const from = logs.length;
    await click(775 + 18 + 40 * i + 13, 621, 900);
    await waitLog(expect, from, 10);
  };
  await layer(1, 'koh.layers=portraits:1,icons:1,names:1');
  await move(500, 420, 600);
  await shot('19c_layers_portraits_on');
  await cursorAt(775 + 18 + 40 * 2 + 13, 621, 'hand-anim');
  await page.waitForTimeout(500);
  await shot('19d_layers_icons_tooltip_hide');
  await layer(2, 'koh.layers=portraits:1,icons:0,names:1');
  await layer(3, 'koh.layers=portraits:1,icons:0,names:0');
  await move(500, 420, 600);
  await shot('19e_layers_no_icons_no_names');
  await layer(1, 'koh.layers=portraits:0,icons:0,names:0');
  await layer(2, 'koh.layers=portraits:0,icons:1,names:0');
  await layer(3, 'koh.layers=portraits:0,icons:1,names:1');
  await move(500, 420, 300);

  // 7. Shift+S — война и осада ближайшего чужого города; панель осады (по центру) закрыть крестиком,
  // Tab — камера на армию: над вражеским замком — курсор осады
  const s0 = logs.length;
  await shiftKey('KeyS', 'осада Q17: осада', s0);
  await page.waitForTimeout(1200);
  await click(794, 111, 900);
  await key('Tab', 1500);
  await shotCursor('20_cursor_siege_enemy_town', ['siege'], [300, 200, 724, 520], 24);

  // 8. второй Shift+S — штурм: свиток; «Веду сам» — боевой вид
  const s1 = logs.length;
  await shiftKey('KeyS', 'осада Q17: штурм', s1);
  await waitLog('бой Q16: свиток', s1, 20);
  await page.waitForTimeout(1200);
  for (let attempt = 0; attempt < 3 && !has('бой Q16: боевой вид', s1); attempt++) {
    await click(312 + 48 + 70, 220 + 250 + 18, 1200);
  }
  await waitLog('бой Q16: боевой вид', s1, 20);
  await page.waitForTimeout(1200);
  await cursorAt(420, 300, 'deploy');
  await shot('21_battle_deploy');
  // realtime-бой (Q28): камера к воротам — место из журнала (поля городов разные, середина миникарты бывает внутри
  // города, без стены в окне), ЛКМ по миникарте; все отряды — A
  await waitLog('бой Q28: ворота', s1, 60);
  const gate = logs.join('\n').match(/бой Q28: ворота (\d+) (\d+) из (\d+)/);
  const [gx, gy] = [1, 2].map((i) => (gate[i] / gate[3]) * 2 - 1);
  const [mx, my] = [Math.round(909 + gx * 108), Math.round(703 + gy * 54)];
  await key('Space', 900);
  await waitLog('бой Q16: бой начат', s1, 20);
  await click(mx, my, 900);
  await key('KeyA', 400);
  // пауза (P): курсоры над стеной и врагом снимаются на стоящем поле
  await key('KeyP', 600);
  await shotCursor('22_battle_gate_assault', ['assault'], [320, 100, 704, 600], 32);
  // враг (защитники за стеной): меч, у стрелка или машины — стрелы
  const enemy = await shotCursor('23_battle_enemy', ['sword', 'arrows'], [80, 90, 940, 620], 24);
  // один отряд значком (мечники, лучники) — пока над врагом не встанет курсор другого рода
  if (enemy) {
    for (const x of [400, 505, 540, 575, 610]) {
      await click(x, 695, 400);
      const c = await cursorAt(enemy.x, enemy.y, enemy.c === 'sword' ? 'arrows' : 'sword', 700);
      if (c && c !== enemy.c && ['sword', 'arrows'].includes(c)) {
        await shot(`23b_battle_enemy_${c}`);
        break;
      }
    }
  }
  // стена: целый участок — лестницы, разрушенный (пролом) — перелезть
  await key('KeyA', 400);
  await shotCursor('24_battle_wall_ladders', ['ladders'], [80, 84, 940, 630], 32);
  // пролом: снять паузу до первого разрушенного участка (×10), снова пауза — над проломом «перелезть»
  const b0 = logs.length;
  await key('KeyP', 300);
  await key('NumpadMultiply', 300);
  for (let i = 0; i < 240 && !has('пролом в стене', s1) && !has('бой Q15: исход', b0); i++) await page.waitForTimeout(250);
  await key('NumpadMultiply', 300);
  await key('KeyP', 600);
  // от ворот вдоль стены в обе стороны
  for (const [dx, dy] of [[0, 0], [4, -5], [4, 5], [10, -8], [10, 8]]) {
    await click(mx + dx, my + dy, 700);
    if (await shotCursor('24b_battle_breach_climb', ['climb'], [80, 84, 940, 630], 32)) break;
  }

  await page.close();

  // 9. вторая партия: Shift+S → вражеские деревни (грабёж), приказ «Атака» (Num5) над вражеской землёй — штурм
  const p2 = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: 1 });
  const logs2 = [];
  p2.on('console', (m) => logs2.push(m.type() + ': ' + m.text()));
  p2.on('pageerror', (e) => logs2.push('pageerror: ' + e.message));
  await p2.goto(url, { waitUntil: 'load' });
  const ui2 = session(p2, logs2, out);
  await ui2.start();
  await ui2.key('Tab', 1500);
  const t0 = logs2.length;
  await ui2.shiftKey('KeyS', 'осада Q17: осада', t0);
  await p2.waitForTimeout(1200);
  await ui2.click(794, 111, 900);
  await ui2.key('Tab', 1500);
  await ui2.shotCursor('25_cursor_plunder_village', ['plunder'], MAP, 24);
  await ui2.key('Numpad5', 700);
  await ui2.shotCursor('26_cursor_attack_order_assault', ['assault'], MAP, 32);
  await ui2.key('Escape', 500);
  logs.push(...logs2.filter((l) => /pageerror|panicked|error:/.test(l)));
  await p2.close();

  // 9b. третья партия: Space — столица выбрана, Esc — панель провинции закрыть; Shift+N — бунт в столице
  // (Q18), пауза P; Tab — армия короля выбрана: над армией бунтовщиков — стратегический sword (приказ Attack)
  const p3 = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: 1 });
  const logs3 = [];
  p3.on('console', (m) => logs3.push(m.type() + ': ' + m.text()));
  p3.on('pageerror', (e) => logs3.push('pageerror: ' + e.message));
  await p3.goto(url, { waitUntil: 'load' });
  const ui3 = session(p3, logs3, out);
  await ui3.start();
  await ui3.key('Space', 1200);
  const r0 = logs3.length;
  await ui3.shiftKey('KeyN', 'q18: бунт', r0);
  await p3.waitForTimeout(1500);
  await ui3.key('KeyP', 600);
  // семейные уведомления («Родился принц») — Enter; затем Esc до пустого стека окон (журнал
  // `ui: esc → stack=` в ui.rs): панель провинции накрывает центр экрана, а король с мятежниками
  // под ней — с открытой панелью наведения на фигуры нет и sword не появляется
  await ui3.key('Enter', 500);
  await ui3.key('Enter', 500);
  for (let i = 0; i < 4; i++) {
    const m = logs3.filter((l) => l.includes('ui: esc → stack=')).pop();
    if (m && m.includes('stack=[]')) break;
    await ui3.key('Escape', 600);
  }
  await ui3.key('Tab', 1500);
  const sw = await ui3.shotCursor('27_cursor_strat_sword_rebels', ['sword'], MAP, 16);
  console.log(logs3.filter((l) => /q18: /.test(l)).join('\n'));
  if (!sw) throw new Error('стратегический sword не найден');
  logs.push(...logs3.filter((l) => /pageerror|panicked|error:/.test(l)));
  await p3.close();

  // 10. HD ×2: тот же экран при deviceScaleFactor 2 — физический канвас 2048×1536, множитель 2
  const hd = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: 2 });
  const hdLogs = [];
  hd.on('console', (m) => hdLogs.push(m.type() + ': ' + m.text()));
  await hd.goto(url + (url.includes('?') ? '&' : '?') + 'play', { waitUntil: 'load' });
  for (let i = 0; i < 960 && !hdLogs.some((l) => l.includes('карта партии')); i++) await hd.waitForTimeout(250);
  await hd.waitForTimeout(5000);
  await hd.mouse.move(28, 33);
  await hd.waitForTimeout(1500);
  await hd.screenshot({ path: `${out}/28_hd_x2_full.png` });
  await hd.screenshot({ path: `${out}/29_hd_x2_top_left.png`, clip: { x: 0, y: 0, width: 300, height: 110 } });
  await hd.screenshot({ path: `${out}/30_hd_x2_top_right.png`, clip: { x: 760, y: 0, width: 264, height: 60 } });
  const hdScale = hdLogs.filter((l) => /курсоры:|карта партии/.test(l));

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.concat(hdLogs).filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  console.log('курсоры за прогон: ' + seen.join(', '));
  console.log('найдены на карте: ' + JSON.stringify(found));
  // долг кадров — не «зелёный» прогон: курсор, которого нет, роняет смоук
  const lost = ['deploy', 'siege', 'assault', 'ladders', 'climb', 'sword', 'arrows', 'plunder'].filter((k) => !seen.includes(k));
  console.log(logs.filter((l) => /Q25: |курсоры:|осада Q17: (осада|штурм)|бой Q16: (свиток|боевой вид|бой начат)/.test(l)).join('\n'));
  console.log('HD: ' + hdScale.join(' | '));
  await browser.close();
  if (lost.length) throw new Error('курсоры не найдены: ' + lost.join(', '));
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
