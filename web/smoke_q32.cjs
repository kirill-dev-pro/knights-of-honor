// Смоук Q32 в headless Chromium → кадры docs/smoke/q32/: кампания за Францию и три сцены `game/q32_debug.rs`:
//   sea    — Alt+Shift+X: слабый флот ИИ вступает в бой и сам уходит из него;
//   land   — Alt+Shift+K: то же в поле, ушедшая армия отбегает и цела;
//   voyage — Alt+Shift+Q: армия ИИ идёт к причалу, садится, огибает сушу и высаживается у врага.
// Решение уйти — бросок на бой и армию (75 % с игроком и королём во главе): стоит до конца — сцена снова.
//
//   python3 web/serve.py 8135 web/dist &
//   ANGLE=metal URL=http://127.0.0.1:8135/ PWCORE=… CHROME=… node web/smoke_q32.cjs docs/smoke/q32 [sea|land|voyage]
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
      for (let a = 0; a < 5 && !has('сцена Q32', s); a++) {
        await page.keyboard.down('Shift');
        await page.keyboard.down('Alt');
        await page.waitForTimeout(250);
        await page.keyboard.press(key);
        await page.waitForTimeout(250);
        await page.keyboard.up('Alt');
        await page.keyboard.up('Shift');
        for (let i = 0; i < 16 && !has('сцена Q32', s); i++) await page.waitForTimeout(250);
      }
      await waitAny(['сцена Q32'], s, 5);
      const l = logs.slice(s).find((x) => x.includes('сцена Q32'));
      if (/WARN/.test(l)) throw new Error(l);
      console.log(`${scenario}: ${l.replace(/^.*сцена Q32/, 'сцена Q32')}`);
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

    if (scenario === 'voyage') {
      const s = await scene('KeyQ');
      await page.waitForTimeout(800);
      await shot('voyage_01_quay');
      // с этого места — на скорости 10
      await page.keyboard.press('NumpadMultiply');
      await waitAny(['на корабле'], s, 180);
      await shot('voyage_02_board');
      for (let i = 3; i <= 8 && !has('на берегу', s); i++) {
        await page.waitForTimeout(1500);
        if (!has('на берегу', s)) await shot(`voyage_0${i}_sail`);
      }
      await waitAny(['на берегу'], s, 240);
      await shot('voyage_09_land');
      for (const l of logs.slice(s).filter((x) => x.includes('ИИ Q32: армия') && /на (корабле|берегу)/.test(x))) {
        console.log(`voyage: ${l.replace(/^.*ИИ Q32/, 'ИИ Q32')}`);
      }
    } else {
      let gone = false;
      for (let i = 1; i <= 3 && !gone; i++) {
        const s = await scene(scenario === 'sea' ? 'KeyX' : 'KeyK');
        await waitAny(['бой Q15: начался'], s, 120);
        await page.waitForTimeout(scenario === 'sea' ? 2500 : 200); // бой в поле короче
        await shot(`${scenario}_01_battle`);
        const hit = await waitAny(['ИИ Q32: армия ушла из боя', 'бой Q15: исход'], s, 180);
        gone = hit.startsWith('ИИ');
        await waitAny(['бой Q15: исход'], s, 30);
        await page.waitForTimeout(700);
        const l = logs.slice(s).find((x) => x.includes('бой Q15: исход'));
        console.log(`${scenario}: ${gone ? 'ушла' : 'стояла до конца'} — ${l.replace(/^.*бой Q15/, 'бой Q15')}`);
        await shot(`${scenario}_02_outcome`);
        await click(272 + 240, 170 + 330 - 24, 1200); // «Хорошо»
        await shot(`${scenario}_03_after`);
      }
      if (!gone) throw new Error('за три боя армия ИИ ни разу не ушла');
    }
    const bad = logs.filter((l) => /pageerror|panicked|^error/.test(l));
    if (bad.length) throw new Error('ошибки в консоли:\n' + bad.slice(0, 10).join('\n'));
  } finally {
    require('fs').writeFileSync(`${process.env.LOGS || out}/${scenario}.log`, logs.join('\n'));
    await browser.close();
  }
}

(async () => {
  for (const s of only ? [only] : ['sea', 'land', 'voyage']) await run(s);
  console.log('ok');
})().catch((e) => {
  console.error(e.message);
  process.exit(1);
});
