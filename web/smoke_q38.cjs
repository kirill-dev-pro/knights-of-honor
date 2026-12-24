// Смоук Q38 в headless Chromium → кадры docs/smoke/q38/: кампания за Францию, сцены `game/q38_debug.rs`.
//   scrolls Alt+Shift+` — сосед предлагает договор; отказ — тот же свиток с прибавкой; отказ ещё раз — свиток закрыт.
//           Потом письмо с угрозой за грабёж, «Аудиенция» ведёт в разговор с автором;
//   help    Alt+Shift+\ — наш штурм, к защитникам приходит армия: она внутри города, а не в поле.
//
//   python3 web/serve.py 8135 web/dist &
//   ANGLE=metal URL=http://127.0.0.1:8135/ PWCORE=… CHROME=… node web/smoke_q38.cjs docs/smoke/q38 [сцена]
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
      for (let a = 0; a < 5 && !has('сцена Q38', s); a++) {
        await page.keyboard.down('Shift');
        await page.keyboard.down('Alt');
        await page.waitForTimeout(250);
        await page.keyboard.press(key);
        await page.waitForTimeout(250);
        await page.keyboard.up('Alt');
        await page.keyboard.up('Shift');
        for (let i = 0; i < 16 && !has('сцена Q38', s); i++) await page.waitForTimeout(250);
      }
      await waitAny(['сцена Q38'], s, 5);
      const l = logs.slice(s).find((x) => x.includes('сцена Q38'));
      if (/WARN/.test(l)) throw new Error(l);
      console.log(`${scenario}: ${l.replace(/^.*сцена Q38/, 'сцена Q38')}`);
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
    if (scenario === 'scrolls') {
      await key('KeyP');
      const s = await scene('Backquote');
      await page.waitForTimeout(800);
      const icon = () => click(34, 505, 900);
      await icon();
      await shot('scrolls_01_offer');
      const no = async () => {
        const n = logs.length;
        for (let i = 0; i < 3 && !has('предложение Offer', n); i++) await click(289 + 374, 150 + 434, 700);
        return logs.slice(n).find((l) => l.includes('предложение Offer')) || '';
      };
      let l = await no();
      if (!l.includes('Sweetened')) throw new Error(`без прибавки: ${l}`);
      await shot('scrolls_02_sweeter');
      l = await no();
      if (!l.includes('false') || l.includes('Sweetened')) throw new Error(`второй отказ: ${l}`);
      await icon();
      await shot('scrolls_03_threat');
      await click(289 + 350, 150 + 404, 1200);
      await shot('scrolls_04_audience');
      if (has('WARN', s)) throw new Error('предупреждения');
    } else {
      const s = await scene('Backslash');
      await page.waitForTimeout(1500);
      for (let i = 0; i < 4 && !has('бой Q16: боевой вид', s); i++) await click(312 + 48 + 70, 220 + 250 + 18, 1200);
      await waitAny(['бой Q16: боевой вид'], s, 20);
      await page.waitForTimeout(1200);
      await shot('help_01_deploy');
      await key('Space');
      await waitAny(['Q38: подмога в городе'], s, 60);
      await key('KeyP', 200);
      await click(884, 706, 700); // миникарта: камера к стене
      await shot('help_02_inside');
      const m = /отрядов (\d+), за стенами (\d+)/.exec(logs.slice(s).find((l) => l.includes('Q38: подмога в городе')));
      if (m[1] !== m[2]) throw new Error(`за стенами не все: ${m[0]}`);
    }
    for (const l of logs.filter((x) => x.includes('Q38: '))) console.log(l.replace(/^.*?Q38: /, '  Q38: '));
    const bad = logs.filter((l) => /pageerror|panicked|^error/.test(l));
    if (bad.length) throw new Error('ошибки в консоли:\n' + bad.slice(0, 10).join('\n'));
  } finally {
    require('fs').writeFileSync(`${process.env.LOGS || out}/${scenario}.log`, logs.join('\n'));
    await browser.close();
  }
}

(async () => {
  for (const s of only ? [only] : ['scrolls', 'help']) await run(s);
  console.log('ok');
})().catch((e) => {
  console.error(e.message);
  process.exit(1);
});
