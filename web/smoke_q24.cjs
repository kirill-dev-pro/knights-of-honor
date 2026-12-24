// Смоук звука (Q24) в headless Chromium → кадры docs/smoke/q24/. Звук не услышать — проверяются журнал
// (`q24: музыка …`, `q24: голос …`), атрибуты `<html>` (`data-koh-music`, `data-koh-voice`,
// `data-koh-sound`, `data-koh-volumes`) и состояние AudioContext (`window.__kohAudio`, web/index.html).
//
// 1. Главное меню (`?nomovies`): музыка меню, AudioContext «running» после щелчка.
// 2. «Настройки»: стрелка «−» музыки, щелчок по полосе «Голоса», выключатель «Голоса» туда-обратно,
//    «Эффекты» выкл → громкости в `data-koh-volumes` и `localStorage['koh.sound']`.
// 3. Кампания за Францию: музыка карты, приветствие вестника.
// 4. Армия короля (Tab) нанимает отряды, Shift+B — бой с мятежниками, «Веду сам»: музыка боя, голос BIS
//    (развёртывание), Space — клич отряда, комментатор по ходу боя; табличка исхода, музыка карты.
// 5. Перезагрузка: громкости из `localStorage` те же.
//
//   python3 web/serve.py 8124 web/dist &
//   URL=http://127.0.0.1:8124 SMOKE_LOGS=1 node web/smoke_q24.cjs docs/smoke/q24
const { chromium } = require(process.env.PWCORE || 'playwright-core');

