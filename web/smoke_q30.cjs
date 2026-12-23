// Смоук морского боя (Q30) в headless Chromium → кадры docs/smoke/q30/: кампания за Францию, Alt+Shift+B —
// своя армия на рейде, чужая идёт к ней под парусом; встреча → бой сам, без свитка «Веду сам»; панель боя с
// фоном sea.bmp; первые 10 с без потерь; исход. Второй сценарий — «Отступить» посреди боя. Запуск:
//
//   python3 web/serve.py 8129 web/dist &
//   ANGLE=metal URL=http://127.0.0.1:8129/ PWCORE=… CHROME=… node web/smoke_q30.cjs docs/smoke/q30 [battle|retreat]
const { chromium } = require(process.env.PWCORE || 'playwright-core');

const out = process.argv[2] || '.';
const only = process.argv[3]; // battle | retreat; без него — оба

async function run(scenario) {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    args: [`--use-angle=${process.env.ANGLE || 'swiftshader'}`, '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const logs = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: 1 });
    page.on('console', (m) => logs.push(m.type() + ': ' + m.text()));
    page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
    await page.goto(process.env.URL || 'http://127.0.0.1:8129/', { waitUntil: 'load' });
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
    const shot = (name) => page.screenshot({ path: `${out}/${name}.png` });
    const click = async (x, y, wait = 600) => {
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.waitForTimeout(120);
      await page.mouse.up();
      await page.waitForTimeout(wait);
    };
    await waitLog('стратегическая карта готова');
    await waitLog('карта партии');
    await waitLog('армии: граф карты');
    await page.waitForTimeout(2500);
    // «Один игрок» → «Европа» → Франция → «Играть»
    await click(890, 271, 900);
    await click(880, 271, 1500);
    await click(400, 370, 900);
    const before = logs.length;
    await click(861 + 63, 687 + 26, 600);
    await waitLog('карта партии', before);
    await page.waitForTimeout(2500);

    // Alt+Shift+B — корабли в море; на медленном headless нажатие иногда не попадает в кадр Bevy
    const s = logs.length;
    const sent = 'морской бой Q30: корабль';
    for (let a = 0; a < 5 && !has(sent, s); a++) {
      await page.keyboard.down('Shift');
      await page.keyboard.down('Alt');
      await page.waitForTimeout(250);
      await page.keyboard.press('KeyB');
      await page.waitForTimeout(250);
      await page.keyboard.up('Alt');
      await page.keyboard.up('Shift');
      for (let i = 0; i < 16 && !has(sent, s); i++) await page.waitForTimeout(250);
    }
    await waitLog(sent, s, 5);
    await waitLog('корабли Q30: лист цвета', s, 30);
    // подход врага: последний кадр до встречи
    for (let i = 0; i < 120 && !has('бой Q15: начался', s); i++) {
      if (scenario === 'battle') await shot('battle_01_sail');
      await page.waitForTimeout(400);
    }
    await waitLog('бой Q15: начался', s, 5);
    const t0 = Date.now();
    await page.waitForTimeout(1500);
    if (has('свиток', s)) throw new Error('морскому бою предложен свиток «Веду сам»');
    await shot(`${scenario}_02_start`);
    if (scenario === 'retreat') {
      await page.waitForTimeout(12000);
      await shot('retreat_03_before');
      await click(214 + 190 + 60, 88 + 318 - 34 + 12, 0); // «Отступить»
    } else {
      await page.waitForTimeout(6000);
      await shot('battle_03_grace');
      await page.waitForTimeout(12000);
      await shot('battle_04_losses');
      await click(214 + 596 - 16, 88 + 16, 900); // крестик панели: корабли в бою на карте
      await shot('battle_04_map');
    }
    await waitLog('бой Q15: исход', s, 180);
    const line = logs.slice(s).find((l) => l.includes('бой Q15: исход'));
    console.log(`${scenario}: ${line.replace(/^.*бой Q15/, 'бой Q15')} (реальных с ${((Date.now() - t0) / 1000).toFixed(1)})`);
    await page.waitForTimeout(1500);
    await shot(`${scenario}_05_outcome`);
    await click(272 + 240, 170 + 330 - 24, 1200); // «Хорошо»
    await shot(`${scenario}_06_after`);
    const bad = logs.filter((l) => /pageerror|panicked|^error/.test(l));
    if (bad.length) throw new Error('ошибки в консоли:\n' + bad.slice(0, 10).join('\n'));
  } finally {
    require('fs').writeFileSync(`${process.env.LOGS || out}/${scenario}.log`, logs.join('\n'));
    await browser.close();
  }
}

(async () => {
  for (const s of only ? [only] : ['battle', 'retreat']) await run(s);
  console.log('ok');
})().catch((e) => {
  console.error(e.message);
  process.exit(1);
});
