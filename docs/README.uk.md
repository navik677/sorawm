<div align="center">

<h1>空 sora</h1>

<p>Тайловий композитор Wayland з анімаціями, написаний мовою Rust поверх <a href="https://github.com/Smithay/smithay">smithay</a>.<br><em>sora</em> (空) означає «небо» японською.</p>

<p>
<a href="https://github.com/navik677/sorawm/actions/workflows/ci.yml"><img src="https://github.com/navik677/sorawm/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/navik677/sorawm/releases/latest"><img src="https://img.shields.io/badge/release-0.3.0%20alpha-fe8019.svg" alt="0.3.0 alpha"></a>
<a href="../LICENSE"><img src="https://img.shields.io/badge/license-MIT-fabd2f.svg" alt="MIT"></a>
</p>

<p><a href="../README.md">English</a> · <b>Українська</b> · <a href="README.ja.md">日本語</a> · <a href="README.es.md">Español</a></p>

<p><a href="#встановлення">Встановлення</a> · <a href="#налаштування">Налаштування</a> · <a href="#ipc">IPC</a> · <a href="../CHANGELOG.md">Зміни</a></p>

<img src="assets/demo.webp" alt="Записано в sora 0.2.0 із комплектним конфігом Gruvbox і баром Quickshell." width="100%">

<sub>Записано в sora 0.2.0 із комплектним конфігом Gruvbox і баром Quickshell. <a href="https://github.com/navik677/sorawm/releases/download/v0.2.0/sora-0.2-demo.mp4">Відео в повній якості (1080p, 60 fps)</a></sub>

</div>

> **⚠️ Альфа 0.3** — рання версія: очікуйте багів, шорстких країв і ламких
> змін. Працює як нативна сесія (`sora --drm`) або вкладено у вікні. Нативний
> бекенд поки перевірено лише на одному ноутбуці.

## Знімки екрана

<table>
<tr><td width="50%"><img src="assets/spiral.webp" alt="Spiral (dwindle)"><br><sub>Spiral (dwindle)</sub></td><td width="50%"><img src="assets/master.webp" alt="Master"><br><sub>Master</sub></td></tr>
<tr><td width="50%"><img src="assets/grid.webp" alt="Grid"><br><sub>Grid</sub></td><td width="50%"><img src="assets/floating.webp" alt="Плаваюче вікно"><br><sub>Плаваюче вікно</sub></td></tr>
</table>

## Мета

- **Плавний тайлінг на чистому Wayland**: розкладки spiral dwindle, master і grid,
  воркспейси, швидкі бінди, плавні анімації — проєктований для
  Wayland від початку, без «пришитих» звичок X11.
