// Smoke королевской семьи (Q10) в headless Chromium → кадры docs/smoke/q10/: окно F5 с талантами короля
// (подсказка таланта), рождение двух принцев (весть), вход в возраст, корона наследника у младшего сына,
// старший сын на службе маршалом (значок службы и место на верхней панели), брак принцессы Алисы с
// иноземным королём (диалог, весть, супруг с гербом), смерть этого короля (Shift+R) → претензия Англии
// на его земли (свиток, подсказка ответа) → итог. Отладочные клавиши — docs/SIM-FAMILY.md.
// Запуск как у web/smoke.cjs (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   URL=http://127.0.0.1:8110/ node web/smoke_family.cjs docs/smoke/q10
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
  await page.goto(process.env.URL || 'http://127.0.0.1:8080/', { waitUntil: 'load' });
  const ready = () =>
    logs.some((l) => l.includes('стратегическая карта готова')) && logs.some((l) => l.includes('семья: семьи заведены'));
  for (let i = 0; i < 240 && !ready() && !logs.some((l) => /pageerror|panicked/.test(l)); i++) {
    await page.waitForTimeout(1000);
  }
  if (!ready()) throw new Error('игра не загрузилась:\n' + logs.join('\n'));
  await page.waitForTimeout(2500);

  // экран 1024×768 по центру окна 1280×900: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shot = (name) => page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });
  const click = async (x, y, wait = 700) => {
    await page.mouse.click(...at(x, y));
    await page.waitForTimeout(wait);
  };
  const hover = async (x, y, wait = 800) => {
    await page.mouse.move(...at(x, y));
    await page.waitForTimeout(wait);
  };
  const key = async (k, wait = 700) => {
    await page.keyboard.press(k);
    await page.waitForTimeout(wait);
  };
  // Shift держим дольше кадра: при низком FPS SwiftShader `press('Shift+KeyN')` отпускает его в том же кадре
  const debug = async (k, wait = 900) => {
    const n = logs.length;
    await page.keyboard.down('Shift');
    await page.waitForTimeout(150);
    await page.keyboard.press('Key' + k, { delay: 100 });
    await page.waitForTimeout(150);
    await page.keyboard.up('Shift');
    await page.waitForTimeout(wait);
    logs.slice(n).filter((l) => l.includes('семья (отладка)')).forEach((l) => console.log(l));
  };
  // окно «Династия» 849×640 по центру экрана; места детей и свиток — из royal_family.in2 / family.rs
  const W = { x: 87, y: 64 };
  const win = (x, y) => [W.x + x, W.y + y];
  const SONS = [[99, 349], [99, 437], [99, 522]];
  const GIRLS = [[472, 353], [472, 437], [472, 521]];
  const S = { x: 255, y: 150 }; // свиток 514×432
  const scroll = (x, y) => [S.x + x, S.y + y];
  const stop = process.env.STOP || '';

  // пауза ядра: время семьи стоит, действуют только щелчки и отладочные клавиши
  await key('p', 300);

  // 1. F5: король Ричард, королева, принцесса Алиса; пять талантов со звёздами, подсказка «Экономика»
  await key('F5', 1200);
  await hover(...win(240 + 30, 148 + 7));
  await shot('01_family_talents_tooltip');

  // 2. Shift+N ×2: два принца рождаются — весть свитком (одна на оба рождения)
  await debug('N');
  await debug('N');
  await hover(...scroll(400, 40), 600);
  await shot('02_births_notice');
  await key('Enter', 900);

  // 3. Shift+O: принцы входят в возраст (весть), у каждого — рыцарь в резерве двора
  await debug('O');
  await shot('03_grown_notice');
  await key('Enter', 900);
  if (stop === '3') return browser.close();

  // 4. корона наследника у младшего сына (по умолчанию трон берёт старший), подсказка короны
  const crown = (i) => win(SONS[i][0] - 40 + 28, SONS[i][1] + 28 + 8 + 17);
  await click(...crown(1), 900);
  await hover(...crown(1));
  await shot('04_heir_crown_younger_son');

  // 5. старший сын: значок «без дела» → меню профессий → маршал; на верхней панели — принц при дворе
  await click(...win(SONS[0][0] + 16, SONS[0][1] + 16), 800);
  await hover(...win(SONS[0][0] + 36 + 5 + 16, SONS[0][1] + 2 + 5 + 16));
  await shot('05_assign_menu');
  await click(...win(SONS[0][0] + 36 + 5 + 16, SONS[0][1] + 2 + 5 + 16), 900);
  await hover(...win(SONS[0][0] + 16, SONS[0][1] + 16));
  await shot('06_prince_serves_as_marshal');
  if (stop === '6') return browser.close();

  // 6. «Брак…» у Алисы → диалог брака (короли первыми) → предложить первому кандидату
  await click(...win(GIRLS[0][0] + 76 + 45, GIRLS[0][1] + 48 + 9), 1000);
  await hover(...scroll(Number(process.env.CAND_X || 360), Number(process.env.CAND_Y || 140)));
  await shot('07_marriage_dialog');
  if (stop === '7') return browser.close();
  await click(...scroll(Number(process.env.CAND_X || 360), Number(process.env.CAND_Y || 140)), 1200);
  await shot('08_married_notice');
  await key('Enter', 900);
  await hover(...win(GIRLS[0][0] + 76 + 60, GIRLS[0][1] + 55));
  await shot('09_window_spouse_shield');
  if (stop === '9') return browser.close();

  // 7. Shift+R: умирает король родственного дома (муж Алисы) → претензия Англии на его земли
  await debug('R', 1500);
  await shot('10_claim_dialog');
  const yes = scroll(COLX(), Number(process.env.YES_Y || 300));
  await hover(...yes);
  await shot('11_claim_answer_tooltip');
  if (stop === '11') return browser.close();
  await click(...yes, 1500);
  await shot('12_claim_result');
  await key('Enter', 900);
  await shot('13_window_after_claim');

  const errors = logs.filter((l) => /pageerror|panicked|error:/i.test(l));
  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  console.log(errors.length ? 'ошибки:\n' + errors.join('\n') : 'без ошибок в консоли');
  await browser.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});

function COLX() {
  return 248 + 80;
}
