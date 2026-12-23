// Смоук Q34 в headless Chromium → кадры docs/smoke/q34/: кампания за Францию, Alt+Shift+; (`game/q34_debug.rs`) —
// бой с королём соседа, рядом свободная армия его маршала. «Веду сам»: пока идёт бой, мир стоит («Боевая пауза»),
// через десять секунд боя маршал получает приказ, доходит и выводит отряды на поле; «Выйти» — мир снова идёт.
//
//   python3 web/serve.py 8135 web/dist &
//   ANGLE=metal URL=http://127.0.0.1:8135/ PWCORE=… CHROME=… node web/smoke_q34.cjs docs/smoke/q34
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
      for (let a = 0; a < 5 && !has('сцена Q34', s); a++) {
        await page.keyboard.down('Shift');
        await page.keyboard.down('Alt');
        await page.waitForTimeout(250);
        await page.keyboard.press(key);
        await page.waitForTimeout(250);
        await page.keyboard.up('Alt');
        await page.keyboard.up('Shift');
        for (let i = 0; i < 16 && !has('сцена Q34', s); i++) await page.waitForTimeout(250);
      }
      await waitAny(['сцена Q34'], s, 5);
      const l = logs.slice(s).find((x) => x.includes('сцена Q34'));
      if (/WARN/.test(l)) throw new Error(l);
      console.log(`${scenario}: ${l.replace(/^.*сцена Q34/, 'сцена Q34')}`);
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

    const s = await scene('Semicolon');
    await waitAny(['бой Q16: свиток'], s, 30);
    await page.waitForTimeout(600);
    await shot('help_01_scroll');
    await click(312 + 48 + 70, 220 + 250 + 18, 900); // «Веду сам»
    await waitAny(['бой Q34: мир стоит'], s, 30);
    await page.waitForTimeout(1500);
    await shot('help_02_deploy');
    await page.keyboard.press('Space');
    await waitAny(['бой Q16: бой начат'], s, 20);
    await waitAny(['идёт в бой'], s, 60);
    await shot('help_03_called');
    await waitAny(['вступила в бой', 'бой Q15: исход'], s, 120);
    if (!has('вступила в бой', s)) throw new Error('бой кончился раньше, чем подошла подмога');
    await page.waitForTimeout(1500);
    await shot('help_04_joined');
    await click(909 + 40, 703, 1200); // миникарта: сторона врага
    await shot('help_05_field');
    await page.keyboard.press('Escape');
    await waitAny(['бой Q34: мир идёт'], s, 20);
    await page.waitForTimeout(1500);
    await shot('help_06_left');
    const ms = logs.slice(s).filter((l) => l.includes('бой Q34: мир')).map((l) => +/мира (\d+)/.exec(l)[1]);
    if (ms[0] !== ms[1]) throw new Error(`мир не стоял: ${ms}`);
    for (const l of logs.slice(s).filter((x) => x.includes('бой Q34'))) console.log(l.replace(/^.*бой Q34/, 'бой Q34'));
    const bad = logs.filter((l) => /pageerror|panicked|^error/.test(l));
    if (bad.length) throw new Error('ошибки в консоли:\n' + bad.slice(0, 10).join('\n'));
  } finally {
    require('fs').writeFileSync(`${process.env.LOGS || out}/${scenario}.log`, logs.join('\n'));
    await browser.close();
  }
}

(async () => {
  for (const s of only ? [only] : ['help']) await run(s);
  console.log('ok');
})().catch((e) => {
  console.error(e.message);
  process.exit(1);
});
