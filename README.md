# Knights of Honor — разбор

Разбор Knights of Honor (2004, Black Sea Studios; в России — «Knights of Honor. Рыцари чести», «Новый Диск», 21.10.2004) до последнего винтика: история, визуал, все механики, данные и файлы игры.

**Начинать с отчёта:** [reports/Разбор Knights of Honor.md](reports/Разбор%20Knights%20of%20Honor.md).

## Ремейк в браузере (Rust + Bevy → WebAssembly)

План и вехи — [PLAN.md](PLAN.md), очередь задач — [QUEUE.md](QUEUE.md), сборка и тулчейн — [docs/ENGINE.md](docs/ENGINE.md).
Сейчас (M0): карта Европы с рамкой HUD оригинала, перетаскивание и зум, номер и имя провинции под курсором.

```sh
brew install trunk                       # один раз; Rust — через rustup
./dev.sh                                 # http://localhost:8080
./dev.sh test                            # cargo test (headless, на настоящих данных карты)
./dev.sh build                           # релиз в web/dist/
python3 web/prepare_assets.py            # пересобрать web/assets/ из extracted/demo/ и art/ (нужен Pillow)
```

Код — `src/` (крейт `koh`), оболочка и ассеты — `web/`. Ассеты в `web/assets/` закоммичены, так что `extracted/` и `art/` для запуска не нужны.

## Что где лежит

| Папка | Что внутри |
|---|---|
| `reports/` | Итоговый отчёт (23 раздела). Таблицы зданий, юнитов, товаров, навыков, шпионских миссий, ссылки на скриншоты. |
| `research_notes/Разбор Knights of Honor/` | Сырые заметки пяти веб-исследований: история и локализация, экономика, рыцари и дипломатия, война, визуал и техника. |
| `docs/data/` | Разбор настоящих файлов данных игры: `mechanics_from_data.md` (числа со ссылками на файл и ключ, раздел «гайды против данных»), `README.md` (карта дефов, синтаксис), `json/` (13 таблиц). |
| `docs/sources/` | Официальный мануал (84 стр., PDF и текст), GameFAQs FAQ, гайды «Игромании» и gry-online.pl, таблицы юнитов Castellon. |
| `docs/RUNNING_ON_MAC.md` | Что пробовали для запуска на Apple Silicon и почему демо не идёт. |
| `screenshots/web/` | 124 скриншота из сети: MobyGames, Worthplaying 2004, мануал Steam, Steam, GOG, ru-wiki, StopGame. Описание каждого — в `INDEX.md`. |
| `screenshots/ingame/` | Пусто: сюда пойдут наши снимки, когда запустим полную версию. |
| `art/` | Вся графика демо в PNG (`png/`), 49 листов-галерей (`sheets/`), 164 окна интерфейса и композиты экранов 1024×768 (`screens/`), карта Европы (`maps/`), заставки в mp4 (`movies/`). Формат спрайтов описан в `README.md`. |
| `extracted/demo/` | Распакованные `.pak` демо-версии, 470 МБ: `Defs` (текстовые конфиги), `Texts`, `Images`, `Maps`, `Sounds`, `Voice`, `Movies`, `Fonts`, `Scripts`, `Tutorial`. |
| `tools/` | Инструменты, перечислены ниже. |
| `src/`, `web/` | Ремейк: Rust-крейт и веб-оболочка (`index.html`, `assets/`, `prepare_assets.py`). Сборка — `docs/ENGINE.md`. |
| `runtime/` | Wine Staging 11.23 для macOS, Wine-префикс, архив демо, `run-demo.sh`. В Git не класть: 1,8 ГБ. |

## Инструменты

```sh
# распаковать .pak (формат KAPB)
python3 -I tools/kapb_unpack.py <file.pak> <out-dir> [--list]

# дефы -> JSON
python3 -I tools/defs_to_json.py extracted/demo

# графика -> PNG, галереи, окна интерфейса (нужны Pillow и numpy)
python3 -m venv venv && venv/bin/pip install Pillow numpy
venv/bin/python -I tools/render_art.py extracted/demo art

# заплатка для Rosetta 2: исполняет x86-инструкции с «мусорными» префиксами REP/REPNE
cd tools/rosettafix && zig cc -target x86-windows-gnu -O2 -shared -o rosettafix.dll rosettafix.c
python3 -I tools/add_import.py game.exe game_mac.exe rosettafix.dll RosettaFixDummy
```

## Статус

- **Демо-версия не запускается** ни в Wine на Маке, ни в виртуальной машине Windows 11 ARM (VMPal): её защита от копирования ломается под эмуляцией. Подробности в `docs/RUNNING_ON_MAC.md`.
- **Полная версия ещё не проверена.** Без DRM она продаётся на GOG ($9.99, сборка 2023 года под Windows 10/11) и в Steam (app 25830). Когда она появится, её можно ставить в ВМ «Windows VM 2» (VMPal) или в Wine-префикс `runtime/prefix` и снимать все экраны в `screenshots/ingame/`.
- Всё, что в демо отличается от релиза, вынесено в таблицу открытых вопросов в конце отчёта: в демо стоят значения до патча 1.05 и 53 портрета вместо ~2000.
