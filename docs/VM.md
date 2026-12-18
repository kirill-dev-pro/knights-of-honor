# VM: управление Windows VM 2 с Маака

Зачем: в госте запускается полная оригинальная игра (1.05.1532) для калибровки — экраны в
`screenshots/ingame/` и замеры открытых вопросов (см. `PLAN.md` §6). Этот документ — как
управлять VM из терминала Маака, без рук.

Проверено 2026-12-19 (задача Q1), VMPal Tools 0.79 в госте.

## Что за VM

| | |
|---|---|
| Имя / ID | `Windows VM 2` / `803B4847-5DB5-4C7A-A9C4-DA6951444437` (в командах хватает `803B`) |
| Система | Windows 11 Pro ARM64, ru-RU. Было 24H2 (26100.4349); при выключении 2026-12-19 встали обновления → **26H2, 10.0.26300.10251** |
| Hostname / пользователь | `WINDOWS-VM-2` / `kirill` (локальный админ), автовход — VMPal сам вводит пароль, который хранит |
| Ресурсы | 4 CPU, 8 GB RAM |
| Сеть | `10.0.2.15` — NAT с интернетом (адаптер `Ethernet`); **`192.168.128.3`** — локальная сеть Маака и VM (`Ethernet 2`), с Маака доступна напрямую |
| Общие папки | диск `Z:` в госте (WinFsp): `Z:\Downloads` = `~/Downloads` на Маке (rw), `Z:\Agent` = Agent-folder |
| Пакет VM | `~/Library/Application Support/VMPal/Virtual Machines/Windows VM 2.vmpal/` |

## Пути управления

Работают три, все проверены:

1. **CLI `vmpal`** — основной путь для скриптов и любого агента с shell.
2. **MCP-сервер VMPal** (`vmpal_*`) — те же возможности в виде инструментов агента.
3. **SSH** на `kirill@192.168.128.3` — по ключу Маака, если нужен обычный ssh/scp.

AppleScript/UI-автоматизация самого VMPal не нужна: всё, что делает окно VMPal, делает CLI/MCP.

### 1. CLI

CLI — это тот же бинарь VMPal в режиме `--cli`. В `PATH` его нет (симлинк ставится через sudo, руками):

```sh
# разово, по желанию (спросит пароль администратора Маака):
sudo ln -sf '/Applications/VMPal.app/Contents/Helpers/VMPalMachine.app/Contents/MacOS/VMPalMachine' /usr/local/bin/vmpal

# без установки — так написаны все команды ниже:
vmpal() { '/Applications/VMPal.app/Contents/Helpers/VMPalMachine.app/Contents/MacOS/VMPalMachine' --cli "$@"; }
VM='Windows VM 2'
```

Если VMPal не запущен, CLI поднимет его в фоне. Справка: `vmpal help`, `vmpal help exec`, `vmpal help cp`, `vmpal ui help`.

#### Состояние, запуск, остановка

```sh
vmpal list                         # все VM и их состояние
vmpal info "$VM" --json            # настройки, IP, снапшоты
vmpal status "$VM"                 # готов ли к командам, экран, кто держит ввод

vmpal start "$VM" --wait           # старт + ждать, пока можно выполнять команды (сам войдёт в Windows); ~80 с
vmpal start "$VM" --background --wait   # то же без окна VM на экране Маака
vmpal stop "$VM"                   # штатное выключение Windows, ждёт до off; ~80 с (дольше, если ставятся обновления)
vmpal restart "$VM" --wait         # перезагрузка Windows
vmpal suspend "$VM"                # сохранить сессию на диск
vmpal show "$VM"                   # вывести окно VM вперёд
```

`stop --force` и `restart --reset` — жёсткое выключение с потерей несохранённого; только если штатное не сработало.

#### Команда в госте

Оболочки нет: интерпретатор указывать явно. Вывод приходит потоком, код выхода — код команды.

```sh
vmpal exec "$VM" -- cmd.exe /c "hostname & ver"
vmpal exec "$VM" -- powershell.exe -NoProfile -Command '[Console]::OutputEncoding=[Text.Encoding]::UTF8; (Get-CimInstance Win32_OperatingSystem).Caption'
vmpal exec "$VM" --admin -- cmd.exe /c "net session >nul 2>&1 && echo elevated"   # повышенные права, без UAC-диалога
vmpal exec "$VM" -- 'C:\Program Files\7-Zip\7z.exe' i     # exe с пробелами в пути — как команда, без кавычек внутри
vmpal exec "$VM" --timeout 30m --cwd 'C:\koh' -- ...       # длинные задачи (по умолчанию 2 ч, максимум 24 ч)
```

