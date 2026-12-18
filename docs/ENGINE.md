# Движок ремейка: тулчейн, сборка, ассеты

Ремейк Knights of Honor — Rust-крейт `koh` в корне репозитория (`src/`), собирается в `wasm32-unknown-unknown`
и запускается в браузере; оболочка — `web/`. Веха M0 (задача Q0): просмотрщик карты Европы с рамкой HUD.

## Тулчейн (проверено 2026-12-19, macOS arm64)

| Что | Версия | Откуда |
|---|---|---|
| rustc / cargo | 1.100.0 (stable, 2026-11-09) | `rustup` (`~/.cargo/bin`); MSRV крейта `rust-version = "1.97"` — столько требует Bevy 0.20 |
| таргет | `wasm32-unknown-unknown` | `rustup target add wasm32-unknown-unknown` |
| Bevy | **0.20.1** (2026-10-28, последний стабильный; 0.19.1 — август 2026) | crates.io, запиннен `=0.20.1` |
| trunk | 0.22.2 | `brew install trunk` |
| wasm-bindgen | 0.2.130 | trunk скачивает сам под версию из `Cargo.lock` в `~/Library/Caches/dev.trunkrs.trunk/` |
| wasm-opt (binaryen) | version_131 | trunk скачивает сам, только для релиза |
| Python 3 + Pillow | любой 3.9+ | только для `web/prepare_assets.py` (пересборка ассетов) |

Фичи Bevy: `default-features = false, features = ["2d", "web"]`.
`2d` — это `default_app` + `default_platform` (winit, `webgl2`, шрифт по умолчанию, multi-threaded) + спрайты/текст/камера/гизмо + PNG.
Без `3d`, `ui`, `audio` (добавятся по мере надобности: `ui` — окна интерфейса, `audio` — M7).
`web` — web-time/wasm-bindgen для `bevy_platform`. **Фича `bmp` выключена намеренно**: расширение `.bmp` занимает наш
загрузчик сырых байт (`src/game/assets.rs`) — декодеру политкарты нужны индексы палитры, а штатный загрузчик картинок развернул бы их в RGB.
Рендер-бэкенд на вебе — WebGL2 (`webgl2` из `default_platform`); WebGPU не нужен.

Профили (`Cargo.toml`): dev — свой код `opt-level = 1`, зависимости `opt-level = 3` без debuginfo; release — `opt-level = "s"`,
thin LTO, `codegen-units = 1`, `strip = true` (иначе в wasm остаётся секция имён на ~33 МБ).

## Команды

```sh
./dev.sh            # trunk serve → http://localhost:8080 (пересборка при изменениях src/, web/)
./dev.sh build      # релиз: trunk build --release → web/dist/ (статика, раздаётся любым сервером)
./dev.sh test       # cargo test — headless, без окна и GPU
./dev.sh native     # cargo run — нативное окно (macOS), ассеты из web/assets/
```

`dev.sh` проверяет cargo и trunk, ставит таргет wasm32 при отсутствии, проверяет наличие ассетов в `web/assets/` и запускает trunk.
Конфиг trunk — `Trunk.toml` (target `web/index.html`, dist `web/dist`, порт 8080, `[watch]` на `src/`, `Cargo.toml`, `web/`).
Без dev.sh: `trunk serve` / `trunk build --release` из корня.

Время и размеры (M-серия, 10 ядер): первая сборка Bevy ~2,5 мин (нативно и wasm — по отдельности), инкрементальная — секунды.
Dev-wasm ~98 МБ (45 МБ код без оптимизации своего крейта + 45 МБ секция имён — ради читаемых паник), локально грузится нормально.
Релиз: 21 МБ wasm (6,6 МБ gzip) + 5 МБ ассетов.

wasm-opt в релизе: `data-wasm-opt="z"` в `web/index.html` и явный список фич wasm, которые rustc включает для
`wasm32-unknown-unknown` по умолчанию (`--enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext
--enable-mutable-globals --enable-reference-types --enable-multivalue`); без него wasm-opt падает на `memory.copy`.

### Проверка

* `cargo test` — 17 тестов: декодер BMP на синтетике, **4 теста на настоящей политкарте** (`src/data/real_data_tests.rs`:
  ровно провинции 1…168 + море; замок каждой из 168 провинций из `realms.ini` попадает в свою провинцию; пиксели провинций лежат
  в их `bounds`; известные точки), letterbox, камера карты, подсветка.
* `cargo clippy --all-targets` — без предупреждений; `cargo fmt`.
* Smoke в браузере: `./dev.sh` → `curl -s localhost:8080/` (200) и `curl localhost:8080/assets/maps/realms.bmp` (200, 1 960 748 байт).
  Скриншоты headless — `web/smoke.cjs` (любой установленный `playwright-core` + Chromium, WebGL через SwiftShader; путь к ним — переменные
  `PWCORE`, `CHROME`, `URL`). Ждёт строку `политкарта 1400×1400` в консоли, делает старт/зум/перетаскивание+hover.

