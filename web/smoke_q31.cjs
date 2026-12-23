// Смоук временного бегства (Q31) в headless Chromium → кадры docs/smoke/q31/: кампания за Францию, Ctrl+Shift+B —
// отладочный бой с мятежниками равных сил, «Наблюдать» (раунды карты мира): отряд со сломленной моралью бежит
// (серая строка панели), но остаётся в бою: отвечает, если его достали врукопашную, через минуту — снова в строю.
// Исход. Запуск:
//
//   python3 web/serve.py 8134 web/dist &
//   ANGLE=metal URL=http://127.0.0.1:8134/ PWCORE=… CHROME=… node web/smoke_q31.cjs docs/smoke/q31
const { chromium } = require(process.env.PWCORE || 'playwright-core');

const out = process.argv[2] || '.';

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    args: [`--use-angle=${process.env.ANGLE || 'swiftshader'}`, '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const logs = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: 1 });
    page.on('console', (m) => logs.push(m.type() + ': ' + m.text()));
    page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
    await page.goto(process.env.URL || 'http://127.0.0.1:8134/', { waitUntil: 'load' });
    await page.evaluate(() => localStorage.clear());
    const find = (re, from = 0) => logs.slice(from).map((l) => l.match(re)).find(Boolean);
    const wait = async (re, from = 0, secs = 240) => {
      for (let i = 0; i < secs * 10; i++) {
        const m = find(re, from);
        if (m) return m;
        if (logs.some((l) => /pageerror|panicked/.test(l))) break;
        await page.waitForTimeout(100);
      }
      throw new Error(`нет «${re}» в консоли:\n` + logs.slice(-40).join('\n'));
    };
    const shot = (name) => page.screenshot({ path: `${out}/${name}.png` });
    const click = async (x, y, ms = 600) => {
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.waitForTimeout(120);
      await page.mouse.up();
      await page.waitForTimeout(ms);
    };
    await wait(/стратегическая карта готова/);
    await wait(/карта партии/);
    await wait(/армии: граф карты/);
    await page.waitForTimeout(2500);
    // «Один игрок» → «Европа» → Франция → «Играть»
    await click(890, 271, 900);
    await click(880, 271, 1500);
    await click(400, 370, 900);
    const before = logs.length;
    await click(861 + 63, 687 + 26, 600);
    await wait(/карта партии/, before);
    await page.waitForTimeout(2500);

    // Ctrl+Shift+B; нажатие иногда не попадает в кадр Bevy
    const s = logs.length;
    const sent = /бой Q15: отладочный бой (\d+)/;
    for (let a = 0; a < 5 && !find(sent, s); a++) {
      await page.keyboard.down('Shift');
      await page.keyboard.down('Control');
      await page.waitForTimeout(250);
      await page.keyboard.press('KeyB');
      await page.waitForTimeout(250);
      await page.keyboard.up('Control');
      await page.keyboard.up('Shift');
      for (let i = 0; i < 16 && !find(sent, s); i++) await page.waitForTimeout(250);
    }
    const id = (await wait(sent, s, 5))[1];
    await wait(new RegExp(`бой Q16: свиток ${id} — «Веду сам»`), s, 20);
    await page.waitForTimeout(800);
    await click(312 + 212 + 70, 220 + 250 + 18, 600); // «Наблюдать»
    await page.mouse.move(980, 500);
    const rout = await wait(new RegExp(`бой Q31: ${id}, (наш|чужой) отряд (\\d+) — бежит`), s, 120);
    await page.waitForTimeout(300);
    await shot('rout_01_flees');
    const done = await wait(new RegExp(`бой Q15: исход ${id} .*`), s, 600);
    await page.waitForTimeout(1500);
    await shot('rout_02_outcome');
    const all = logs.slice(s).filter((l) => l.includes(`бой Q31: ${id}`));
    console.log(all.map((l) => l.replace(/^\w+: /, '')).join('\n'));
    console.log(done[0]);
    // бежавший остаётся в бою: между «бежит» и «снова в строю» / «выбыл» (сдался, перебит) проходят раунды. Пока
    // отряд бьют врукопашную, он каждый раз отвечает, поэтому «снова в строю» в свалке — редкость
    const runs = new Map();
    let longest = 0;
    let back = 0;
    for (const l of all) {
      const [, i, what, t] = l.match(/отряд (\d+) — (.*) на (\d+)-й с/);
      if (what === 'бежит') runs.set(i, +t);
      else longest = Math.max(longest, +t - runs.get(i));
      back += what === 'снова в строю';
    }
    console.log(`первым бежал ${rout[1]} отряд ${rout[2]}; бежало ${runs.size}, вернулось ${back}, дольше всех — ${longest} с`);
    if (longest < 1) throw new Error('бежавшие уходят из боя сразу');
    const bad = logs.filter((l) => /pageerror|panicked|^error/.test(l));
    if (bad.length) throw new Error('ошибки в консоли:\n' + bad.slice(0, 10).join('\n'));
  } finally {
    if (process.env.LOGS) require('fs').writeFileSync(`${process.env.LOGS}/q31.log`, logs.join('\n'));
    await browser.close();
  }
  console.log('ok');
})().catch((e) => {
  console.error(e.message);
  process.exit(1);
});
