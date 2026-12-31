<p align="center"><img src="design/icons/monogram/groovefold.svg" width="92" alt=""></p>

<h1 align="center">Groovefold Desktop</h1>

<p align="center">Твоя музыкальная библиотека Navidrome в нативном приложении на Rust и GPUI.</p>

<p align="center">
  <a href="https://github.com/p0lymatic/GroovefoldDesktop/actions/workflows/release.yml"><img alt="Сборка Linux" src="https://github.com/p0lymatic/GroovefoldDesktop/actions/workflows/release.yml/badge.svg"></a>
  <a href="https://github.com/p0lymatic/GroovefoldDesktop/releases"><img alt="Релизы GitHub" src="https://img.shields.io/github/v/release/p0lymatic/GroovefoldDesktop?label=release"></a>
  <a href="https://www.rust-lang.org/"><img alt="Rust" src="https://img.shields.io/badge/Rust-GPUI-CE422B"></a>
  <a href="LICENSE"><img alt="Лицензия MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
</p>

<p align="center">
  <a href="#установка">Установка</a> ·
  <a href="#оформление">Оформление</a> ·
  <a href="https://github.com/p0lymatic/groovefold">Веб-плеер</a>
</p>

![Главная в тёмной раскладке Apple Music](design/preview/apple.png)

[Spotify](design/preview/spotify.png) · [Orbit](design/preview/orbit.png) · На снимках тестовая медиатека с вымышленными релизами.

Ищи по своей коллекции, собирай очередь и управляй музыкой с клавиатуры или через системный плеер. Раскладку и цвета можно менять независимо. По умолчанию открывается тёмная раскладка Apple Music.

## Установка

Пакеты для Linux x86_64 публикуются в [GitHub Releases](https://github.com/p0lymatic/GroovefoldDesktop/releases).

| Пакет | Как установить или запустить |
| --- | --- |
| `.deb` (Ubuntu 24.04) | `sudo apt install ./groovefold-desktop_ВЕРСИЯ_amd64.deb` |
| `.AppImage` (glibc 2.39+) | `chmod +x Groovefold-ВЕРСИЯ-x86_64.AppImage`, затем запустить файл |
| `.pkg.tar.zst` (Arch Linux) | `sudo pacman -U ./groovefold-ВЕРСИЯ-1-x86_64.pkg.tar.zst` |

Для GPUI нужен рабочий графический драйвер с Vulkan. Если AppImage не может подключить FUSE, запусти файл с параметром `--appimage-extract-and-run`.

### Сборка из исходников

На Arch Linux можно собрать и установить пакет прямо из клона репозитория. Понадобятся `git` и `base-devel`. Команда `makepkg -si` установит зависимости через pacman, соберёт клиент и добавит Groovefold в меню приложений.

```sh
git clone https://github.com/p0lymatic/GroovefoldDesktop.git
cd GroovefoldDesktop
makepkg -si
```

### Сборка через Cargo

На Arch Linux установи актуальный Rust с поддержкой edition 2024 и зависимости сборки.

```sh
sudo pacman -S --needed base-devel clang cmake pkgconf mpv curl openssl glib2 fontconfig libxcb libxkbcommon-x11 wayland vulkan-icd-loader
cargo build --release --locked
./target/release/groovefold-desktop
```

Команда `make install PREFIX="$HOME/.local"` устанавливает программу и ярлык в пользовательский каталог. Для запуска через меню нужен `~/.local/bin` в PATH графического сеанса. Старый клиент GTK4 доступен через `cargo run --features gtk --bin groovefold-gtk`.

Основной клиент проверен на Linux Wayland. GPUI поддерживает macOS и Windows, но для Groovefold на них ещё предстоит собрать и проверить приложение с libmpv и оформить платформенные пакеты.


## Вход

Вставьте адрес вида `https://music.example.org/listen/` для Groovefold или `https://music.example.org/` для Navidrome. Если на одном домене размещены оба сервиса, выберите нужный способ явно. В режиме Groovefold клиент также проверяет префикс `/listen/` при вводе корневого адреса. При входе проверяется сессия через `api/me`. Не включайте пароль в URL. Используйте HTTPS, кроме локального тестирования.

Переменная `GROOVEFOLD_URL` подставляет адрес в форму. Клиент запоминает адрес и логин. Пароль, cookie и токены сессии остаются в памяти процесса. При новом запуске нужно войти заново.

## Оформление

Откройте настройки в заголовке. Раскладка меняет размещение элементов, палитра задаёт цвета. Пока палитра не выбрана вручную, каждая раскладка предлагает свои цвета.

- **Apple Music** размещает плеер и перемотку в заголовке окна.
- **Spotify** переносит плеер вниз, оставляя вверху навигацию и поиск.
- **Orbit** использует компактное меню, отдельную нижнюю панель и регулируемую прозрачность. Системная палитра следует светлому или тёмному режиму ОС. Вид размытия зависит от композитора.

Среди 15 палитр есть Catppuccin Mocha и Latte, Gruvbox, Nord, Tokyo Night и Dracula. В разделе «Своя палитра» задаются шесть цветов в формате `#RRGGBB`. Логотип в окне подстраивается под акцент. Установленный значок приложения остаётся фирменным. Настройки на Linux хранятся в `$XDG_CONFIG_HOME/groovefold-desktop/desktop.json` или `~/.config/groovefold-desktop/desktop.json`. Перед публикацией в dotfiles уберите адрес сервера и логин.

## Прослушивание и медиатека

- Выберите трек, чтобы слушать текущий список. Меню трека открывает сведения, рейтинг, добавление в очередь или плейлист. Кнопка информации на странице альбома или плейлиста открывает действия со ссылками и загрузками.
- Очередь можно переставлять, перемешивать и сохранять в плейлист. В настройках доступны синхронизация очереди, формат потока, ReplayGain и скробблинг. Синхронизация восстанавливает список и текущий трек без автозапуска.
- Поддерживаются радиостанции, тексты песен, избранное, просмотр папок и прослушивание вслед за другим пользователем. Папки строятся по путям треков. На большой библиотеке этот запрос может занять время.
- Доступ к управлению сервером зависит от прав. Файлы, редактирование тегов и Soulseek требуют настроенного сервера Groovefold. Загрузка через внешний сервис и подключение Last.fm открываются в браузере. Операции записи на реальном сервере и работа со всеми версиями серверных интеграций не проверены.
- Нажмите Ctrl+F для поиска, пробел для паузы, J или L для перемотки, Q для очереди, T для текста. Справка открывается через настройки или клавишей `?`. На Linux доступен MPRIS, например `playerctl -p groovefold play-pause`.

## Проверка и память

```sh
cargo fmt --check
cargo test --locked
```

Тесты включают локальный HTTP-сервер для входа через Groovefold, проверку маршрутов Navidrome, инициализацию libmpv, окраску логотипа и экспорт. Интеграционный тест `live_library` с отдельной учётной записью пропускается по умолчанию.

Загрузчик держит до четырёх одновременных запросов и 96 обложек. Для буфера демультиплексора libmpv заданы 4 МиБ вперёд и 1 МиБ назад. В одном прогоне релизной сборки на Linux Wayland 1280×720 с тестовыми данными из `/proc/PID/smaps_rollup` получено около 169 МиБ PSS и 240 МиБ RSS на главной, 186 МиБ PSS и 260 МиБ RSS при воспроизведении синтетического WAV с открытой очередью. Реальный расход зависит от драйвера, библиотеки, изображений и кодека.