## Архитектура кода (M0)

```
src/
├── main.rs              koh::run()
├── lib.rs               App: DefaultPlugins (окно → canvas #koh-canvas, ассеты) + KohPlugin
├── data/                чистые функции, без Bevy
│   ├── politmap.rs      декодер realms.bmp: пиксель → id провинции
│   ├── provinces.rs     таблица провинций (provinces.json)
│   └── real_data_tests.rs  тесты на настоящих данных
├── view/                чистая геометрия
│   ├── letterbox.rs     экран 1024×768 → окно: целый масштаб + поля
│   ├── map_view.rs      камера карты: центр/зум, клампы, зум к курсору
│   └── highlight.rs     подсветка провинции в RGBA-оверлее
└── game/                Bevy: системы и ресурсы
    ├── assets.rs        загрузчик сырых байт (.bmp, .json)
    ├── screen.rs        Camera2d, ScalingMode::Fixed 1024×768, вьюпорт под letterbox
    ├── map.rs           спрайт карты, пан/зум, hover
    └── hud.rs           рамка, миникарта, подписи, маска непрозрачности HUD
```

**Экран.** Одна `Camera2d` с проекцией ровно 1024×768 единиц; вьюпорт камеры — прямоугольник 1024k×768k физических пикселей по центру
канваса, k — наибольшее целое, при котором экран влезает (окно меньше 1024×768 — дробное уменьшение). Поля — `ClearColor` (сланец `#1c1d1a`).
Мировые координаты: начало в центре экрана, y вверх; расчёты интерфейса — в «виртуальных» пикселях 1024×768 с y вниз, как в `Defs/Screens/*.in2`.

**Карта.** Спрайт 1400×1400 (`politmap_base.png`) + дочерний RGBA-оверлей того же размера. Камера карты — не камера Bevy, а `MapView`
(центр в пикселях карты, зум): система переносит её в Transform спрайта. Зум 0,55…4× колесом (×1,25 за щелчок, к курсору), `+`/`-`,
пан любой кнопкой мыши и стрелками/WASD; карта не уезжает за край. HUD — сверху; где HUD непрозрачен (маска по альфе `hud_frame.png`),
мышь карте не достаётся.

**Hover.** Курсор → виртуальный экран → пиксель карты → `PoliticalMap::province_at` → id → имя из `provinces.json`. При смене провинции
старая стирается и новая рисуется в оверлее (только в её рамке), текстура перезаливается целиком (7,8 МБ) — для M0 достаточно.

## Политкарта: формат `realms.bmp`

BMP 1400×1400, 8 бит, сверху вниз, 173 записи палитры. **Номер провинции — синий байт записи палитры, а не сам индекс**
(индекс 129 → Granada, id 1). 0 — море. Индексы 63 и 65 (тоже id 32 Epirus и 41 Corsica) рисуют по одному «шальному» пикселю
вдали от провинции — артефакт данных; ещё по одному такому пикселю у Samogita (22) и Saxony (42). Тест это фиксирует.

Системы координат данных:

| Что | Размер | Пересчёт |
|---|---|---|
| мир (`map.ini`, `sizepels`) | 28 672 px | — |
| сетка `realms.ini` (`bounds`, `castle_pt`) | 1792 клетки | 16 px мира на клетку |
| политкарта (`realms.bmp`, `base.bmp`) | 1400 px | px = клетка × 1400/1792 = мир / 20,48 |
| `wcenters.dat` | 168 × (u32 x, u32 y) | центры провинций в пикселях политкарты, по id (центр Крыма — в море) |
| `textures.dt` / `terrain.dt` | 1848² (×1 / ×4 байта) | не расшифрованы |

## Ассеты

Курируемая копия лежит в `web/assets/` **и коммитится** (≈5 МБ), чтобы чистый клон запускался без `extracted/` и `art/`
(репозиторий личный, без удалённого remote). Trunk копирует `web/assets` → `web/dist/assets`; Bevy AssetServer грузит по URL `assets/...`
(на нативе — из `web/assets/`). `.meta`-файлы не запрашиваются (`AssetMetaCheck::Never`).

| Файл | Откуда |
|---|---|
| `maps/politmap_base.png` | `Maps/Europe/politmap/base.bmp` (16-бит → PNG; берётся готовый `art/maps/europe_politmap_base.png`) |
| `maps/realms.bmp` | `Maps/Europe/politmap/realms.bmp` байт в байт |
| `maps/minimap_mini.png` | `Maps/Europe/minimap/mini.bmp` 225×123 — ровно окно миникарты в рамке |
| `ui/hud_frame.png` | композит `Defs/Screens/PlayWnd/{top_toolbar,main_world,square_minimap}.in2` на прозрачном фоне (компоновщик `tools/koh_screens.py`) |
| `data/provinces.json` | `Maps/Europe/map/realms.ini` (id, имя, bounds, castle_pt, surface) + display_name из `docs/data/json/kingdoms_provinces.json` |