Проверка Q1:

```
$ vmpal exec "$VM" -- cmd.exe /c "hostname & ver"
WINDOWS-VM-2
Microsoft Windows [Version 10.0.26300.10251]
```

#### Файлы туда и обратно

```sh
vmpal cp ./file.bin  "$VM:C:\koh\file.bin"      # Мак → гость
vmpal cp ./somedir   "$VM:C:\koh"               # папка целиком (как cp -R): окажется в C:\koh\somedir
vmpal cp "$VM:C:\koh\out.txt" ./                # гость → Мак
vmpal cp "$VM:Documents\x.txt" ./               # относительный путь — от C:\Users\kirill
vmpal send-files "$VM" ./a.png ./b.png          # на рабочий стол пользователя в госте
```

Бинарные файлы — только через `cp` (вывод `exec` читается как UTF-8 и бьёт байты).
Ещё один путь — общая папка: всё, что гость пишет в `Z:\Downloads\…`, сразу лежит в `~/Downloads/…` на Маке, и наоборот.
Для больших файлов (дистрибутив игры) это удобнее всего: положить в `~/Downloads`, в госте взять из `Z:\Downloads`.

#### Экран

```sh
vmpal ui "$VM" screenshot -o shot.jpg                 # JPEG 1280 px по ширине (гостевой экран сейчас 2040×1540)
vmpal ui "$VM" screenshot --png --max-width 2576 -o shot.png
vmpal ui "$VM" tree                                   # окна и элементы как текст (быстрее и точнее скриншота)
vmpal ui "$VM" click --text "OK"   |  key alt+F4  |  type "текст"
```

Для игровых скриншотов в `screenshots/ingame/` и одинаковых координат между запусками зафиксировать
размер дисплея: `vmpal set "$VM" --display 1024x768@1x` (ширина кратна 8; `--display window` — вернуть как было).
Ни разу не меняли — решать в Q23 под разрешение игры.

### 2. MCP

VMPal поставляет stdio MCP-сервер (`VMPalMachine --mcp`; в процессах ещё видны `--mcp-library`).
В T3 Code он уже подключён под именем **`vmpal`** — у агентов есть инструменты `mcp__vmpal__*`
по всем VM; отдельно регистрировать не пришлось. Рядом бывает сервер одной VM `vmpal-<ID>`
(сейчас подключён такой для macOS VM 1, не для Windows). Если надо подключить в другом клиенте:

```json
{ "command": "/Applications/VMPal.app/Contents/Helpers/VMPalMachine.app/Contents/MacOS/VMPalMachine", "args": ["--mcp"] }
```

Ключевые инструменты (аргумент `vm` = имя, ID или путь к `.vmpal`):

| Задача | Инструмент |
|---|---|
| список, IP, состояние | `vmpal_list_vms`, `vmpal_get_vm`, `vmpal_status` |
| старт / стоп / рестарт | `vmpal_start_vm` (`background`), `vmpal_stop_vm`, `vmpal_restart_vm`, `vmpal_suspend_vm` |
| команда | `vmpal_exec`, `vmpal_exec_admin` (ждут до 30 с, дальше — `jobId` → `vmpal_exec_result`) |
| файлы | `vmpal_send_files` (на рабочий стол), `vmpal_copy_out` (гость → Мак) |
| экран и ввод | `vmpal_tree`, `vmpal_act`, `vmpal_observe`, `vmpal_screenshot`, `vmpal_key`, `vmpal_mouse_*` |
| снапшоты | `vmpal_snapshots`, `vmpal_take_snapshot`, `vmpal_revert_snapshot` |
| справка по CLI | `vmpal_cli_help` |

Любой MCP-инструмент можно вызвать и из shell: `vmpal tool vmpal_get_vm '{"vm":"Windows VM 2"}'`.

### 3. SSH

В госте стоит OpenSSH Server (служба `sshd`, автозапуск). Правило брандмауэра `koh-sshd-vmlan`
пускает TCP 22 только из `192.168.128.0/24`. Ключ Маака `~/.ssh/id_rsa.pub` лежит в
`C:\ProgramData\ssh\administrators_authorized_keys` (для админов Windows читает ключи оттуда, а не из `~\.ssh`).