- **Композитор як ядро**: sora реалізує лише ядро керування вікнами. Бари,
  лончери, екрани блокування та таскбари — це *зовнішні* модулі оболонки
  (наприклад, конфіги [Quickshell](https://quickshell.outfoxxed.me/)),
  зв'язані через стандартні протоколи Wayland і простий IPC-сокет із
  текстовими рядками.
- **Протокольна коректність перш за все**: гейт конформансу wlcs ганяє
  реальний композитор проти офіційного тест-сьюту Wayland із явним
  обґрунтованим allowlist-ом для кількох тестів, які sora свідомо не
  проходить.
- **Читабельний код**: маленькі крейти, чистий юніт-тестований рушій
  розкладки, `HANDOFF.md`, що фіксує кожне рішення та його обґрунтування.

## Можливості

### Тайлинг і вікна
- Три схеми тайлингу на воркспейс: спіральна dwindle (замовчування),
  master (велике головне вікно + стек праворуч) і grid; перемикання через
  IPC чи клавіші
- Воркспейси/теги з плавною анімацією перемикання (карусель)
- Плаваючі вікна: перемикання, перетягування вказівником, зміна розміру за
  край, z-order і фокус
- Налаштовуваний вигляд: внутрішні/зовнішні відступи (gaps), заокруглені
  кути, тонкі активна/неактивна рамки, прозорість і розмиття фону Dual Kawase
- Фокус і обмін вікон по колу або за напрямком, зміна розміру з клавіатури,
  поворот поділу, псевдотайлинг і special-воркспейс (шар поверх)
- Стани вікон: запити maximize / fullscreen / minimize від клієнта
  (`xdg_toplevel` поважаються, прапорці віддзеркалюються в таскбари)
- Огляд усіх воркспейсів, закріплені вікна, кілька екранів, жести тачпада, збільшення екрана

### Оболонки та інтеграція
- Layer-shell (`zwlr_layer_shell_v1`) з ексклюзивними зонами (бари
  резервують місце; робоча зона динамічно перебудовується, коли бар
  з'являється, змінює розмір чи зникає, масштабуючи та вписуючи
  тайловані й плаваючі вікна)
- Зовнішні вікна (foreign toplevels) обидвох типів:
  `ext_foreign_toplevel_list_v1` і `zwlr_foreign_toplevel_manager_v1`
  (оболонки у стилі wlroots, як Quickshell)
- Керування виводами: `wl_output` v4 + `zxdg_output_manager_v1` v3,
  дробове масштабування від батьківської сесії (HiDPI)
- Блокування сесії: сервер `ext_session_lock_v1` (екрани блокування
  рендеряться поверх усього; після падіння локера сесія лишається
  заблокованою, а локер можна перезапустити хоткеєм)
- Запобігання простою (idle inhibition): `zwp_idle_inhibit_manager_v1` і
  `ext_idle_notify_v1` (дає змогу шеллам/демонам бачити реальну активність)
- Буфер обміну й активація: `wl_data_device`, primary selection
  (`zwp_primary_selection_device_manager_v1`), `zwlr_data_control_v1` +
  `ext_data_control_v1` для менеджерів буфера, токени `xdg_activation_v1`
- HiDPI та курсори: `wp_fractional_scale_v1`, `wp_viewporter`,
  `wp_cursor_shape_v1`
- Захоплення екрана: `zwlr_screencopy_v1` (shm) — працює з `grim`,
  записувачами та `xdg-desktop-portal-wlr`
- XWayland: `Xwayland` запускається автоматично, X11-вікна потрапляють у
  той самий тайлинг/плаваючі вікна й таскбари, а `DISPLAY` передається
  autostart-командам і командам із клавіш; буфер обміну та primary
  selection між Wayland і X11 синхронізуються
- IPC-сокет керування + фронтенд `sora-cli` з потоком подій `subscribe`

### Рендеринг
- Власний конвейєр рендерингу GLES із відстеженням пошкоджень (damage)
- Анімації з частотою оновлення монітора для вікон, шарів, воркспейсів, рамок і
  фокуса; кожна має власний стиль і криву (пружина або Безьє)
- Заокруглені кути, SDF-рамки активної/неактивної межі, тіні плаваючих
  вікон і розмиття Dual Kawase позаду прозорих вікон/шарів
- Налаштовуваний вигляд у `[appearance]` (з гарячим перезавантаженням)

### Інженерія
- TOML-конфіг з гарячим перезавантаженням (`~/.config/sora/config.toml`)
- Юніт-тести рушія розкладки та парсера конфіга
- Гейт конформансу wlcs під безголовим (headless) cage-батьком (ніколи не
  зачіпає вашу сесію)
- CI на GitHub Actions: fmt + clippy (`-D warnings`) + збірка + тести

## Стан — Альфа 0.3

Тайлинг, ввід, рендеринг, анімації, інтеграція оболонок і нативна DRM-сесія
працюють. Що змінилося після 0.2, описано в [журналі змін](../CHANGELOG.md)
(англійською).

Останній повний прогін конформансу wlcs зроблено на альфі 0.1: **121 тест
пройдено + 5 очікуваних невдач** (в allowlist-і з письмовим обґрунтуванням).
Відтоді його не повторювали.

Ще не реалізовано: multi-GPU та вбудований портал демонстрації екрана. Кілька
екранів і їхнє під'єднання працюють у вкладеному режимі й тестах, але на справжніх
дисплеях ще не перевірені.

`HANDOFF.md` містить повний журнал рішень, перевірену поведінку та відомі
обмеження; `STATUS.md` — відкриті завдання.

## Архітектура

```
crates/
  sora/                 композитор
    main.rs             налаштування calloop і джерела подій
    app.rs              спільний стан, такт, перезавантаження конфіга, автозапуск
    drm.rs              нативна сесія: DRM/KMS, libinput, libseat
    input.rs            вказівник/клавіатура, бінди, запуск команд
    actions.rs          фокус/обмін за напрямком, розмір, special-воркспейс
    render.rs           GLES-сцена, кути, рамки, тіні, blur
    drag.rs             переміщення й зміна розміру вікон мишею
    state.rs            обробники протоколів, мапа вікон, фокус
    layout.rs           чистий рушій розкладки: spiral/master/grid (без wayland)
    effects.rs          конфіг [animations], стилі та криві (чистий)
    anim.rs             виконує анімації: пружини, криві Безьє, останні кадри
    session_lock.rs     володіння ext-session-lock, перезапуск локера
    xwayland.rs         Xwayland і вікна X11
    screencopy.rs       zwlr-screencopy (grim, wf-recorder)
    night.rs            нічне світло
    idle.rs             [idle]: блокування, вимкнення екрана, сон
    zoom.rs             збільшення екрана довкола вказівника
    screens.rs          кілька екранів
    overview.rs         огляд усіх воркспейсів
    gestures.rs         жести тачпада
    idle_notify.rs      ext-idle-notify
    zwlr_toplevel.rs    сервер zwlr-foreign-toplevel
    ipc.rs              інтерфейс керування через unix-сокет
    config.rs           TOML-конфіг (бінди, монітори, ввід, правила, ...)
    test_support.rs     headless-клієнт Wayland для тестів
  sora-cli/             тонкий IPC-клієнт (`sora-cli workspaces`, …)
  sora-lock/            екран блокування, окремий клієнт ext-session-lock
  sora-config/          the config in its layers; `sora-config` writes overrides.toml
  sora-wallpaper/       зміна шпалер, кольорова тема з картинки
  sora-wlcs/            обв'язка гейта конформансу wlcs
  test-client/          протокольні зонди: --lock, --toplevels, --inhibit
packaging/              інсталятор, сесія для менеджера входу, портали
shell/                  sora-shell: бар, запускач, приховані панелі, сповіщення
presets/                clyde, gruvbox, ascii-cyber
examples/
  quickshell-sora-demo/ тепла нижня панель Gruvbox/amber та OSD (Quickshell)
  quickshell-sora-wallpaper/ вибір шпалер (`sora-wallpaper pick`)
  config.gruvbox.toml   відповідний конфіг, встановлюється типово
```

Потік даних: події клавіатури/вказівника надходять із winit
(вкладено) або libinput (нативно), диспетчеризуються через механізм вводу smithay у `state.rs`, який володіє
мапою вікон і питає чистий рушій `layout.rs`, куди ставити вікна. Клієнти
бачать стандартно сумісний композитор Wayland; оболонки бачать зовнішні
толевели + IPC-сокет. Нічого «оболонкового» не компілюється всередину.

## Збірка

### Вимоги

- Linux; працює і вкладено в наявній сесії Wayland/X11 (winit), і нативно на
  DRM/KMS + libinput через libseat/logind (`--drm`)
- Для нативної сесії: активний TTY або менеджер входу та GPU з підтримкою KMS
- Свіжий стабільний Rust (edition 2024 → Rust **1.88+**; розроблено на
  1.100)
- Системні бібліотеки (Fedora):

```sh
sudo dnf install rust cargo gcc pkgconf-pkg-config \
  wayland-devel libxkbcommon-devel libinput-devel \
  libseat-devel mesa-libgbm-devel mesa-libEGL-devel mesa-libGL-devel \
  libdrm-devel systemd-devel pam-devel
```

Debian/Ubuntu (Rust із [rustup](https://rustup.rs), якщо в репозиторії старіший):

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev \
  libinput-dev libseat-dev libgbm-dev libdrm-dev libudev-dev libegl-dev libgl-dev \
  libpam0g-dev
```

Arch:

```sh
sudo pacman -S --needed base-devel rust wayland libxkbcommon libinput seatd \
  mesa libdrm systemd-libs pam
```

### Залежності для роботи

Обов'язково: драйвер GPU з EGL та OpenGL ES (Mesa) і самі бібліотеки з переліку
вище. Нативній сесії також потрібен logind або `seatd`. Решта необов'язкова;
`packaging/install.sh` показує більшість того, чого бракує.

| Програма | Для чого |
| --- | --- |
| `Xwayland` | застосунки X11 |
| `quickshell` | `sora-shell`, демо-бар, вибір шпалер |
| `cliphist`, `wl-clipboard`, `wf-recorder` | історія буфера й запис екрана в `sora-shell` |
| `swaylock` | інший екран блокування замість `sora-lock` (або `hyprlock`, `gtklock`, `waylock`) |
| `kitty` / `foot` | термінал, `alt+enter` (або `alacritty`, `wezterm`, `xterm`) |
| `swaybg` | шпалери (`sora-wallpaper`) |
| `ffmpeg` | відео як шпалери |
| `grim` | знімки екрана, `print` |
| `wpctl` (WirePlumber) | клавіші гучності та бар |
| `brightnessctl` | клавіші яскравості |
| `wl-clipboard`, `cliphist` | історія буфера обміну |
| `playerctl` | медіаклавіші |
| `cava`, `songrec` | звук смужками; яка пісня грає |
| `translate-shell`, `ddcutil`, `wvkbd` | переклад, яскравість інших дисплеїв, екранна клавіатура |
| `nmcli` (NetworkManager) | назва мережі в барі |
| `xdg-desktop-portal-wlr` | демонстрація екрана |

### Збірка

```sh
cargo build            # debug → target/debug/sora
cargo build --release  # → target/release/sora
```

### Встановлення

```sh
packaging/install.sh
```

Один крок: збирає release-бінарники, встановлює `sora`, `sora-cli`,
`sora-lock`, `sora-wallpaper`, `sora-shell` і `sora-session` до `/usr/local/bin` (попросить `sudo`), додає
PAM-сервіс `/etc/pam.d/sora-lock`, реєструє сесію **sora**
для менеджерів входу (SDDM, GDM, фронтенди greetd) і створює стандартний
конфіг та бар Gruvbox/amber у `~/.config` — наявні файли там ніколи не
перезаписуються. Також показує, яких необов'язкових програм бракує (бар,
лаунчер, термінал).

Далі вийдіть із сесії та оберіть **sora** або виконайте `exec sora-session`
у TTY. `packaging/install.sh --uninstall` видаляє системні файли; `--help`
описує `--prefix`, `--destdir` (для пакувальників) і `--no-build`.

## Запуск

### Вкладено (розробка та спроба)

```sh
sora                    # або ./target/debug/sora
```

З'являється вікно всередині поточної сесії. Направляйте клієнти туди:

```sh
WAYLAND_DISPLAY=sora-0 foot
WAYLAND_DISPLAY=sora-0 kitty
```

Логі за замовчуванням на рівні `info`; перевизначте через `RUST_LOG`,
наприклад `RUST_LOG=sora=debug`.

Desktop-запис для вкладених пробних запусків є у `packaging/sora.desktop`.

### Нативна сесія (DRM/KMS + libinput)

```sh
sora --drm            # або SORA_BACKEND=drm sora
```

Запускається з активного TTY-логіну (або через display manager), не зсередини
графічної сесії. Менеджери входу запускають обгортку `sora-session`: вона
створює відсутній конфіг користувача, налаштовує оточення сесії та пише лог у
`~/.local/state/sora/session.log` (попередня сесія — `session.log.old`).

```sh
exec sora-session     # з TTY; `exec`, щоб вихід із sora завершував логін
```

greetd із tuigreet: `tuigreet --sessions /usr/share/wayland-sessions` або
напряму `command = "sora-session"`. `ctrl+alt+F1`…`F12` перемикають віртуальні
термінали.

Multi-GPU ще не реалізовано, кілька дисплеїв не перевірені, а нативний бекенд працював
лише на одному ноутбуці (2880×1800, 120 Гц): тримайте встановленою іншу сесію.

### Екран блокування

`ctrl+alt+l` або `sora-cli lock` запускає `sora-lock` — екран блокування, що йде
разом із sora: годинник, дата, поле пароля, активна розкладка і рядок стану
(неправильний пароль, Caps Lock). `Esc` очищує поле. Налаштування в `[lock]`
читаються під час кожного блокування:

| Ключ | Значення |
| --- | --- |
| `show_clock` | годинник |
| `show_date` | дата |
| `show_input` | поле пароля; вводити можна й без нього |
| `show_layout` | розкладка біля поля |
| `show_status` | рядок стану |
| `fingerprint` | палець, відомий `fprintd`, теж розблоковує; потрібен `/etc/pam.d/sora-lock-fingerprint` |
| `language` | `en`, `uk`, `es`, `ja`, `de`, `fr`, `pl`; за замовчуванням мова системи |
| `background` | картинка (PNG, JPEG, WebP) або колір; за замовчуванням шпалери |
| `text_color`, `input_color`, `accent_color`, `error_color` | `"#rrggbb"` або `"#rrggbbaa"` |
| `font` | назва шрифту |
| `command` | запускати інший клієнт `ext-session-lock-v1`; ключі вище тоді не діють. `""` вимикає блокування |

Усі ключі `show_*` за замовчуванням `true`. Без `command` sora запускає перший
установлений із `sora-lock`, `swaylock`, `hyprlock`, `gtklock`, `waylock`. Пароль
перевіряє PAM-сервіс `sora-lock`, інакше `swaylock` або `login`; якщо немає
жодного, `sora-lock` не блокує екран, бо розблокувати його було б неможливо.

Екран блокування завжди починає з **першої** розкладки в `[input.keyboard]
layout`, тож ставте першою ту, якою набираєте пароль. Перемикання розкладок там
працює як завжди; після розблокування повертається попередня розкладка.

Якщо локер упав, сесія **лишається заблокованою** на темно-червоному екрані,
як вимагає протокол. Натисніть `ctrl+alt+l`, щоб запустити локер знову (тут ця
комбінація працює завжди, навіть якщо її немає у ваших біндах), або виконайте
`sora-cli lock` з іншого TTY чи через SSH. Розблокувати сесію може лише локер.

### Сон і блокування без активності

Секунди без введення, 0 або відсутній ключ — ніколи (так за замовчуванням):

```toml
[idle]
lock = 600
screen_off = 660
screen_off_locked = 60    # замість screen_off, коли вже заблоковано
suspend = 1800
suspend_on_ac = false     # також від мережі
```

Це робить сама sora, `swayidle` чи `hypridle` не потрібні. Відео, що грає, усе це
стримує, як і `sora-cli awake on` (AWAKE у правій панелі). Те саме є в налаштуваннях,
SLEEP & NIGHT.

У нативній сесії `sora-sleep-lock` блокує екран **до** засинання, хай хто його
попросив: кришка, кнопка живлення чи `systemctl suspend`. `loginctl lock-session` теж
працює. Потрібен `gdbus` (glib2).

### Нічне світло

```toml
[night_light]
mode = "auto"             # on, off, auto (from … to)
temperature = 4000        # 1800 … 6500 K
from = "21:00"
to = "7:00"
```

Вбудоване, без `wlsunset`; змінюється плавно, а знімки екрана зберігають справжні
кольори. `sora-cli nightlight toggle`, NIGHT LIGHT у правій панелі або налаштування. З
`auto` те, що ви перемкнули руками, діє до наступної зміни.

### Шпалери та кольорова тема

```sh
sora-wallpaper pick        # карусель прев'ю з пошуком
sora-wallpaper set FILE
sora-wallpaper random
sora-wallpaper restore     # останній вибір; для [autostart]
```

Над баром відкривається панель з такою ж рамкою, як у вікон (`[appearance]`), а
робочий стіл показує картинку, що посередині, та її кольори (крім терміналів). Набирайте текст для пошуку, гортайте
стрілками або коліщатком, застосовуйте через `Enter` чи клік; `Ctrl+R` бере випадкову картинку, `Esc` закриває. У
стандартному конфігу це `alt+w` (вибір) і `alt+shift+w` (випадкова). Підтримуються
JPEG, PNG і WebP, а також mp4, webm, mkv, mov і GIF: картинки малює `swaybg`, відео
(без звуку) і панель показує `quickshell`. Для відео потрібні `ffmpeg` і Qt 6
Multimedia. Декодує відеокарта, якщо її драйвер має потрібний кодек (список дає
`vainfo`; VP9 і AV1 зазвичай працюють, для H.264 часто потрібен окремий пакунок).
Під повноекранним вікном відео стає на паузу. Щоб починати з відео, вкажіть
`default = "~/Videos/loop.webm"` у `[wallpaper]`.

Кольори робочого столу беруться з картинки: рамки вікон, демо-бар, спливні
індикатори та `sora-lock`, який показує й самі шпалери, якщо не задано
`[lock] background`. Тема завжди темна, текст читабельний на будь-якій картинці.

```toml
[wallpaper]
directory = "~/Pictures/Wallpapers"
default = "~/Pictures/wallpaper.png"   # доки нічого не вибрано
theme = true                           # false: міняти лише картинку
on_change = "dunstctl reload"          # необов'язково; $WALLPAPER — картинка
```

Згенеровані файли, перезаписуються під час кожної зміни:

| Файл | Використання |
| --- | --- |
| `~/.config/sora/theme.toml` | кольори, які sora і `sora-lock` читають поверх `config.toml`; видаліть, щоб повернути свої |
| `~/.config/sora/theme/kitty.conf` | `include ~/.config/sora/theme/kitty.conf`; відкриті вікна міняються одразу |
| `~/.config/sora/theme/fuzzel.ini` | `include=~/.config/sora/theme/fuzzel.ini` на початку `fuzzel.ini`, без власної секції `[colors]` |
| `~/.config/sora/theme/foot.ini`, `alacritty.toml`, `ghostty` | інші термінали; відкриті вікна міняються одразу |
| `~/.config/sora/theme/gtk.css` | програми GTK 3 (найкраще з `adw-gtk3`) і GTK 4, з наступного запуску |
| `~/.config/sora/theme/qt5ct.conf`, `qt6ct.conf` | кольорові схеми для qt5ct і qt6ct; потрібне `QT_QPA_PLATFORMTHEME=qt6ct` |
| `~/.config/sora/theme/dunstrc` | `dunstctl reload ~/.config/dunst/dunstrc ~/.config/sora/theme/dunstrc` в `on_change` |
| `~/.config/sora/theme/colors.json` | для барів і скриптів |

`sora-wallpaper apps` показує програми, які вміють брати ці кольори, `sora-wallpaper apps on foot`
додає рядок у конфіг однієї з них, `apps off foot` прибирає. Попередній файл лишається поруч як
`.before-sora`. Те саме роблять кнопки в Settings > COLOURS & FONT.

### Світла й темна тема

```toml
[appearance]
theme_mode = "auto"        # light, dark, auto
day_start = "08:00"
night_start = "20:00"

[wallpaper]
light = "~/Pictures/day.jpg"
dark = "~/Pictures/night.jpg"

[palette.dark]
accent = "#8ec07c"
```

Усі рядки необов'язкові. Без `theme_mode` кольори темні й беруться зі шпалер, а інші
програми sora не чіпає. З ним sora разом змінює кольори, шпалери та системне
налаштування `color-scheme` (GTK, а через xdg-desktop-portal — Qt і браузери; теми
GTK 3 з назвами `НАЗВА` і `НАЗВА-dark` міняються місцями). Це налаштування спільне з
іншими вашими сесіями. Шпалери, вибрані вручну, коли задано `light` або `dark`,
діють лише для цієї половини. `[palette.light]` і `[palette.dark]` фіксують окремі
кольори: `background`, `surface`, `outline`, `muted`, `foreground`, `accent`,
`accent_dim`, `alert` і `color0`–`color15` для терміналів.

Перемикання: `sora-shell toggle theme`, правий сайдбар або
`sora-config set appearance.theme_mode auto`.

### Сенсорні екрани

```toml
[input.touch]
enabled = true
transform = "normal"       # 90, 180, 270, flipped, flipped-90, ...
```

`transform` потрібен лише тоді, коли дотики потрапляють не туди, бо панель повернута
відносно зображення (саме зображення sora не повертає). У `sora-shell` свайп від лівого
або правого краю відкриває відповідний сайдбар, свайп вниз від середньої третини
верхнього краю — верхню панель, а тап повз панель її закриває.

### Пресети

```sh
sora-cli preset list
sora-cli preset apply gruvbox     # clyde, gruvbox, ascii-cyber
sora-cli preset save my-rice      # поточний вигляд як новий пресет
sora-cli preset reset             # як у config.toml
```

Пресет — це тека в `~/.config/sora/presets/` з файлом `preset.toml`: `[appearance]`
(рамки, радіус, прозорість, розмиття, відступи), `[shell]` `font` і `opacity`,
`[palette.dark]`, `[palette.light]` та `[wallpaper]` `dark` і `light` з файлами з цієї
теки. Без шпалер лишаються ваші. Приклад — `presets/gruvbox` у репозиторії. Пресет може
змінити лише вигляд: усе інше в ньому, передусім команди, ігнорується. Він може мати
`kitty.conf`, `btop.theme` і `fastfetch.jsonc` (або `kitty-light.conf` тощо); без них
sora сама робить файли з кольорів:

| Файл | Як під'єднати |
|---|---|
| `~/.config/sora/theme/kitty.conf` | `include ~/.config/sora/theme/kitty.conf`, змінюється одразу |
| `~/.config/sora/theme/btop.theme` | `color_theme` у `btop.conf` з повним шляхом; читається під час запуску btop |
| `~/.config/sora/theme/fastfetch.jsonc` | `fastfetch -c ~/.config/sora/theme/fastfetch.jsonc` |

### Вікно налаштувань

`sora-shell toggle settings`, SETTINGS у правому сайдбарі або «Налаштування sora» в
лаунчері: пресети, світла й темна тема, шпалери, кути, відступи, прозорість і розмиття;
частота й масштаб дисплея, тачпад, миша, сенсорний екран; панелі, погода й AI; усі
комбінації клавіш, які можна перепризначити. Усе діє одразу й зберігається в
`overrides.toml`; ↺ повертає те, що в `config.toml`. Як часто оновлюється картка AI:
`[shell] ai_interval` (15) і `ai_limits_interval` (300), у секундах.

У вікні можна зібрати власний райс: BAR — позиція, стиль, підписи, розмір бара й порядок
усього на ньому; COLOURS & FONT — окремі кольори для світлої й темної теми та шрифт;
APPEARANCE — тайлінг і анімації. SAVE AS PRESET зберігає все це. У файлі:

```toml
[shell.bar]
position = "bottom"      # top, bottom, left, right
style = "boxes"          # boxes, plain, solid, islands
labels = "text"          # text, icons (Nerd Font), values
workspaces = "numbers"   # numbers, dots, roman, kanji
workspaces_shown = 0     # so many are always there
size = 28
font_size = 13
margin = 0               # more than 0 lets it float
spacing = 4
opacity = 0.94           # solid and islands
clock = "HH:mm"
date = "ddd dd MMM"
left = "workspaces title"
middle = "date clock"
right = "tray recorder privacy awake night keyboard profile ai cpu memory battery brightness volume network messages power"
# also: launcher media weather theme settings tasks timer

[shell]
notifications = "top-right"   # top-left, bottom-left, bottom-right
osd = "bottom"                # or top
launcher = "bottom"           # top, center

[shell.dock]             # закріплені й запущені програми; є й модуль бара `tasks`
show = "never"           # auto: біля нижнього краю; always
size = 40
pinned = "firefox foot"  # id програм; правий клік по іконці закріплює
```

### Зміна налаштувань програмами: overrides.toml

`config.toml` — ваш: жодна програма його не пише. `sora-config set КЛЮЧ ЗНАЧЕННЯ` і
кнопки `sora-shell` пишуть у `~/.config/sora/overrides.toml`: формат той самий, і він
має перевагу над `config.toml`. Таблиці зливаються за ключами, `[[monitor]]` — за
`name`, а `[[bind]]` замінює бінд із тими самими клавішами (`action = "none"` його
прибирає). Щоб повернутися, видаліть рядок або файл; попередня версія лишається в
`overrides.toml.bak`.

### Оболонка sora-shell

Повноцінна оболонка для sora на [Quickshell](https://quickshell.outfoxxed.me/):
бар, запускач, сповіщення, індикатори, меню сесії та три приховані панелі.
Рамки беруться з `[appearance]`, кольори — зі шпалер.

**Затримайте мишку біля краю екрана** на пів секунди, щоб відкрити панель; вона закриється,
коли мишка її покине. Вгорі, у середній третині краю: годинник, календар, музика,
погода. Ліворуч: навантаження, трафік, найважчі програми, AI. Праворуч: Wi-Fi, Bluetooth, VPN,
нічне світло, профіль живлення, «не турбувати», «не спати», ігровий режим, режим польоту, запис,
гучність (і кожної програми), пристрої, мікрофон, яскравість, сповіщення.
Відкрита кліком на барі чи клавішею панель лишається до Esc або кліку поза нею.

```toml
[autostart]
exec-once = ["sora-shell", "wl-paste --watch cliphist store"]

[shell]
edges = true      # відкривати панелі від країв екрана
city = ""         # погода; запит до open-meteo.com лише коли місто задано
lyrics = false    # true: запитувати в lrclib.net текст пісні, що грає
battery_suspend = 3   # відсотки, від батареї; 0: ніколи
calendars = ""    # файли ics, теки, адреси https: "~/.calendars, https://..."
translate_to = "" # напр. uk; порожньо: мова системи
desktop_clock = "none"   # годинник на шпалерах: center, top-left, ... bottom-right
# Чат: будь-який сервер із протоколом OpenAI. Порожньо: OpenRouter, якщо задано
# openrouter_key_file, інакше сервер з ai_url.
chat_url = ""     # напр. http://127.0.0.1:11434/v1
chat_model = ""   # напр. llama3.2; OpenRouter без неї вибирає сам
# chat_key_file = "~/.config/chat.key"
ai_url = ""       # адреса, що відповідає, поки працює сервер моделі, напр. .../health
# openrouter_key_file = "~/.config/openrouter.key"   # показує баланс
```

Власний модуль бара: його текст — останній рядок, який пише команда. Додайте його
ім'я в групу `[shell.bar]` або в Settings > BAR. Без `interval` команда працює постійно, і
кожен новий рядок видно одразу.

```toml
[shell.module.updates]
command = "dnf -q check-update | grep -c ."
interval = 3600          # секунди
word = "UPD"             # і `icon` для бара з іконками
click = "kitty -e sudo dnf upgrade"
```

З `lyrics = true` верхня панель показує синхронізований текст пісні; клік по рядку
перемотує туди. Файл `.lrc` поруч із локальною піснею береться без жодних запитів.

Якщо у вашому конфігу є `[animations.layer_open]` чи `layer_close`, додайте це правило,
інакше sora рухатиме панелі вдруге:

```toml
[[layer_rule]]
namespace = "sora-shell-*"
animate = false
```

Картка AI ліворуч показує, чи працює сервер моделі за адресою `ai_url` (перевірка
кожні 15 секунд і сповіщення про зміну; `ai_name` замінює назву моделі), та токени
Claude Code й opencode за сьогодні з їхніх локальних логів, без читання кешу. Час
скидання Claude — оцінка: ліміти підписок сервіси не віддають. Потрібні `python3` і `curl`.

`sora-shell` сама показує сповіщення, тож не запускайте поруч dunst чи mako.
Незакриті сповіщення зберігаються тиждень у `~/.local/state/sora/notifications.json`, який можете
читати лише ви; `[shell] notification_history = false` не зберігає нічого.

Для клавіш: `sora-shell toggle ПАНЕЛЬ`, де панель — `launcher`, `clipboard`, `emoji`, `calculator`, `web`, `commands`, `translate`, `top`, `dashboard`, `sidebar`, `session`, `keys`, `chat`, `desk`;
також `sora-shell bar`, `dock`, `keyboard`, `player`, `quiet`, `clear`, `record`, `close` і `snip`.

`sora-shell snip` заморожує екран, щоб вибрати його частину: обведіть ділянку, клацніть вікно або
натисніть Enter для всього. Рядок унизу або Tab визначає, що з нею буде: `copy` (копіює і зберігає в
`~/Pictures/Screenshots`), `edit` (спершу малювати), `text` (потрібен `tesseract`), `qr` (потрібен
`zbarimg`), `record`, `colour`. Можна й одразу: `sora-shell snip colour`; `snip window` і
`snip screen` нічого не питають. `[shell] screenshots` — інша тека, `record_sound` — `none`, `system`
або `microphone`.

Запускач шукає програми, їхні дії («Нове приватне вікно»), відкриті вікна й команди sora. `=` рахує,
`;` шукає в буфері (Delete прибирає запис), `:` — емодзі, `>` — команди, `?` — пошук в інтернеті за
адресою з `[shell] search`, `@` перекладає після Enter (потрібен `translate-shell` або модель чату).

`calendars` читаються, коли відкривається верхня панель; крапка позначає дні з подіями, клік по дню
їх показує. `alt+u` відкриває список справ, нотатки й таймер, вони зберігаються в
`~/.local/state/sora/desk.json`. Зовнішні дисплеї мають повзунок яскравості в правій панелі (потрібні
`ddcutil` і доступ до `/dev/i2c-*`). `sora-shell keyboard` показує екранну клавіатуру (потрібен `wvkbd`).

### Із оболонкою (демо-бар Quickshell)

```sh
cp -r examples/quickshell-sora-demo ~/.config/quickshell/sora-demo
WAYLAND_DISPLAY=sora-0 quickshell -c sora-demo
```

Демо — тепла нижня панель у стилі Gruvbox/amber: теги ліворуч (активний
підсвічено, зайняті позначено), дата/час по центру (`04 Nov   23:20`), а
праворуч CPU, MEM, BRI, VOL і WLAN. До sora вона звертається лише через
`sora-cli` (шлях до бінарника перевизначається через
`SORA_CLI=/path/to/sora-cli`). Відповідний теплий конфіг лежить у
[`examples/config.gruvbox.toml`](../examples/config.gruvbox.toml).

### Адаптація готової оболонки Quickshell

Мінімалістичні конфіги Quickshell (бар, годинник, системні віджети,
таскбар) можна адаптувати під sora невеликими змінами:

- **Працює одразу**:
  - Бари, панелі й шпалери через `zwlr_layer_shell_v1` (із
    `exclusiveZone` та `wl_surface.frame`-колбеками).
  - Таскбар / список вікон через `ToplevelManager`
    (`zwlr_foreign_toplevel_manager_v1` v3: title, app id, активація,
    стани вікон, запити activate/close).
  - Незалежні від композитора модулі (годинник, аудіо через
    PipeWire/WirePlumber, батарея, NetworkManager, Bluetooth, MPRIS,
    D-Bus нотифікації, іконки трею SNI).
- **Що треба змінити в самій оболонці**:
  1. Замінити специфічний для іншого композитора провайдер воркспейсів
     на подійний потік IPC (`sora-cli subscribe` надсилає
     `workspace active=N count=M`, `tags active=N occupied=... layout=... count=M`
     `keyboard ...` та `activewindow`) і перемикання через `sora-cli workspace N` / `tag N`
     (**0-базовані**).
  2. Замінити віджети активного вікна на `ToplevelManager` (на подіях,
     кращий варіант) або `sora-cli activewindow`, а дії закриття/фокусу —
     на `sora-cli` чи методи `ToplevelHandle`.
  3. Вимкнути вбудований модуль локскріну для Quickshell 0.3.1 (його
     lock-клієнт порушує строгий порядок configure у
     `ext-session-lock-v1`, і smithay його відключає).
  4. Прев'ю вікон і віджети скріншотів працюють через `zwlr_screencopy_v1`
     (реалізовано); blur, заокруглені кути й рамки рендерить сам sora, тож
     оболонці не треба їх емулювати.
  5. У вкладеному запуску передавати `WAYLAND_DISPLAY=sora-0`.
- **Поточні обмеження** (відстежуються у `STATUS.md`):
  - Попапи й меню використовують повні pointer + keyboard seat-grab для
    `xdg_popup` (закриття кліком ззовні, `Esc`, вкладені grabs,
    `reposition_request`).
  - Вбудований демо-бар використовує подійний потік IPC `subscribe` (без
    опитування).
  - Шари `Background`/`Bottom` перевіряються на кліки раніше за вікна.

Краще брати за основу легкий бар/шелл, а не важко зав'язаний на інший
композитор набір.

## Налаштування

Файл: `~/.config/sora/config.toml` — **перезавантажується автоматично при
зміні**. Невідомі ключі ігноруються, невідомі бінди відкидаються з
попередженням (помилка не може «зламати» розкладку клавіш). Без файлу
конфіга діють значення за замовчуванням.

### Повний приклад

Повністю прокоментований приклад для копіювання лежить у корені репо:
[`config.example.toml`](../config.example.toml). Мінімальна форма:

```toml
[general]
workspaces = 5
gap = 6
layout = "spiral"

[appearance]
border_width = 2
border_radius = 10
active_border_color = "#4c8cff"
inactive_border_color = "#40404d"
opacity = 1.0
blur_enabled = false
blur_radius = 12
blur_passes = 3
gaps_in = 6
gaps_out = 0

[animations]
speed = 1.0         # усі анімації разом
[animations.curves]
tide = { stiffness = 340, damping = 0.82 }
ebb = [0.3, 0.0, 0.2, 1.0]
[animations.window_open]
style = "popin"
curve = "tide"
[animations.layer_open]
style = "slide"
[animations.workspace]
style = "slidefade"
[animations.border]
curve = "ebb"
duration = 220      # мілісекунди, лише для безьє

[decoration]
border_width = 2
border_active = "#4c8cff"
border_inactive = "#40404d"
background = "#1a1a1f"

[input.keyboard]
layout = "us,ua"
variant = ",winkeys"
options = "grp:alt_space_toggle"
repeat_rate = 25
repeat_delay = 600

[input.touchpad]
natural_scroll = true
tap_to_click = true
accel = 1.0
gestures = true          # три пальці вбік: воркспейси, вгору: огляд
swipe_fingers = 3        # або 4
pinch = "sora-shell toggle launcher"   # три пальці й більше; "" — нічого

[input.mouse]
natural_scroll = false
accel = 1.0

[[monitor]]
name = "*"          # збігається з вкладеним виходом NESTED-0
width = 1600
height = 900
refresh = 120
scale = 1.25
x = 0
y = 0

[[window_rule]]
app_id = "kitty"
title = "scratch"
floating = true
pinned = true       # плаваюче й на кожному воркспейсі
width = 900
height = 600
opacity = 0.95

[[window_rule]]
app_id = "mpv"
workspace = 3

[[layer_rule]]              # бари, запускачі, сповіщення
namespace = "sora-shell-*"  # точно або початок і `*`
animate = false             # для програм, що рухаються самі

# Екран блокування для ctrl+alt+l / `sora-cli lock`.
[lock]
background = "~/Pictures/wallpaper.png"   # або колір
language = "uk"            # en uk es ja de fr pl
show_date = false          # кожен елемент можна вимкнути
# command = "swaylock"     # інший локер

[autostart]
exec-once = [
  "sora-shell",
  "sora-wallpaper restore",
  "wl-paste --watch cliphist store",
]

[[bind]]
keys = "alt"
key = "enter"
action = "spawn"
command = "kitty"

[[bind]]
keys = "alt shift"
key = "2"
action = "movetoworkspace"
arg = 1             # 0-базований індекс воркспейсу
```

### Анімації

Кожна подія має власну таблицю в `[animations]`; сама таблиця вмикає подію,
`enabled = false` вимикає (у `[animations]` — усі одразу). Без цієї секції
вікна масштабуються й плавно переїжджають, а воркспейси ковзають.

- Події: `window_open` `window_close` `window_move` `fullscreen` `floating`
  `workspace` (увімкнено типово), `minimize` `restore` `special` `layer_open`
  `layer_close` `border` `pulse` `dim`
- Стилі вікон і шарів: `fade` `zoom` `popin` `slide` `drop` `squash` `none`
- Стилі воркспейсів: `slide` `slidevert` `fade` `slidefade` `zoom` `stack` `none`
- Криві: `soft` `smooth` `gentle` `bouncy` `snappy` `linear` `ease` `ease-in`
  `ease-out` `ease-in-out` `expo-out` `overshoot`, або назва з `[animations.curves]`: `{ stiffness, damping }` чи `[x1, y1, x2, y2]`
- Інші ключі: `side` (`auto` `top` `bottom` `left` `right`, для `slide`), `scale` (початковий розмір для `zoom`/`popin`), `speed`, `duration`, `strength` (`pulse`, `dim`)

Нова плитка зʼявляється, коли програма намалювала її в потрібному розмірі (чекає до
півсекунди), і тоді ж решта звільняє місце.
У вікні налаштувань сторінка ANIMATIONS має всі ці події й кнопку, щоб спробувати.

`refresh` у `[[monitor]]` необовʼязковий: нативна сесія бере найшвидший режим
панелі за бажаної роздільності, вкладена — частоту батьківського монітора.
Нативний режим змінюється наживо, але лише правилом із назвою виходу
(`eDP-1`), а не `"*"`.

**Кілька екранів.** Кожен показує власний воркспейс; перехід на воркспейс, який видно на
іншому екрані, переводить на той екран. Вказівник переходить там, де екрани торкаються:
`x` та `y` у правилі з назвою виходу задають його місце в логічних пікселях, решта стає
праворуч. Вікно, яке тягнуть, переходить разом із вказівником. Від'єднаний екран лишає вікна на
їхньому воркспейсі. Екранів може бути не більше, ніж воркспейсів. `SORA_NESTED_SCREENS=2`
ділить вкладене вікно на два екрани, щоб спробувати.

Гаряче перезавантаження оновлює gaps, заокруглення/радіус, прозорість,
blur, кольори, кількість воркспейсів, схему розкладки, XKB розкладку та
scale/refresh монітора без перезапуску; `exec-once` виконується один раз при
старті. Window rules застосовуються на першому commit (коли надіслані
`app_id` і заголовок).

> Зверніть увагу: **цифри в біндах людяні (alt+1 = перший воркспейс), але
> `arg` та індекси IPC — 0-базовані** (`movetoworkspace arg = 1`
> переміщує на *другий* воркспейс).

### Довідник біндів

| Поле | Значення |
| --- | --- |
| `keys` | Модифікатори через пробіл: будь-які з `super`, `shift`, `ctrl`, `alt` (замовчування: `alt`) |
| `key` | Назва клавіші: літери `a`–`z`, цифри `0`–`9`, `enter`, `escape`, `tab`, `space`, `print`, стрілки (`up`…), `volumeup`/`volumedown`/`mute`/`micmute`, `playpause`, `brightnessup`/`brightnessdown`. Також `comma`, `period`, `slash`, `semicolon`, `minus`, `equal`, `nexttrack`, `prevtrack`, `play`, `pause`, `wheelup`, `wheeldown`; `keys = ""` — клавіша без модифікаторів |
| `action` | Дія (таблиця нижче) |
| `arg` | Числовий аргумент (індекс воркспейсу, 0-базований) для `workspace` / `movetoworkspace` |
| `command` | Shell-команда для `action = "spawn"` (обов'язкова) |
| `x`, `y` | Пікселі для `action = "resize"` (від'ємні зменшують) |
| `repeat` | `true`: повторювати, поки клавішу утримують |
| `locked` | `true`: `spawn`-бінд працює і на екрані блокування |

### Дії

| Дія | Додаткові поля | Ефект |
| --- | --- | --- |
| `close` | — | Закрити фокусне вікно |
| `togglefloating` | — | Плаваюче / тайл для фокусного вікна |
| `togglepin` | — | Зробити плаваючим і тримати на кожному воркспейсі |
| `focusoutput` / `movetooutput` | `output` (`next`, `prev` або назва) | Перейти на інший екран / забрати туди вікно |
| `togglemaximized` | — | Розгорнути / відновити |
| `togglefullscreen` | — | На весь екран / відновити |
| `toggleminimized` | — | Згорнути / відновити |
| `focusnext` / `focusprev` | — | Циклічний фокус |
| `overview` | — | Усі воркспейси одразу |
| `zoomin` / `zoomout` | — | Збільшити екран довкола вказівника |
| `switchernext` / `switcherprev` | — | Перемикач вікон: живі мініатюри всіх вікон, поки утримується модифікатор; відпускання вибирає, `escape` скасовує |
| `swapnext` / `swapprev` | — | Обміняти фокусне вікно із сусідом |
| `focusleft` / `focusright` / `focusup` / `focusdown` | — | Фокус на найближче вікно в цьому напрямку |
| `swapleft` / `swapright` / `swapup` / `swapdown` | — | Обміняти тайли в цьому напрямку |
| `resize` | `x`, `y` | Розмір: плаваючі вікна ростуть праворуч/вниз, у тайлів (`spiral`) рухається сусідня межа |
| `togglesplit` | — | Повернути поділ навколо фокусного тайла (поруч / один над одним) |
| `togglepseudo` | — | Псевдотайл: вікно займає лише середину свого тайла |
| `togglespecial` / `movetospecial` | — | Показати/сховати special-воркспейс (шар поверх) / надіслати туди вікно |
| `workspacenext` / `workspaceprev` | — | Наступний/попередній зайнятий воркспейс |
| `layoutnext` | — | Перемкнути схему розкладки активного воркспейсу (`spiral` → `master` → `grid`) |
| `workspace` / `tag` | `arg` | Перемкнутись на воркспейс/тег `arg` |
| `movetoworkspace` / `movetotag` | `arg` | Перемістити фокусне вікно на воркспейс/тег `arg` |
| `spawn` | `command` | Запустити команду; дитина отримує Wayland-сокет sora і приєднується до цього композитора |
| `lock` | — | Запустити локер або перезапустити його після падіння |
| `exit` | — | Вийти з sora |

### Бінди за замовчуванням

Основний модифікатор — **Alt**, бо вкладені сесії (цикл розробки)
залишають `super` батьківській сесії. Для окремої сесії перепишіть через
записи `[[bind]]`.

| Клавіші | Дія |
| --- | --- |
| `alt` + `enter` | відкрити термінал (перший із kitty, foot, alacritty, wezterm, xterm) |
| `alt` + `q` | закрити фокусне вікно |
| `alt` + `v` | перемкнути плаваючий режим |
| `alt` + `f` | перемкнути повноекранний режим |
| `alt` + `m` | згорнути / відновити |
| `alt shift` + `m` | перемкнути розгортання |
| `alt` + `r` | перемкнути схему тайлингу (spiral → master → grid) |
| `alt` + `1`…`9` | перейти на воркспейс |
| `alt shift` + `1`…`9` | перемістити вікно на воркспейс |
| `alt` + `o` | огляд воркспейсів: клік, перетягування вікон, стрілки, `tab`, `enter`, `1`…`9`, `q` закриває вікно |
| `alt` + `tab` | перемикач вікон |
| `alt` + `h` / `j` | фокус на попереднє |
| `alt` + `k` / `l` | фокус на наступне |
| `alt shift` + `h` / `j` | обмін із попереднім сусідом |
| `alt shift` + `k` / `l` | обмін із наступним сусідом |
| `ctrl alt` + `l` | заблокувати сесію / перезапустити локер, що впав |
| `alt` + `d`, `c`, `period` | запускач, буфер, емодзі |
| `alt` + `a` / `t` / `s` | ліва, верхня, права панель |
| `alt` + `i`, `u` | чат, справи й таймер |
| `alt` + `/` | усі клавіші |
| `alt` + `p` | тримати вікно на кожному воркспейсі |
| `alt` + `n` / `alt shift` + `n` | наступний екран / забрати туди вікно |
| `alt` + `=`, `-` | збільшити, зменшити екран |
| `alt` + `b` | сховати чи показати бар |
| `alt` + `comma`, `escape` | налаштування, меню сесії |
| `alt` + `w` / `alt shift` + `w` | вибрати шпалери, взяти випадкові |
| `print`, `alt` + `print`, `shift` + `print` | знімок частини, вікна, екрана |
| `alt shift` + `c` | взяти колір з екрана |
| медіаклавіші | гучність, мікрофон, яскравість, плеєр; і на екрані блокування |
| `alt shift` + `q` | вийти з sora |

Батьківський композитор зазвичай забирає Super собі, тому `nested_modifier`
дозволяє мати один конфіг на обидва випадки:

```toml
[general]
nested_modifier = "alt"

[input.mouse]
drag_modifier = "super"   # рух/розмір вікон мишею (замовчування: alt)
focus_follows_mouse = true # наведення на вікно дає йому фокус (замовчування: true)
```

Тоді `super` у біндах означає Alt у вкладеному режимі та Super у нативній сесії.

### Миша

- **Сенсорний екран**: дотик дає вікну фокус або закриває меню; програми бачать усі пальці.
- **Наведення** на вікно: фокус без підняття (`focus_follows_mouse`).
- **Клік** по вікну: фокус і підняття нагору.
- **alt + перетягування ЛКМ** по плитці: витягнути її з розкладки. Вона стає
  назад там, де її відпустили: ліворуч, праворуч, над або під плиткою під
  вказівником (перед нею або після неї в `master` і `grid`).
- **alt + перетягування ПКМ** по плитці: зсунути найближчі межі (лише `spiral`).
- **alt + перетягування ЛКМ** по плаваючому вікну: переміщення. Воно лишається
  плаваючим.
- **alt + перетягування ПКМ** по плаваючому вікну: зміна розміру (біля
  краю зміна починається з цього краю, інакше з правого нижнього кута;
  мінімум 50×50).
- Поки триває перетягування/зміна розміру, події вказівника лише
  композиторні — клієнт не бачить ні руху, ні кліків під час захоплення.

### Стани вікон

Клієнти можуть просити maximize / fullscreen / minimize через
`xdg_toplevel`; sora застосовує їх (розгорнуте плаваюче вікно заповнює зону між
панелями, тайл лишається у своєму тайлі; fullscreen займає весь вихід разом із
панелями, вище лишаються тільки overlay-шари й лаунчери; згорнуті вікна
приховані й не отримують ввід) і
віддзеркалює прапорці в таскбари через
`zwlr_foreign_toplevel_management_v1`.

## IPC

Сокет: `$XDG_RUNTIME_DIR/sora.sock` (резервний `/tmp/sora.sock`). Один
текстовий рядок вхід — один рядок відповідь. `sora-cli`
передає свої аргументи як є:

| Команда | Відповідь | Значення |
| --- | --- | --- |
| `sora-cli workspaces` | `active=N count=M` | Активний і загальна кількість воркспейсів |
| `sora-cli tags` | `tags active=N occupied=... layout=... count=M` | Активний тег, зайняті теги, поточна розкладка й загальна кількість |
| `sora-cli keyboard [next]` | `keyboard layout=ua index=N caps=on\|off name=...` | Розкладка клавіатури та Caps Lock; `keyboard next` перемикає розкладку |
| `sora-cli workspace N` / `tag N` | `ok` | Перемкнутись на воркспейс/тег `N` (0-базований) |
| `sora-cli movetoworkspace N` / `movetotag N` | `ok` | Перемістити фокусне вікно на воркспейс/тег `N` |
| `sora-cli layout [spiral\|master\|grid\|next]` | `layout <name>` | Запитати або змінити розкладку активного воркспейсу |
| `sora-cli focus next` / `prev` | `ok` | Цикл фокуса (синоніми: `r`/`l`, `p`) |
| `sora-cli togglefloating` | `ok` | Перемкнути плаваючий режим |
| `sora-cli togglepin` | `ok` | Тримати фокусне вікно на кожному воркспейсі |
| `sora-cli close` | `ok` | Закрити фокусне вікно |
| `sora-cli activewindow` | `title WxH` | Інфо про фокусне вікно (`none`, якщо немає) |
| `sora-cli lock` | `ok` / `error: ...` | Запустити або перезапустити локер (ніколи не розблоковує) |
| `sora-cli output [НАЗВА]` | `output name=eDP-1 size=… scale=… refresh=… rates=…` | Дисплей (без назви — поточний) і його частоти |
| `sora-cli zoom [in\|out\|off\|N]` | `zoom 2.00` | Збільшення довкола вказівника |
| `sora-cli outputs` | `[{"name":"eDP-1","workspace":0,"focused":true,"x":0,…}]` | Усі екрани як JSON, зліва направо |
| `sora-cli focusoutput [next\|prev\|НАЗВА]` / `movetooutput …` | `ok` / `error: …` | Перейти на інший екран / забрати туди вікно |
| `sora-cli theme` | `theme mode=auto scheme=dark` | Режим теми і яка вона зараз |
| `sora-cli reload` | `ok` / `error: …` | Перечитати налаштування і показати помилку |
| `sora-cli lockstatus` | `unlocked` / `locked` / `locked no-locker` | Стан блокування |
| `sora-cli overview [on\|off\|toggle]` | `ok` | Усі воркспейси одразу |
| `sora-cli windows` | список JSON | Усі вікна від найнижчого: id, назва, програма, воркспейс, місце, стан |
| `sora-cli focuswindow ID` | `ok` | Перейти до вікна з `windows` |
| `sora-cli awake [on\|off\|toggle]` | `awake on\|off` | Стримати все з `[idle]` |
| `sora-cli nightlight [on\|off\|auto\|toggle]` | `nightlight mode=… on=… temperature=…` | Теплі кольори |
| `sora-cli gamemode [on\|off\|toggle]` | `gamemode on\|off` | Без ефектів і без сну |
| `sora-cli screen [on\|off\|toggle]` | `screen on\|off` | Дисплей; будь-яке введення його вмикає |
| `sora-cli exit` | `ok` | Вийти з sora |
| `sora-cli version` | `sora X.Y.Z` | Версія |
| `subscribe` | потік подій | Довготривалий потік змін стану |

Будь-яка програма може говорити з сокетом напряму (звичайний unix-сокет,
один запит на з'єднання). Запит `subscribe` перемикає з'єднання в потік
подій: одразу надсилаються поточні рядки `workspace active=N count=M`,
`tags active=N occupied=... layout=... count=M`, `activewindow <info>` і
`keyboard ...`, далі —
рядок щоразу, коли якесь із значень змінюється (без опитування).

## Розробка та тестування

```sh
cargo fmt
cargo clippy --all-targets
cargo test                     # юніт-тести (розкладка, конфіг, IPC, стан, рендеринг)
node shell/tests/ics.test.mjs
```

Гейт конформансу wlcs (потрібен попередньо зібраний
[wlcs](https://github.com/canonical/wlcs)):

```sh
WLCS_BIN=/path/to/wlcs bash crates/sora-wlcs/conformance/run.sh
```

Він запускає справжній бінарник `sora` під **безголовим cage-батьком**,
ганяє офіційний конформанс-сьют Wayland проти нього і порівнює невдачі з
`crates/sora-wlcs/conformance/expected-failures.txt` (кожен запис несе
письмове обґрунтування; застарілі записи позначаються). Останній повний
прогін (альфа 0.1): **121 пройдено, 5 очікуваних невдач, exit 0**. Ваша сесія ніколи не
зачіпається.

CI (GitHub Actions) ганяє fmt, clippy з `-D warnings`, збірку і тести на
кожен push.

## Відомі обмеження (Альфа 0.3)

- **Один GPU**: дисплеї на другій відеокарті лишаються темними. Кілька дисплеїв на
  одній карті підтримуються, але на справжньому обладнанні не перевірені.
- **Без вбудованого порталу демонстрації екрана**: захоплення працює через
  `wlr-screencopy`, але для PipeWire-демонстрації потрібен зовнішній портал
  (наприклад, `xdg-desktop-portal-wlr`). XWayland реалізовано.
- **`xdg-decoration` лише серверний**: sora надає
  `zxdg_decoration_manager_v1` і завжди відповідає `Mode::ServerSide`
  (єдина декорація — тонка SDF-рамка). Клієнти без підтримки протоколу
  можуть усе ще малювати власні заголовки.
- **Масштаб** типово береться від батьківської сесії (вкладено) або дорівнює 1.0
  (нативно); змінюється через `scale` у `[[monitor]]`.
- Тести конформансу вказівника (синтетична інжекція) не покриті —
  потрібен uinput або внутрішньо-процесний harness.

### Усунення несправностей

- **Термінал відкривається розгорнутим замість тайлингу**: перевірте
  власний кеш станів термінала (kitty: `~/.cache/kitty/main.json` →
  `"window-state"`). Застарілий запис `"maximized"` відновлюється при
  кожному старті.
- **Клієнти не з'являються**: їх треба направити на сокет sora —
  `WAYLAND_DISPLAY=sora-0 <app>`.
- **Налагодження**: `RUST_LOG=sora=debug sora` логує ввід, layout і IPC.

## Внесок

Баг-репорти та пул-реквести вітаються. Дотримуйтесь робочого процесу:
`cargo fmt` + `cargo clippy` + `cargo test` — чисто перед подачею; для
змінень, видимих протоколу, перезапустіть гейт wlcs. Commit-повідомлення
англійською; опубліковану історію не ребейсіть.

## Ліцензія

MIT — див. [LICENSE](../LICENSE).