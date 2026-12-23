// Смоук Q36 в headless Chromium → кадры docs/smoke/q36/: кампания за Францию, сцены `game/q36_debug.rs`.
//   ship    Alt+Shift+/ — король-«Адмирал» на берегу: в походном строю кнопка корабля погашена, из лагеря (Num9)
//           корабль строится сразу (Num3), армия на воде рядом;
//   relief  Alt+Shift+, — столица в осаде, наша армия поодаль: «Снять осаду» — доходит, и осада становится боем;
//   sally   та же осада: «Вылазка» десятью людьми против 220 — проиграна, и город взят (exe x:57b2f0);
//   leave   Alt+Shift+. — бой в поле: «Отступить» — армия стоит до закрытия боя (около секунды), потом уходит.
//
//   python3 web/serve.py 8135 web/dist &
//   ANGLE=metal URL=http://127.0.0.1:8135/ PWCORE=… CHROME=… node web/smoke_q36.cjs docs/smoke/q36 [сцена]
const { chromium } = require(process.env.PWCORE || 'playwright-core');

const out = process.argv[2] || '.';
const only = process.argv[3];

async function run(scenario) {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    args: [`--use-angle=${process.env.ANGLE || 'swiftshader'}`, '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const logs = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: 1 });
    page.on('console', (m) => logs.push(m.type() + ': ' + m.text().replace(/ color: [a-z]+;.*$/s, '')));
    page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
    await page.goto(process.env.URL || 'http://127.0.0.1:8135/', { waitUntil: 'load' });
    await page.evaluate(() => localStorage.clear());
    const has = (s, from = 0) => logs.slice(from).some((l) => l.includes(s));
    const waitAny = async (list, from = 0, secs = 240) => {
      for (let i = 0; i < secs * 4; i++) {
        const hit = list.find((s) => has(s, from));
        if (hit) return hit;
        if (logs.some((l) => /pageerror|panicked/.test(l))) break;
        await page.waitForTimeout(250);
      }
      throw new Error(`нет «${list.join('» / «')}» в консоли:\n` + logs.slice(-40).join('\n'));
    };
    const shot = (name) => page.screenshot({ path: `${out}/${name}.png` });
    const click = async (x, y, wait = 600) => {
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.waitForTimeout(120);
      await page.mouse.up();
      await page.waitForTimeout(wait);
    };
    // Alt+Shift+клавиша; на медленном headless нажатие иногда не попадает в кадр Bevy
    const scene = async (key) => {
      const s = logs.length;
      for (let a = 0; a < 5 && !has('сцена Q36', s); a++) {
        await page.keyboard.down('Shift');
        await page.keyboard.down('Alt');
        await page.waitForTimeout(250);
        await page.keyboard.press(key);
        await page.waitForTimeout(250);
        await page.keyboard.up('Alt');
        await page.keyboard.up('Shift');
        for (let i = 0; i < 16 && !has('сцена Q36', s); i++) await page.waitForTimeout(250);
      }
      await waitAny(['сцена Q36'], s, 5);
      const l = logs.slice(s).find((x) => x.includes('сцена Q36'));
      if (/WARN/.test(l)) throw new Error(l);
      console.log(`${scenario}: ${l.replace(/^.*сцена Q36/, 'сцена Q36')}`);
      return s;
    };
    await waitAny(['стратегическая карта готова']);
    await waitAny(['карта партии']);
    await waitAny(['армии: граф карты']);
    console.log(logs.find((l) => l.includes('армии: граф карты')).replace(/^.*армии: граф/, 'граф'));
    await page.waitForTimeout(2500);
    // «Один игрок» → «Европа» → Франция → «Играть»
    await click(890, 271, 900);
    await click(880, 271, 1500);
    await click(400, 370, 900);
    const before = logs.length;
    await click(861 + 63, 687 + 26, 600);
    await waitAny(['карта партии'], before);
    await page.waitForTimeout(3500);

    const key = async (k, wait = 700) => {
      await page.keyboard.down(k);
      await page.waitForTimeout(120);
      await page.keyboard.up(k);
      await page.waitForTimeout(wait);
    };
    if (scenario === 'ship') {
      const s = await scene('Slash');
      await page.waitForTimeout(1500);
      await key('Numpad3');
      if (has('на корабле', s)) throw new Error('корабль построен без лагеря');
      await shot('ship_01_march');
      await key('Numpad9', 1200);
      await shot('ship_02_camp');
      await key('Numpad3', 300);
      await waitAny(['на корабле'], s, 5);
      await page.waitForTimeout(1200);
      await shot('ship_03_at_sea');
    } else if (scenario === 'relief') {
      const s = await scene('Comma');
      await page.waitForTimeout(1500);
      await shot('relief_01_siege');
      await click(309, 384, 1500);
      await shot('relief_02_marching');
      await waitAny(['в бою, TownAssault'], s, 120);
      await page.waitForTimeout(1200);
      await shot('relief_03_battle');
    } else if (scenario === 'sally') {
      const s = await scene('Comma');
      await page.waitForTimeout(1500);
      await click(584, 384, 700);
      await shot('sally_01_battle');
      await waitAny(['взят: вылазка разбита'], s, 120);
      console.log('  ' + logs.slice(s).find((l) => l.includes('вылазка разбита')).replace(/^.*осада Q17: /, ''));
      await page.waitForTimeout(1200);
      await shot('sally_02_town_lost');
    } else {
      const s = await scene('Period');
      await page.waitForTimeout(2500);
      await shot('leave_01_battle');
      await click(464, 384, 0);
      await waitAny(['отступает и стоит'], s, 5);
      await shot('leave_02_stands');
      await waitAny(['бой закрыт, армия'], s, 10);
      await page.waitForTimeout(1500);
      await shot('leave_03_gone');
      const ms = +/через (\d+) мс/.exec(logs.slice(s).find((l) => l.includes('бой закрыт, армия')))[1];
      if (ms > 1200) throw new Error(`бой закрылся через ${ms} мс`);
    }
    for (const l of logs.filter((x) => x.includes('Q36: '))) console.log(l.replace(/^.*?Q36: /, '  Q36: '));
    const bad = logs.filter((l) => /pageerror|panicked|^error/.test(l));
    if (bad.length) throw new Error('ошибки в консоли:\n' + bad.slice(0, 10).join('\n'));
  } finally {
    require('fs').writeFileSync(`${process.env.LOGS || out}/${scenario}.log`, logs.join('\n'));
    await browser.close();
  }
}

(async () => {
  for (const s of only ? [only] : ['ship', 'relief', 'sally', 'leave']) await run(s);
  console.log('ok');
})().catch((e) => {
  console.error(e.message);
  process.exit(1);
});