(async () => {
  const out = process.argv[2] || '.';
  const base = (process.env.URL || 'http://127.0.0.1:8124/').replace(/\/?$/, '/');
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    args: [`--use-angle=${process.env.ANGLE || 'swiftshader'}`, '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const page = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: 1 });
  const logs = [];
  page.on('console', (m) => logs.push(m.type() + ': ' + m.text()));
  page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
  await page.goto(base + '?nomovies', { waitUntil: 'load' });
  await page.evaluate(() => localStorage.clear());
  await page.reload({ waitUntil: 'load' });

  const has = (s, from = 0) => logs.slice(from).some((l) => l.includes(s));
  const waitLog = async (s, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      if (has(s, from)) return;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет «${s}» в консоли:\n` + logs.join('\n'));
  };
  const attrs = () =>
    page.evaluate(() => {
      const r = document.documentElement;
      return {
        music: r.getAttribute('data-koh-music'),
        voice: r.getAttribute('data-koh-voice'),
        sound: r.getAttribute('data-koh-sound'),
        volumes: JSON.parse(r.getAttribute('data-koh-volumes') || 'null'),
        ctx: window.__kohAudio ? window.__kohAudio.state() : 'нет шима',
        stored: localStorage.getItem('koh.sound'),
      };
    });
  const report = [];
  const note = async (what) => {
    const a = await attrs();
    report.push(`${what}: музыка=${a.music} голос=${a.voice} [${a.sound}] ctx=${a.ctx} громкости=${JSON.stringify(a.volumes)}`);
    return a;
  };
  const expect = (ok, msg) => {
    if (!ok) throw new Error(msg + '\n' + report.join('\n') + '\n' + logs.join('\n'));
  };

  // окно 1024×768: панели пристыкованы к краям окна (4bab91c)
  const off = { x: 0, y: 0 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const click = async (x, y, wait = 600, button = 'left') => {
    await page.mouse.click(...at(x, y), { button });
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 600) => {
    await page.keyboard.press(k);
    await page.waitForTimeout(wait);
  };
  const mid = (x, y, w, h) => [x + w / 2, y + h / 2];
  const waitAttr = async (pred, what, secs = 30) => {
    for (let i = 0; i < secs * 4; i++) {
      if (pred(await attrs())) return;
      await page.waitForTimeout(250);
    }
    throw new Error(`не дождались: ${what}\n` + JSON.stringify(await attrs()) + '\n' + logs.join('\n'));
  };

  // ---------------------------------------------------------------- 1. меню
  await waitLog('q26: игра готова');
  await waitLog('q24: звук — музыка');
  await page.mouse.click(...at(500, 740)); // жест игрока: будит AudioContext (пустое место меню)
  await waitLog('q24: музыка menu');
  await page.waitForTimeout(2000);
  let a = await note('меню');
  expect(a.music && a.music.startsWith('menu:'), 'музыка меню не играет');
  expect(/running/.test(a.ctx), 'AudioContext не проснулся: ' + a.ctx);
  await shot('01_menu_music');

  // ---------------------------------------------------------------- 2. настройки
  // «Настройки» — четвёртый пункт меню; окно prefs.in2 с левого верхнего угла 173,149
  await click(890, 397, 1200);
  const pw = (x, y) => [173 + x, 149 + y];
  a = await note('настройки, по умолчанию');
  expect(a.volumes && a.volumes.music === 60 && a.volumes.voice === 90, 'громкости по умолчанию не те');
  await shot('02_prefs_defaults');
  let b = logs.length;
  await click(...pw(204 + 10, 89 + 10), 500); // музыка: стрелка «−»
  await waitLog('q24: громкость музыка 50', b, 10);
  await click(...pw(204 + 23, 137 + 10), 500); // голоса: левый край полосы → 0
  await waitAttr((x) => x.volumes.voice === 0, 'голоса → 0');
  await click(...pw(204 + 81, 137 + 10), 500); // голоса: середина полосы → 50
  await waitAttr((x) => x.volumes.voice === 50, 'голоса → 50');
  await click(...pw(204 + 152, 113 + 10), 500); // эффекты: стрелка «+»
  await waitAttr((x) => x.volumes.sfx === 85, 'эффекты +10');
  await click(...pw(46 + 8, 138 + 11), 500); // «Голоса» выкл
  await waitAttr((x) => x.volumes.voice_on === false, 'голоса выкл');
  await page.waitForTimeout(400);
  await shot('03_prefs_voices_off');
  await click(...pw(46 + 8, 138 + 11), 500); // «Голоса» вкл
  await waitAttr((x) => x.volumes.voice_on === true, 'голоса вкл');
  a = await note('настройки, изменены');
  expect(a.stored && JSON.parse(a.stored).music === 50, 'громкости не сохранились в localStorage');
  await shot('04_prefs_changed');
  await key('Escape', 900);

  // ---------------------------------------------------------------- 3. кампания: карта
  // «Один игрок» → «Европа» → Франция → «Играть» (как web/smoke_q16.cjs)
  await click(890, 271, 900);
  await click(880, 271, 1500);
  await click(400, 370, 900);
  b = logs.length;
  await click(...mid(861, 687, 126, 53), 600);
  await waitLog('карта партии', b);
  await waitLog('q24: музыка world', b, 60);
  await waitLog('q24: голос herald', b, 60);
  await page.waitForTimeout(2500);
  a = await note('карта');
  expect(a.music && a.music.startsWith('world:'), 'музыка карты не играет');
  await shot('05_map_world_music');

  // ---------------------------------------------------------------- 4. бой
  // король входит в столицу: панель города с армией, «Вербовать войска» — ополчение и лучники края (как web/smoke_q16.cjs)
  await key('Tab', 1200);
  // король стоит у ворот (Q38, `x:5fb4f0`): нанимать — войти в город, ПКМ по замку
  await click(430, 290, 3000, 'right');
  await key('Tab', 1200);
  // склад на старте пуст (Q40), а отряду нужна еда: 20 секунд на ×10 (Numpad * — туда и обратно)
  await key('NumpadMultiply', 150);
  await page.waitForTimeout(20000);
  await key('NumpadMultiply', 150);
  await click(573, 660, 1200);
  for (const x of [591, 591, 591, 683]) await click(x, 434, 700);
  await click(759, 620, 600); // закрыть найм
  await page.mouse.move(...at(900, 300));
  b = logs.length;
  for (let attempt = 0; attempt < 4 && !has('бой Q16: свиток', b); attempt++) {
    await page.keyboard.down('Shift');
    await page.waitForTimeout(200);
    await page.keyboard.press('KeyB');
    await page.waitForTimeout(200);
    await page.keyboard.up('Shift');
    for (let i = 0; i < 16 && !has('бой Q16: свиток', b); i++) await page.waitForTimeout(250);
  }
  await waitLog('бой Q16: свиток', b, 20);
  await page.waitForTimeout(600);
  await click(312 + 48 + 70, 220 + 250 + 18, 900); // «Веду сам»
  await waitLog('бой Q16: боевой вид', b, 20);
  await waitLog('q24: музыка battle', b, 30);
  await waitLog('q24: голос bis', b, 30);
  await page.waitForTimeout(1500);
  a = await note('боевой вид, развёртывание');
  expect(a.music && a.music.startsWith('battle:'), 'музыка боя не играет');
  await shot('06_battle_deploy_bis');
  b = logs.length;
  await key('Space', 700);
  await waitLog('бой Q16: бой начат', b, 20);
  await waitLog('ack_charge', b, 30);
  await key('NumpadMultiply', 200); // realtime-бой Q28 идёт минуты: ×10
  // комментатор: реплика (заметка, порог потерь/морали, бегство) может прийти и к самому
  // концу — ждём её или исхода боя, а после исхода ещё 20 с (реплика из очереди голосов доигрывает)
  for (let i = 0; i < 180 * 4 && !has('комментатор', b) && !has('бой Q15: исход', b); i++) {
    if (logs.some((l) => /pageerror|panicked/.test(l))) break;
    await page.waitForTimeout(250);
  }
  if (!has('комментатор', b)) await waitLog('комментатор', b, 20);
  await page.waitForTimeout(800);
  a = await note('бой, комментатор');
  await shot('07_battle_commentator');
  // мы стоим без приказов, и бой изредка не кончается сам: последний отряд врага с моралью 4 без конца подходит и
  // отходит (Q36, 3 боя из 60) — тогда «Отступить»
  for (let i = 0; i < 90 * 4 && !has('бой Q15: исход', b); i++) await page.waitForTimeout(250);
  if (!has('бой Q15: исход', b)) {
    console.log('бой не кончился за 90 с — отступаем');
    await click(275, 728, 400);
  }
  await waitLog('бой Q15: исход', b, 240);
  await key('NumpadMultiply', 200);
  await page.waitForTimeout(900);
  await click(272 + 240, 170 + 330 - 24, 900); // «Хорошо»
  await waitLog('q24: музыка world', b, 30);
  a = await note('карта после боя');
  await shot('08_map_after_battle');

  // ---------------------------------------------------------------- 5. громкости после перезагрузки
  b = logs.length;
  await page.reload({ waitUntil: 'load' });
  await waitLog('q26: игра готова', b);
  await page.waitForTimeout(1500);
  a = await note('после перезагрузки');
  expect(a.volumes && a.volumes.music === 50 && a.volumes.voice === 50 && a.volumes.sfx === 85,
    'громкости не восстановились после перезагрузки');

  if (process.env.SMOKE_LOGS) console.log(logs.filter((l) => /q24|бой Q1[56]|ERROR|panicked/.test(l)).join('\n'));
  console.log(report.join('\n'));
  const errors = logs.filter((l) => /pageerror|panicked|ERROR/.test(l));
  await browser.close();
  if (errors.length) {
    console.error(errors.join('\n'));
    process.exit(1);
  }
  console.log('smoke q24: ок,', out);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