```sh
ssh kirill@192.168.128.3 'hostname && ver'          # shell по умолчанию — cmd.exe
ssh kirill@192.168.128.3 powershell -NoProfile -Command Get-Date
scp ./file kirill@192.168.128.3:C:/koh/file
scp kirill@192.168.128.3:C:/koh/file ./
```

Адрес `192.168.128.3` выдаёт VMPal; после пересоздания сети он может смениться — смотреть `vmpal info "$VM"` (`localAddress`).

## Что уже сделано в госте (Q1)

- **7-Zip 26.06 (arm64)** → `C:\Program Files\7-Zip\7z.exe`. Установщик: `C:\koh\7z2606-arm64.exe`
  (SHA-256 `036a00d4…0e625`, с 7-zip.org). Виден и в `winget list`.
- **DNS** адаптера `Ethernet` → `1.1.1.1, 8.8.8.8` (почему — см. грабли). Откат:
  `vmpal exec "$VM" --admin -- powershell.exe -Command 'Set-DnsClientServerAddress -InterfaceAlias Ethernet -ResetServerAddresses'`.
- **OpenSSH Server** + правило брандмауэра + ключ (см. выше).
- Рабочая папка `C:\koh`.
- Снапшотов нет, ревертов не было. Папки демо-версии (`KOH_EN_De…`) на рабочем столе гостя не трогались.

## Грабли

- **DNS в госте не резолвит через VMPal NAT.** Гость спрашивает `10.0.2.3`, тот передаёт DNS Маака,
  а на Маке стоит TUN-прокси с fake-ip DNS (`198.18.0.2`), который отвечает адресами `240.0.0.x` (класс E).
  `nslookup` их показывает, но системный резолвер Windows такие адреса отбрасывает → «Невозможно разрешить
  удаленное имя», winget `0x8a15000f`, Windows Update `0x80240438`. Лечится публичным DNS на адаптере `Ethernet`
  (сделано). Если прокси на Маке выключить — можно вернуть DNS по умолчанию.
- **`vmpal cp` не создаёт родительские папки** в госте: сначала `vmpal exec "$VM" -- cmd.exe /c "mkdir C:\koh\sub"`.
- **Кодировка.** Консоль гостя — OEM 866, кириллица в выводе превращается в мусор. В PowerShell первой строкой
  `[Console]::OutputEncoding=[Text.Encoding]::UTF8`, в cmd — `chcp 65001 >nul &`.
- **Код выхода PowerShell.** Ошибка командлета не делает код ненулевым: `exec` вернёт 0. Для скриптов —
  `$ErrorActionPreference='Stop'` в начале, а для нативных программ `; exit $LASTEXITCODE` в конце.
- **Кавычки в cmd.exe.** `cmd.exe /c "\"C:\Program Files\…\""` через exec ломается; exe с пробелами запускать
  прямо как команду (`vmpal exec "$VM" -- 'C:\Program Files\7-Zip\7z.exe' …`) или из PowerShell через `&`.
- **Обновления Windows.** После того как интернет заработал, первое выключение поставило накопленные
  обновления (сборка 26100 → 26300). Если версия Windows важна для замеров — фиксировать её в отчётах;
  при желании отложить обновления в настройках Windows Update.
- **Снапшоты и Agent-folder.** Снапшот откатывает диск VM, но не Agent-folder (`…/Windows VM 2.vmpal/Agent/`,
  в госте `Z:\Agent`, лимит 1 ГБ — только заметки, не данные). Туда VMPal сам пишет `timeline.md`
  (снапшоты/реверты/рестарты) и `message.md` (записка следующему агенту перед ревертом). Наш журнал подготовки
  гостя — `Agent/notes.md`. Перед установкой игры (Q23) стоит снять снапшот: `vmpal snapshot "$VM" clean-before-koh`.
  Revert и удаление снапшотов — только по решению пользователя.
- **Первая загрузка.** `start --wait` сам входит в Windows сохранённым паролем; общий диск `Z:` появляется,
  когда VMPal Tools и WinFsp готовы (`vmpal status` → `sharedFoldersDrive.state: ready`).
- **Ввод.** Один клиент держит ввод (мышь/клавиатуру) за раз; захват отпускается через 60 с без ввода или
  `vmpal ui "$VM" release`. `exec` и `cp` от этого не зависят.
- **DRM.** Демо-версия в этой VM падала (SecuROM не переживает виртуализацию) — ожидаемо. Полная версия 1.05
  DRM-free; ставить её — задача Q23.