Пересборка: `python3 web/prepare_assets.py` (нужны `extracted/demo/`, `art/` желательно, Pillow). `--check` — только проверить наличие.
**Как добавить ассет:** дописать шаг в `web/prepare_assets.py` (источник — `extracted/`, `art/` или `docs/data/json/`, без ручных правок
файлов), путь — в `OUTPUTS` и в проверку `dev.sh`, грузить в коде через `AssetServer::load("подпапка/файл")`.
PNG/JSON — как есть; бинарные форматы игры (`.bmp` с палитрой-данными, позже `.dt`, `.rle`) — через `RawBytes` и чистый декодер в `src/data/`
с тестом на настоящем файле. Картинки интерфейса, которые масштабируются только целым множителем, грузить с `ImageSampler::nearest()`.
Полная версия RUS 1.05 (`extracted/full/`, Q2): `politmap/realms.bmp` и `base.bmp` совпадают с демо байт в байт (md5),
имена и `castle_pt` в `realms.ini` — тоже, так что ассеты карты от неё не зависят. Остальные ассеты при переходе брать из `extracted/full/`.

## Шрифты: решение

**Основной путь — оригинальные растровые шрифты `.bft` → атлас глифов на этапе сборки ассетов** (реализация — Q25, M7, но формат готов):
декодер уже есть (`tools/koh_bft.py`, формат в `art/README.md`), `tools/render_art.py` пишет атласы `art/png/Fonts/*.bft.png` + метрики
`fonts.json` для всех 57 шрифтов демо (Latin-1 + кириллица). В ремейке: `prepare_assets.py` кладёт атлас + JSON (ABC-ширины, ascent/descent,
диапазоны символов) в `web/assets/fonts/`, а свой компонент `BitmapText` раскладывает строку спрайтами из `TextureAtlas`
(Bevy-текст поддерживает только TTF/OTF). Логические имена (`tooltips`, `knights_title`, …) — из `Fonts/fonts.in2`. Так сохраняется
вид оригинала пиксель в пиксель на базе 1024×768, а целочисленное масштабирование не размывает глифы.

Почему не TTF-эквиваленты: оригинальные гарнитуры (Monotype Corsiva, Old English, Black Chancery, Celtic Garamond, Morpheus) несвободные,
а замены другой метрики сломают раскладку окон из `Defs/Screens`. TTF остаётся запасным вариантом для того, чего в `.bft` нет
(длинные тексты справки, символы вне диапазонов) — свободный шрифт с кириллицей (OFL), подобрать на Q25.

**Сейчас (M0):** встроенный шрифт Bevy (`default_font`, FiraMono) — только латиница, поэтому подписи в игре пока на английском.
До Q25 русские строки в игре не выводить (или добавить OFL-TTF с кириллицей).

## Что дальше (M1)

* **Стратегическая карта 28 672 px.** Растр мира целиком — 822 Мпикс (3,3 ГБ RGBA), предрендер тайлов во всю детализацию нереален для веба.
  План: расшифровать сетки `Maps/Europe/map/*.dt` (`textures.dt` 1848² — id текстуры на клетку ≈15,5 px мира, `terrain.dt` 1848²×4 —
  высоты/типы, `wtrees`/`wroads`/`wrivers`/`wshores`) и рисовать рельеф шейдером, как движок оригинала: индексная текстура клеток +
  массив текстур земли (`Images/Terrain`, 320×190…640×360) с бленд-масками, поверх — спрайты деревьев/городов/дорог с куллингом по видимой
  области (чанки ~1024 px мира). Политкарта 1400 px остаётся для political view и как LOD при сильном отдалении.
  Если `.dt` не поддадутся быстро — промежуточный вариант: тайловая пирамида из `base.bmp` + оверлеи, ×4 к нынешнему разрешению.
* **Подсветка и владельцы без перезаливки текстуры:** `realms.bmp` как R8-текстура id + маленькая таблица (id → цвет владельца из
  `colorization.ini`, штриховка вассалов `shtrih.bmp`, выделение) в `Material2d`-шейдере — смена владельца/hover = обновление 256×1 текстуры.
* Слой окон из `Defs/Screens/*.in2` (абсолютные прямоугольники 1024×768) поверх той же камеры; кнопки HUD.
* Миникарта: `mini.bmp` 225×123 не квадратна — выяснить, какую часть мира она покрывает, и рисовать на ней рамку видимой области.
