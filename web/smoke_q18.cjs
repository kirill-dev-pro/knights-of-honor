// Smoke бунтовщиков и лоялистов (Q18) в headless Chromium → кадры docs/smoke/q18/: старт кампании за
// Францию (меню, как web/smoke_q15.cjs), пауза, Space — столица (окно провинции, камера по центру),
// Shift+N — отладочный бунт у столицы (серые бунтовщики), Shift+N ещё шесть раз — опыт +800 за раз
// (знаменитый на 800, звёзды и элитные отряды — фигурок больше), Shift+L — лоялисты (три отряда,
// цвет прежнего хозяина), затем лимиты: выбор шести своих провинций по крапу и Shift+N в каждой —
// пятая армия королевства встаёт, шестая — «q18: лимит — Kingdom»; снятие паузы — живая карта
// (бунтовщики жгут зоны, бой с армией короля). Запуск как у web/smoke.cjs (PWCORE, CHROME, URL;
// SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8118/ node web/smoke_q18.cjs docs/smoke/q18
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
  await page.goto(process.env.URL || 'http://127.0.0.1:8118/', { waitUntil: 'load' });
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
  await waitLog('стратегическая карта готова');
  await waitLog('карта партии');
  await waitLog('армии: граф карты');
  await page.waitForTimeout(2500);

  // экран 1024×768 по центру окна 1280×900: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) => page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const click = async (x, y, wait = 600, button = 'left') => {
    await page.mouse.click(...at(x, y), { button });
    await page.waitForTimeout(wait);
  };
  const mid = (x, y, w, h) => [x + w / 2, y + h / 2];
  const key = async (k, wait = 600) => {
    await page.keyboard.press(k);
    await page.waitForTimeout(wait);
  };
  // Shift держим отдельно и с зазорами: на медленных кадрах SwiftShader `up('Shift')` может
  // попасть в тот же фрейм, что и клавица, — и `any_pressed(Shift)` уже false
  const pressShift = async (k) => {
    await page.keyboard.down('Shift');
    await page.waitForTimeout(150);
    await page.keyboard.down(k);
    await page.waitForTimeout(150);
    await page.keyboard.up(k);
    await page.waitForTimeout(150);
    await page.keyboard.up('Shift');
    await page.waitForTimeout(400);
  };
  // Shift+клавиша с повтором: строка `s` в консоли — признак, что кадр Bevy увидел нажатие
  const shiftWait = async (k, s, from, tries = 3) => {
    for (let i = 0; i < tries; i++) {
      await pressShift(k);
      for (let j = 0; j < 16; j++) {
        if (has(s, from)) return;
        await page.waitForTimeout(250);
      }
    }
    throw new Error(`нет «${s}» в консоли после ${tries} нажатий`);
  };

  // 0. старт кампании: «Один игрок» → «Европа» → Франция → «Играть»
  await click(890, 271, 900);
  await click(880, 271, 1500);
  await click(400, 370, 900);
  const before = logs.length;
  await click(...mid(861, 687, 126, 53), 600);
  await waitLog('карта партии', before);
  await page.waitForTimeout(2500);

  // 1. пауза и Space — столица выбрана, окно провинции (риск мятежа), камера по центру
  await page.keyboard.press('p');
  await page.waitForTimeout(400);
  await page.keyboard.press('Space');
  await page.waitForTimeout(1200);
  await shot('01_capital_risk');

  // 2. Shift+N — отладочный бунт у столицы: серые бунтовщики без знамени
  let b0 = logs.length;
  await shiftWait('KeyN', 'q18: бунт', b0);
  await page.keyboard.press('Escape'); // окно провинции
  await page.waitForTimeout(500);
  await shot('02_rebels_spawned');

  // 3. Shift+N — опыт +800: знаменитый мятежник (1★, элитный отряд)
  b0 = logs.length;
  await shiftWait('KeyN', 'звёзд 1 color', b0);
  await shot('03_famous_rebel');

  // 4. ещё три раза — 4★: бонус атаки, элитные отряды (фигурок семь)
  for (let i = 0; i < 3; i++) {
    b0 = logs.length;
    await shiftWait('KeyN', `звёзд ${i + 2} color`, b0);
  }
  await click(510, 519, 350);
  await shot('04_stars_elite');

  // 5. Shift+L — лоялисты: белый флаг и знамя прежнего хозяина (цвет державы)
  b0 = logs.length;
  await shiftWait('KeyL', 'q18: лоялисты', b0);
  await click(510, 519, 350);
  await shot('05_loyalists');

  // 6. лимиты: окна закрыты, zoom ×1/8, деревню протяжкой в левую свободную часть (x≈280) —
  //    кольцо точек вокруг неё все с x < 410 (клик правее тянул бы камеру и уводил её к Кракову);
  //    Shift+N в каждой: пятая армия королевства встаёт, шестая получает «лимит — Kingdom»
  //    (точки, попавшие в уже поднятый бунт, дают «опыт» — пропускаем)
  await page.keyboard.press('Escape');
  await page.waitForTimeout(250);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(250);
  for (let i = 0; i < 5; i++) await key('Minus', 150);
  const drag = async (dx, dy) => {
    await page.mouse.move(...at(400, 390));
    await page.mouse.down();
    for (let i = 1; i <= 8; i++) {
      await page.mouse.move(...at(400 + Math.round(dx * i / 8), 390 + Math.round(dy * i / 8)));
      await page.waitForTimeout(40);
    }
    await page.mouse.up();
    await page.waitForTimeout(350);
  };
  // деревню — в левую часть (x≈280); четыре ступени сетки: между ними вид сдвигается на
  // (+90, −80) (запад и юг), чтобы Ажю, Лангедок и Прованс входили в левую свободную часть;
  // все точки x < 410 — клик не тянул бы камеру
  await drag(-302, 0);
  const grid = [];
  for (const y of [100, 185, 270, 355, 440, 525, 610, 695]) {
    for (const x of [60, 145, 230, 315, 400]) grid.push([x, y]);
  }
  let limit = false;
  for (let stage = 0; stage < 4 && !limit; stage++) {
    if (stage > 0) await drag(90, -80);
    for (const [x, y] of grid) {
      await click(x, y, 450);
      b0 = logs.length;
      await pressShift('KeyN');
      await page.keyboard.press('Escape');
      await page.waitForTimeout(220);
      if (has('q18: лимит', b0)) {
        limit = true;
        break;
      }
    }
  }
  // южная дуга прогулкой: клик правее 410 перееzentрует карту (замок под курсором — в (212, y)),
  // смещения обходят Лангедок и Прованс вокруг якоря
  if (!limit) {
    const walk = [
      [612, 384], [612, 514], [612, 644], [462, 644], [462, 514], [462, 384],
      [462, 254], [612, 254], [612, 124], [462, 124],
    ];
    for (const [x, y] of walk) {
      await click(x, y, 450);
      b0 = logs.length;
      await pressShift('KeyN');
      await page.keyboard.press('Escape');
      await page.waitForTimeout(220);
      if (has('q18: лимит', b0)) {
        limit = true;
        break;
      }
    }
  }
  await shot('06_limits');
  if (!limit) console.log('ВНИМАНИЕ: «q18: лимит» не появился — точки крапа могли попасть в одни провинции');

  // 7. живая карта: бунтовщики жгут зоны, возможен бой с армией короля
  await page.keyboard.press('p');
  await page.waitForTimeout(Number(process.env.LIVE_MS || 10000));
  await shot('07_living');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const bad = logs.filter((l) => /pageerror|panicked|error:/.test(l));
  if (bad.length) console.log('ошибки консоли:\n' + bad.join('\n'));
  console.log(logs.filter((l) => /q18:/.test(l)).join('\n'));
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});