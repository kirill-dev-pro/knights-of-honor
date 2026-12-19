// Smoke атмосферы (Q26) в headless Chromium → кадры docs/smoke/q26/.
//
// Страница 0 (`?nomovies`): заставка `main preview`, пока грузится wasm.
// Страница 1 (`?movies` — ролики и под автоматизацией): логотип Sunflowers → пробел → EA → пробел → интро
// (кадр через 16 с: начало — затемнение) → Esc — все ролики пропущены → главное меню → «Настройки»: переключатель «Дальний туман» щёлкается (кружок гаснет и загорается).
// Страница 2 (`?play` — быстрый старт за Англию): стратегическая карта (ясно, дальний туман по верху) →
// Shift+W дождь → снег → туман → ясно → вода крупно: побережье, пена прибоя и блик солнца.
// Запуск как у web/smoke.cjs (PWCORE, CHROME, URL; SMOKE_LOGS=1 — консоль):
//
//   python3 web/serve.py 8120 web/dist &
//   URL=http://127.0.0.1:8120/ node web/smoke_q26.cjs docs/smoke/q26
const { chromium } = require(process.env.PWCORE || 'playwright-core');

(async () => {
  const out = process.argv[2] || '.';
  const base = (process.env.URL || 'http://127.0.0.1:8120/').replace(/\/?$/, '/');
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || undefined,
    args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist',
      '--autoplay-policy=no-user-gesture-required'],
  });
  const logs = [];
  const open = async (query, waitUntil = 'load') => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 });
    page.on('console', (m) => logs.push(m.type() + ': ' + m.text()));
    page.on('pageerror', (e) => logs.push('pageerror: ' + e.message));
    await page.goto(base + query, { waitUntil });
    return page;
  };
  const has = (s, from = 0) => logs.slice(from).some((l) => l.includes(s));
  const waitLog = async (page, s, from = 0, secs = 240) => {
    for (let i = 0; i < secs * 4; i++) {
      if (has(s, from)) return;
      if (logs.some((l) => /pageerror|panicked/.test(l))) break;
      await page.waitForTimeout(250);
    }
    throw new Error(`нет «${s}» в консоли:\n` + logs.join('\n'));
  };
  // экран 1024×768 по центру окна 1280×900: смещение (128, 66)
  const off = { x: 128, y: 66 };
  const at = (x, y) => [off.x + x, off.y + y];
  const shotOf = (page) => (name) =>
    page.screenshot({ path: `${out}/${name}.png`, clip: { x: off.x, y: off.y, width: 1024, height: 768 } });

  // ---------------------------------------------------------------- 0. заставка, пока грузится wasm
  // по `domcontentloaded`: `load` ждёт предзагрузку wasm, к нему игра уже почти готова
  let page = await open('?nomovies', 'domcontentloaded');
  await page.waitForFunction(() => {
    const img = new Image();
    img.src = 'assets/ui/front/title.jpg';
    return img.complete;
  });
  if (await page.evaluate(() => !document.documentElement.hasAttribute('data-koh-ready')))
    await shotOf(page)('04_title_loading');
  await page.close();

  // ---------------------------------------------------------------- 1. ролики, меню, настройки
  page = await open('?movies');
  let shot = shotOf(page);
  await waitLog(page, 'q26: ролик sf');
  await page.waitForTimeout(2500);
  await shot('01_logo_sunflowers');
  let b = logs.length;
  await page.keyboard.press('Space');
  await waitLog(page, 'q26: ролик ea', b);
  await page.waitForTimeout(2500);
  await shot('02_logo_ea');
  b = logs.length;
  await page.keyboard.press('Space');
  await waitLog(page, 'q26: ролик intro', b);
  await page.waitForTimeout(16000); // первые секунды интро — затемнение
  await shot('03_intro');
  b = logs.length;
  await page.keyboard.press('Escape');
  await waitLog(page, 'q26: ролики закончились', b);
  await waitLog(page, 'q26: игра готова');
  await page.waitForTimeout(3000);
  await shot('05_main_menu');
  // «Настройки» — четвёртый пункт меню (x ≈ 890, y = 271 + 3 × 42)
  await page.mouse.click(...at(890, 397));
  await page.waitForTimeout(1200);
  b = logs.length;
  // «Дальний туман» — prefs.in2 46,286 от окна 173,149
  await page.mouse.click(...at(230, 446));
  await waitLog(page, 'q26: настройка distant_fog = false', b);
  await page.waitForTimeout(500);
  await shot('06_prefs_distant_fog_off');
  b = logs.length;
  await page.mouse.click(...at(230, 446));
  await waitLog(page, 'q26: настройка distant_fog = true', b);
  await page.close();

  // ---------------------------------------------------------------- 2. карта: погода и вода
  page = await open('?play');
  shot = shotOf(page);
  await waitLog(page, 'стратегическая карта готова');
  await waitLog(page, 'карта партии');
  await waitLog(page, 'атмосфера: частиц');
  await page.waitForTimeout(3000);
  await page.keyboard.press('p'); // пауза: эпоха погоды не сменится посреди кадров
  await page.waitForTimeout(400);
  await shot('07_map_clear_distant_fog');

  // Shift держим отдельно и с зазорами (как в smoke_q18: на медленных кадрах SwiftShader)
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
  const shiftWait = async (k, s, tries = 3) => {
    const from = logs.length;
    for (let i = 0; i < tries; i++) {
      await pressShift(k);
      for (let j = 0; j < 16; j++) {
        if (has(s, from)) return;
        await page.waitForTimeout(250);
      }
    }
    throw new Error(`нет «${s}» в консоли после ${tries} нажатий`);
  };
  const cycleTo = async (ru) => {
    for (let i = 0; i < 4; i++) {
      const from = logs.length;
      await shiftWait('KeyW', 'q26: Погода:');
      if (logs.slice(from).some((l) => l.includes(`q26: Погода: ${ru}`))) return;
    }
    throw new Error(`погода «${ru}» не наступила`);
  };
  await cycleTo('дождь');
  await page.waitForTimeout(2500); // пасмурность догоняет погоду
  await shot('08_rain');
  await cycleTo('снег');
  await page.waitForTimeout(2500);
  await shot('09_snow');
  await cycleTo('туман');
  await page.waitForTimeout(2500);
  await shot('10_fog');
  await cycleTo('ясно');
  await page.waitForTimeout(2500);

  // вода крупно: от Бордо на запад к Бискайскому заливу — перетаскиванием карты вправо
  const drag = async (x0, y0, x1, y1) => {
    await page.mouse.move(...at(x0, y0));
    await page.mouse.down();
    for (let i = 1; i <= 12; i++) {
      await page.mouse.move(...at(x0 + ((x1 - x0) * i) / 12, y0 + ((y1 - y0) * i) / 12));
      await page.waitForTimeout(60);
    }
    await page.mouse.up();
    await page.waitForTimeout(600);
  };
  await drag(150, 420, 750, 300);
  await page.waitForTimeout(800);
  await shot('11_coast_waves');
  await page.keyboard.press('Equal');
  await page.waitForTimeout(600);
  await page.keyboard.press('Equal');
  await page.waitForTimeout(1500);
  await shot('12_water_closeup');

  if (process.env.SMOKE_LOGS) console.log(logs.join('\n'));
  const errors = logs.filter((l) => /pageerror|panicked|ERROR/.test(l));
  await browser.close();
  if (errors.length) {
    console.error(errors.join('\n'));
    process.exit(1);
  }
  console.log('smoke q26: ок,', out);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
