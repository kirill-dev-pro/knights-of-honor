// Смоук realtime-боя (Q28) в headless Chromium → кадры docs/smoke/q28/: кампания за Францию (как
// web/smoke_q16.cjs), Shift+G — отладочный бой сразу в боевом виде: расстановка на карте-шаблоне, выбор
// рамкой, протяжка ПКМ (место и сторона строя), Space — бой, приказ «бить» по отряду врага, схватка,
// фильтры, камера по миникарте; Shift+S дважды — осада и штурм города со
// стеной; Alt+Shift+G — переправа; Ctrl+Shift+G — лагерь. Ctrl+Alt+Shift+G — свой лагерь
// (палатки, стрелы — T). Каждый сценарий — своя страница. Запуск:
//
//   python3 web/serve.py 8128 web/dist &
//   URL=http://127.0.0.1:8128/ PWCORE=… CHROME=… node web/smoke_q28.cjs docs/smoke/q28
const { chromium } = require(process.env.PWCORE || 'playwright-core');

const out = process.argv[2] || '.';
const only = process.argv[3]; // field | siege | river | camp | tents | fps (только по имени); без него — все

async function run(scenario) {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    args: [`--use-angle=${process.env.ANGLE || 'swiftshader'}`, '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist',
      // замер: кадры без ожидания развёртки
      ...(process.env.UNCAP ? ['--disable-gpu-vsync', '--disable-frame-rate-limit'] : [])],
  });
  const page = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: Number(process.env.DSF || 1) });
  const logs = [];
  page.on('console', (m) => logs.push(m.type() + ': ' + m.text()));
  page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
  await page.goto(process.env.URL || 'http://127.0.0.1:8128/', { waitUntil: 'load' });
  await page.evaluate(() => localStorage.clear());
  const has = (s, from = 0) => logs.slice(from).some((l) => l.includes(s));
  const waitLog = async (s, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      if (has(s, from)) return;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет «${s}» в консоли:\n` + logs.slice(-40).join('\n'));
  };
  await waitLog('стратегическая карта готова');
  await waitLog('карта партии');
  await waitLog('армии: граф карты');
  await page.waitForTimeout(2500);

  // окно ровно 1024×768: доски всех панелей совпадают с экраном
  const off = { x: 0, y: 0 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const click = async (x, y, wait = 600, button = 'left') => {
    await page.mouse.move(...at(x, y));
    await page.mouse.down({ button });
    await page.waitForTimeout(120);
    await page.mouse.up({ button });
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 600) => {
    await page.keyboard.down(k);
    await page.waitForTimeout(120);
    await page.keyboard.up(k);
    await page.waitForTimeout(wait);
  };
  const drag = async (x0, y0, x1, y1, button, name) => {
    await page.mouse.move(...at(x0, y0));
    await page.waitForTimeout(120);
    await page.mouse.down({ button });
    for (let i = 1; i <= 8; i++) {
      await page.mouse.move(...at(x0 + ((x1 - x0) * i) / 8, y0 + ((y1 - y0) * i) / 8));
      await page.waitForTimeout(60);
    }
    if (name) await shot(name);
    await page.mouse.up({ button });
    await page.waitForTimeout(500);
  };
  // Shift+клавиша с повторами: на медленном headless нажатие иногда не попадает в кадр Bevy
  const shiftKey = async (k, s, from, tries = 5, ...mods) => {
    for (let a = 0; a < tries && !has(s, from); a++) {
      await page.keyboard.down('Shift');
      for (const m of mods) await page.keyboard.down(m);
      await page.waitForTimeout(250);
      await page.keyboard.press(k);
      await page.waitForTimeout(250);
      for (const m of mods) await page.keyboard.up(m);
      await page.keyboard.up('Shift');
      for (let i = 0; i < 16 && !has(s, from); i++) await page.waitForTimeout(250);
    }
    await waitLog(s, from, 20);
  };

  // 0. старт кампании: «Один игрок» → «Европа» → Франция → «Играть»
  await click(890, 271, 900);
  await click(880, 271, 1500);
  await click(400, 370, 900);
  const before = logs.length;
  await click(861 + 63, 687 + 26, 600);
  await waitLog('карта партии', before);
  await page.waitForTimeout(2500);
  // войско королю выдаёт отладка (Shift+G — по отряду каждого рода, Shift+S — пехота, лучники и машины)

  if (scenario === 'river' || scenario === 'camp') {
    // Alt+Shift+G — переправа, Ctrl+Shift+G — лагерь: карта, середина поля, схватка
    const b0 = logs.length;
    await shiftKey('KeyG', 'бой Q28: поле', b0, 5, scenario === 'river' ? 'Alt' : 'Control');
    await waitLog('бой Q28: карта', b0, 60);
    await page.waitForTimeout(3000);
    await shot(`${scenario}_01_deploy`);
    if (scenario === 'river') {
      // камера стоит у своих: отряды на плотах до боя и в пути
      await key('Space', 700);
      await waitLog('бой Q16: бой начат', b0, 20);
      await key('KeyA', 300);
      await click(909, 703, 400, 'right');
      await page.waitForTimeout(5000);
      await shot('river_01_rafts');
    }
    await click(909, 703, 1200);
    await shot(`${scenario}_02_middle`);
    await click(909 + 40, 703, 1200);
    await shot(`${scenario}_03_enemy`);
    if (scenario !== 'river') {
      await key('Space', 700);
      await waitLog('бой Q16: бой начат', b0, 20);
      await key('KeyA', 300);
      await click(909 + 40, 703, 400, 'right');
    }
    await click(909, 703, 400);
    await key('NumpadMultiply', 200);
    for (let i = 0; i < 6 && !has('бой Q15: исход', b0); i++) {
      await page.waitForTimeout(2500);
      if (scenario === 'river') {
        // второй щелчок по значку — камера к отряду: плот в пути, высадка, схватка на берегу
        await click(420, 703, 150);
        await click(420, 703, 400);
      }
      await shot(`${scenario}_04_${i}`);
    }
  } else if (scenario === 'tents') {
    // Ctrl+Alt+Shift+G — мятежники нападают на лагерь короля: отряды в палатках, приказ их поднимает
    const b0 = logs.length;
    await shiftKey('KeyG', 'бой Q28: поле', b0, 5, 'Control', 'Alt');
    await waitLog('бой Q28: карта', b0, 60);
    await page.waitForTimeout(3000);
    await click(909, 703, 1200);
    await shot('tents_01_deploy');
    await key('Space', 700);
    await waitLog('бой Q16: бой начат', b0, 20);
    await page.waitForTimeout(2000);
    await key('KeyA', 400);
    await shot('tents_02_camped');
    // короля — в тыл (спящего его убивают, и бой кончен), пехоту и конницу — к лучникам
    await click(370, 703, 300);
    await click(909 + 45, 703, 400, 'right');
    for (const x of [420, 470, 620]) {
      await click(x, 703, 300);
      await click(330, 400, 400, 'right');
    }
    // два отряда лучников — навстречу врагу
    await click(520, 703, 300);
    await page.keyboard.down('Shift');
    await click(570, 703, 300);
    await page.keyboard.up('Shift');
    await click(200, 330, 400, 'right');
    // стрелки постреляли — за стрелами к палаткам (без расхода отряд приказа не берёт)
    const sent = () => logs.slice(b0).some((l) => /к палаткам за стрелами — отрядов [1-9]/.test(l));
    for (let i = 0; i < 40 && !sent() && !has('бой Q15: исход', b0); i++) {
      await page.waitForTimeout(3000);
      await key('KeyT', 500);
    }
    await shot('tents_03_reload');
    if (!sent()) throw new Error('приказ пополнить стрелы не принят:\n' + logs.slice(-12).join('\n'));
    await page.waitForTimeout(6000);
    await shot('tents_04_back');
  } else if (scenario === 'fps') {
    // Shift+' — по 18 отрядов на сторону: время кадра в расстановке, на ходу и в схватке
    const b0 = logs.length;
    await shiftKey("'", 'бой Q28: поле', b0);
    await waitLog('бой Q28: карта', b0, 60);
    await page.waitForTimeout(3000);
    const frames = async (name) => {
      const r = await page.evaluate(
        () =>
          new Promise((done) => {
            const d = [];
            let last = performance.now();
            const t0 = last;
            const step = () => {
              const now = performance.now();
              d.push(now - last);
              last = now;
              if (now - t0 < 6000) requestAnimationFrame(step);
              else done(d.sort((a, b) => a - b));
            };
            requestAnimationFrame(step);
          }),
      );
      const q = (p) => r[Math.min(r.length - 1, Math.floor(r.length * p))].toFixed(1);
      const mean = r.reduce((a, b) => a + b, 0) / r.length;
      console.log(`кадр ${name}: средний ${mean.toFixed(1)} мс (${(1000 / mean).toFixed(0)} к/с), медиана ${q(0.5)}, 95 % ${q(0.95)}, худший ${q(1)}`);
      await shot(`fps_${name}`);
    };
    await frames('deploy');
    await key('Space', 700);
    await waitLog('бой Q16: бой начат', b0, 20);
    await key('KeyA', 300);
    await click(909 + 30, 703, 400, 'right');
    await click(909, 703, 400);
    await frames('march');
    for (let i = 0; i < 240 && !has('бой Q28: контакт', b0); i++) await page.waitForTimeout(500);
    await page.waitForTimeout(8000);
    await frames('melee');
  } else if (scenario === 'field') {
    // 1. Shift+G — бой в боевом виде: поле по карте-шаблону, расстановка
    const b0 = logs.length;
    await shiftKey('KeyG', 'бой Q28: поле', b0);
    await waitLog('бой Q28: карта', b0, 60);
    await page.waitForTimeout(3000);
    await shot('01_deploy');
    // 2. рамка по полю — свои отряды; протяжка ПКМ ставит строй лицом
    await drag(60, 110, 960, 620, 'left', '02_band');
    await shot('03_selected');
    await drag(500, 330, 600, 330, 'right', '04_place_facing');
    await page.waitForTimeout(600);
    await shot('05_placed');
    // 3. Space — бой; A — все; ПКМ дважды по полю — бегом вперёд
    await key('Space', 700);
    await waitLog('бой Q16: бой начат', b0, 20);
    await key('KeyA', 300);
    const dbl = async (x, y, button = 'right') => {
      await page.mouse.move(...at(x, y));
      for (let i = 0; i < 2; i++) {
        await page.mouse.down({ button });
        await page.waitForTimeout(40);
        await page.mouse.up({ button });
        await page.waitForTimeout(90);
      }
    };
    await dbl(960, 330);
    await waitLog('бой Q28: приказ', b0, 20);
    const fps = await page.evaluate(
      () =>
        new Promise((done) => {
          let n = 0;
          const t0 = performance.now();
          const step = () => {
            n += 1;
            const dt = performance.now() - t0;
            if (dt < 4000) requestAnimationFrame(step);
            else done((n * 1000) / dt);
          };
          requestAnimationFrame(step);
        }),
    );
    console.log(`кадров/с (SwiftShader): ${fps.toFixed(1)}`);
    await shot('06_march');
    // 4. камера по миникарте — на врага
    await click(909 + 50, 703, 900);
    await shot('07_enemy_half');
    // 5. всем — навстречу по миникарте (ПКМ), Numpad * — ×10 на подход, камера за отрядом (значок дважды)
    const follow = async () => {
      await click(370, 700, 400);
      await click(370, 700, 400);
      await key('KeyA', 200);
    };
    await click(909 + 30, 703, 400, 'right');
    await key('NumpadMultiply', 200);
    const contact = async (from, secs) => {
      for (let i = 0; i < secs * 4 && !has('бой Q28: контакт', from); i++) await page.waitForTimeout(250);
      await key('NumpadMultiply', 200);
    };
    await contact(b0, 60);
    for (let i = 0; i < Number(process.env.MELEE || 8) && !has('бой Q15: исход', b0); i++) {
      await follow();
      await key(['F9', 'F8', 'F6', 'F7', 'F5'][i % 5], 200);
      await page.waitForTimeout(2000);
      await shot(`08_battle_${i}`);
    }
    await key('NumpadMultiply', 200);
    await waitLog('бой Q15: исход', b0, 240);
    await key('NumpadMultiply', 200);
    await page.waitForTimeout(1500);
    await shot('09_outcome');
    await click(272 + 240, 170 + 330 - 24, 1500); // «Хорошо»
  } else {
    // 1. Shift+S дважды — осада ближайшего чужого города и штурм; «Веду сам»
    const s0 = logs.length;
    await shiftKey('KeyS', 'осада Q17: осада', s0);
    await page.waitForTimeout(1500);
    const s1 = logs.length;
    await shiftKey('KeyS', 'осада Q17: штурм', s1);
    await waitLog('бой Q16: свиток', s1, 20);
    await page.waitForTimeout(1000);
    for (let i = 0; i < 4 && !has('бой Q16: боевой вид', s1); i++) await click(430, 488, 1200);
    await waitLog('бой Q28: карта', s1, 60);
    await page.waitForTimeout(3000);
    await shot('11_siege_deploy');
    // камера — к воротам, на которые идёт штурм
    const gate = logs.join('\n').match(/бой Q28: ворота (\d+) (\d+) из (\d+)/);
    if (!gate) throw new Error('нет ворот');
    const [gx, gy] = [1, 2].map((i) => gate[i] / gate[3] * 2 - 1);
    const [mx, my] = [Math.round(909 + gx * 108), Math.round(703 + gy * 54)];
    await click(mx, my, 1500);
    await shot('12_siege_wall');
    await key('Space', 700);
    await waitLog('бой Q16: бой начат', s1, 20);
    await key('KeyA', 300);
    await key('NumpadMultiply', 200);
    for (let i = 0; i < 4; i++) {
      await page.waitForTimeout(3000);
      await shot(`13_siege_${i}`);
    }
    await click(mx + 6, my, 400, 'right');
    for (let i = 4; i < 10 && !has('бой Q15: исход', s1); i++) {
      await page.waitForTimeout(3000);
      await shot(`13_siege_${i}`);
      if (i > 4) continue;
      // отряды подошли — лазанье на обычной скорости
      await key('NumpadMultiply', 200);
      for (let k = 0; k < 3; k++) {
        await page.waitForTimeout(4000);
        await shot(`14_ladder_${k}`);
      }
      await key('NumpadMultiply', 200);
    }
  }
  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  console.log(logs.filter((l) => /бой Q(1[56]|28)|осада Q17/.test(l)).join('\n'));
  await browser.close();
  if (bad.length) throw new Error('в консоли есть ошибки');
}

(async () => {
  if (only === 'fps') await run(only);
  for (const s of ['field', 'siege', 'river', 'camp', 'tents']) if (!only || only === s) await run(s);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
