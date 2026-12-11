# TimeHUD

**English** · [Русский](#русский)

A minimal, always-on-top desktop clock for Windows.

<p>
  <img src="assets/screenshots/card.png" alt="TimeHUD clock card" width="340">
  <img src="assets/screenshots/card-small.png" alt="TimeHUD scaled down" width="180">
</p>

## Features

- **Always on top** — frameless window with adjustable transparency, from subtle translucency to fully solid.
- **Freely resizable** — drag the clock anywhere on your screen and resize it from any edge or corner; the text scales smoothly with the window.
- **Custom appearance** — 12 built-in fonts (`Segoe UI Light` by default) plus custom text and accent colors.
- **Flexible time display** — customize the format using `strftime` (`%H:%M:%S` by default) or set a fixed UTC offset.
- **Built-in tools** — stopwatch and countdown timers right inside the Settings window.
- **Tray control** — left-click the tray icon to show or hide the clock, right-click to open the menu.
- **Accurate & convenient** — automatic network time sync, optional hourly chime, and launch at Windows startup.
- **Lightweight & localized** — available in 12 languages, with all settings stored in a single JSON file.

<img src="assets/screenshots/settings.png" alt="TimeHUD settings" width="300">

## Download

Grab the latest build from [GitHub Releases](https://github.com/nzeronfourme/timehud/releases) (Windows 10 or newer, x64):

- **Installer** — installs for the current user, no administrator rights required.
- **Portable** — unzip and run; all settings are saved next to the `.exe`.

## Build from source

Requires Rust (MSVC toolchain) and Visual Studio Build Tools:

```powershell
cargo build --release
```

To run tests and package both the portable `.zip` and the installer into `dist\`, run:

```powershell
.\scripts\build.ps1
```

---

<a id="русский"></a>

## Русский

Минималистичные часы поверх всех окон для Windows.

<p>
  <img src="assets/screenshots/card.png" alt="Карточка TimeHUD" width="340">
  <img src="assets/screenshots/card-small.png" alt="TimeHUD в маленьком размере" width="180">
</p>

### Возможности

- **Поверх всех окон** — окно без рамок с настраиваемой прозрачностью: от лёгкого полупрозрачного фона до полностью плотного.
- **Свободное масштабирование** — часы можно перетаскивать в любое место экрана и растягивать за любой край или угол, шрифт плавно подстраивается под размер окна.
- **Настройка внешнего вида** — 12 шрифтов (по умолчанию `Segoe UI Light`), а также выбор цвета текста и акцента.
- **Гибкий формат времени** — настройка через `strftime` (по умолчанию `%H:%M:%S`) и возможность задать фиксированное смещение UTC.
- **Секундомер и таймеры** — встроены прямо в окно настроек.
- **Управление из трея** — левый клик скрывает или показывает часы, правый открывает меню.
- **Точность и удобство** — автоматическая синхронизация времени по сети, звуковой сигнал каждый час и автозапуск вместе с Windows.
- **12 языков интерфейса** — все настройки хранятся в одном аккуратном JSON-файле.

<img src="assets/screenshots/settings.png" alt="Настройки TimeHUD" width="300">

### Скачать

Свежие сборки доступны в [GitHub Releases](https://github.com/nzeronfourme/timehud/releases) (Windows 10 и новее, x64):

- **Установщик** — ставится для текущего пользователя, права администратора не нужны.
- **Портативная версия** — достаточно распаковать и запустить; настройки сохраняются рядом с `.exe`.

### Сборка из исходников

Понадобятся Rust (MSVC) и Visual Studio Build Tools:

```powershell
cargo build --release
```

Чтобы прогнать тесты и сразу собрать портативный архив и установщик в папку `dist\`, запустите:

```powershell
.\scripts\build.ps1
```
