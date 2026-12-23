<div align="center">

<h1>空 sora</h1>

<p>Un compositor de Wayland en mosaico (tiling) con animaciones, escrito en Rust sobre <a href="https://github.com/Smithay/smithay">smithay</a>.<br><em>sora</em> (空) significa «cielo» en japonés.</p>

<p>
<a href="https://github.com/navik677/sorawm/actions/workflows/ci.yml"><img src="https://github.com/navik677/sorawm/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/navik677/sorawm/releases/latest"><img src="https://img.shields.io/badge/release-0.3.0%20alpha-fe8019.svg" alt="0.3.0 alpha"></a>
<a href="../LICENSE"><img src="https://img.shields.io/badge/license-MIT-fabd2f.svg" alt="MIT"></a>
</p>

<p><a href="../README.md">English</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <b>Español</b></p>

<p><a href="#instalar">Instalar</a> · <a href="#configuración">Configuración</a> · <a href="#ipc">IPC</a> · <a href="../CHANGELOG.md">Cambios</a></p>

<img src="assets/demo.webp" alt="Grabado en sora 0.2.0 con la configuración Gruvbox y la barra Quickshell incluidas." width="100%">

<sub>Grabado en sora 0.2.0 con la configuración Gruvbox y la barra Quickshell incluidas. <a href="https://github.com/navik677/sorawm/releases/download/v0.2.0/sora-0.2-demo.mp4">Vídeo en calidad completa (1080p, 60 fps)</a></sub>

</div>

> **⚠️ Alpha 0.3** — software temprano: espera bugs, aristas ásperas y cambios
> incompatibles. Funciona como sesión nativa (`sora --drm`) o anidado en una
> ventana. El backend nativo solo se ha probado en un portátil.

## Capturas

<table>
<tr><td width="50%"><img src="assets/spiral.webp" alt="Spiral (dwindle)"><br><sub>Spiral (dwindle)</sub></td><td width="50%"><img src="assets/master.webp" alt="Master"><br><sub>Master</sub></td></tr>
<tr><td width="50%"><img src="assets/grid.webp" alt="Grid"><br><sub>Grid</sub></td><td width="50%"><img src="assets/floating.webp" alt="Ventana flotante"><br><sub>Ventana flotante</sub></td></tr>
</table>

## Objetivo

- **Una experiencia de mosaico fluida sobre Wayland puro**: disposición
  espiral dwindle, master y grid, espacios de trabajo, atajos rápidos y animaciones
  suaves — diseñado para Wayland desde el principio, sin costumbres de
  X11 pegadas después.
- **El compositor como núcleo**: sora implementa únicamente el núcleo de
  gestión de ventanas. Las barras, lanzadores, pantallas de bloqueo y
  barras de tareas son *módulos de shell externos* (p. ej. configs de
  [Quickshell](https://quickshell.outfoxxed.me/)) acoplados mediante
  protocolos Wayland estándar y un socket IPC sencillo basado en líneas.
- **La corrección de protocolos primero**: un gate de conformidad wlcs
  ejecuta el compositor real contra el suite oficial de tests de Wayland,
  con una lista de excepciones explícita y justificada para los pocos
  tests que sora falla a propósito.
- **Una base de código legible**: crates pequeños, un motor de disposición
  puro con tests unitarios y un `HANDOFF.md` que registra cada decisión de
  diseño y su justificación.

## Características

### Mosaico y ventanas
- Tres disposiciones por espacio de trabajo: espiral dwindle
  (predeterminada), master (ventana maestra grande + columna apilada) y
  grid; se cambian por IPC o atajo
- Espacios de trabajo/etiquetas con animación de cambio suave (carrusel)
- Ventanas flotantes: alternar, arrastrar con el puntero, redimensionar
  desde los bordes, orden z y foco
- Apariencia configurable: gaps internos/externos, esquinas redondeadas,
  bordes finos activo/inactivo, opacidad y desenfoque Dual Kawase
- Foco e intercambio por orden o por dirección, tamaño desde el teclado, giro de
  la división, pseudomosaico y un espacio especial (superpuesto)
- Estados de ventana: maximizar / pantalla completa / minimizar pedidos por
  el cliente (las peticiones `xdg_toplevel` se honran y se reflejan en las
  barras de tareas)
- Vista de todos los espacios, ventanas fijadas, varias pantallas, gestos del touchpad y ampliación

### Shells e integración
- Layer-shell (`zwlr_layer_shell_v1`) con zonas exclusivas (las barras
  reservan espacio; el área útil se recalcula dinámicamente cuando una barra
  aparece, cambia de tamaño o se cierra, escalando y ajustando las ventanas
  en mosaico y flotantes)
- Top levels externos de ambas variantes:
  `ext_foreign_toplevel_list_v1` y
  `zwlr_foreign_toplevel_manager_v1` (shells estilo wlroots como
  Quickshell)
- Gestión de salidas: `wl_output` v4 + `zxdg_output_manager_v1` v3,
  escala fraccionaria heredada de la sesión padre (HiDPI)
- Bloqueo de sesión: servidor `ext_session_lock_v1` (las pantallas de
  bloqueo se dibujan por encima de todo; si el bloqueador falla, la sesión
  sigue bloqueada y se puede reiniciar con un atajo)
- Inhibición y notificación de inactividad: `zwp_idle_inhibit_manager_v1`
  y `ext_idle_notify_v1`
- Portapapeles y activación: `wl_data_device`, selección primaria
  (`zwp_primary_selection_device_manager_v1`), `zwlr_data_control_v1` y
  `ext_data_control_v1` para gestores de portapapeles, tokens de
  `xdg_activation_v1`
- HiDPI y cursores: `wp_fractional_scale_v1`, `wp_viewporter`,
  `wp_cursor_shape_v1`
- Captura de pantalla: `zwlr_screencopy_v1` (shm) — compatible con `grim`,
  grabadoras y `xdg-desktop-portal-wlr`
- XWayland: `Xwayland` se inicia automáticamente, las ventanas X11 entran
  en el mismo mosaico/flotantes y barras de tareas, y `DISPLAY` se exporta
  a autostart y comandos lanzados por atajos; portapapeles y selección
  primaria se sincronizan entre Wayland y X11
- Socket de control IPC + front-end `sora-cli` con flujo de eventos `subscribe`

### Renderizado
- Pipeline de renderizado GLES propio con seguimiento de daños (damage)
- Animaciones a la frecuencia de la pantalla para ventanas, capas, espacios de
  trabajo, bordes y foco, cada una con su estilo y su curva (muelle o bezier)
- Esquinas redondeadas, bordes SDF activo/inactivo, sombras flotantes y
  desenfoque Dual Kawase detrás de ventanas/capas translúcidas
- Apariencia configurable en `[appearance]` (recarga en caliente)

### Ingeniería
- Configuración TOML con recarga en caliente
  (`~/.config/sora/config.toml`)
- Tests unitarios del motor de disposición y del analizador de configuración
- Gate de conformidad wlcs bajo un padre cage sin interfaz (headless):
  nunca toca tu sesión
- CI en GitHub Actions: fmt + clippy (`-D warnings`) + compilación + tests

## Estado — Alpha 0.3

El mosaico, la entrada, el renderizado, las animaciones, la integración de
shells y la sesión DRM nativa funcionan. Los cambios desde 0.2 están en el
[registro de cambios](../CHANGELOG.md) (en inglés).

La última ejecución completa de wlcs se hizo con la alpha 0.1: **121 tests
superados + 5 fallos esperados** (en la lista de excepciones con justificación
escrita). No se ha repetido desde entonces.

Aún sin implementar: multi-GPU y un portal integrado para compartir pantalla. Varias
pantallas y su conexión en caliente funcionan en modo anidado y en los tests, pero no se
han probado con pantallas reales.

`HANDOFF.md` registra el diario completo de decisiones, el comportamiento
verificado y las limitaciones conocidas; `STATUS.md`, el trabajo pendiente.

## Arquitectura

```
crates/
  sora/                 el compositor
    main.rs             configuración de calloop y fuentes de eventos
    app.rs              estado compartido, ciclo, recarga, autostart
    drm.rs              sesión nativa: DRM/KMS, libinput, libseat
    input.rs            puntero/teclado, atajos, lanzamiento de comandos
    actions.rs          foco/intercambio direccional, tamaño, espacio especial
    render.rs           escena GLES, esquinas, bordes, sombras, blur
    drag.rs             mover y redimensionar ventanas con el ratón
    state.rs            manejadores de protocolos, mapa de ventanas, foco
    layout.rs           motor puro de disposición: spiral/master/grid (sin wayland)
    effects.rs          configuración [animations], estilos y curvas (puro)
    anim.rs             ejecuta las animaciones: muelles, beziers, últimas imágenes
    session_lock.rs     propiedad de ext-session-lock, reinicio del bloqueador
    xwayland.rs         Xwayland y ventanas X11
    screencopy.rs       zwlr-screencopy (grim, wf-recorder)
    night.rs            luz nocturna
    idle.rs             [idle]: bloqueo, apagado de pantalla, suspensión
    zoom.rs             amplía la pantalla alrededor del puntero
    screens.rs          varias pantallas
    overview.rs         vista de todos los espacios
    gestures.rs         gestos del touchpad
    idle_notify.rs      ext-idle-notify
    zwlr_toplevel.rs    servidor zwlr-foreign-toplevel
    ipc.rs              interfaz de control por socket unix
    config.rs           configuración TOML (atajos, monitores, entrada, reglas, ...)
    test_support.rs     cliente Wayland headless para tests
  sora-cli/             cliente IPC delgado (`sora-cli workspaces`, …)
  sora-lock/            la pantalla de bloqueo, cliente ext-session-lock aparte
  sora-config/          the config in its layers; `sora-config` writes overrides.toml
  sora-wallpaper/       cambia el fondo y deriva de él el tema de colores
  sora-wlcs/            arnés del gate de conformidad wlcs
  test-client/          sondas de protocolo: --lock, --toplevels, --inhibit
packaging/              instalador, sesión de inicio, preferencias de portales
shell/                  sora-shell: barra, lanzador, paneles ocultos, avisos
presets/                clyde, gruvbox, ascii-cyber
examples/
  quickshell-sora-demo/ barra inferior Gruvbox/ámbar y OSD (Quickshell)
  quickshell-sora-wallpaper/ el selector de fondos (`sora-wallpaper pick`)
  config.gruvbox.toml   configuración a juego, instalada por defecto
```

Flujo de datos: los eventos de teclado/puntero llegan de winit (anidado) o
libinput (nativo), se despachan a través de la maquinaria de entrada de smithay hacia `state.rs`,
que posee el mapa de ventanas y pregunta al motor puro `layout.rs` dónde
colocar las ventanas. Los clientes ven un compositor Wayland conforme a los
estándares; los shells ven top levels externos + el socket IPC. Nada
propio del shell se compila dentro.

## Compilación

### Requisitos

- Linux; funciona anidado en una sesión Wayland/X11 existente (winit) y de forma
  nativa sobre DRM/KMS + libinput mediante libseat/logind (`--drm`)
- Para la sesión nativa: una TTY activa o un gestor de inicio, y una GPU con KMS
- Rust estable reciente (edition 2024 → Rust **1.88+**; desarrollado con
  1.100)
- Bibliotecas del sistema (Fedora):

```sh
sudo dnf install rust cargo gcc pkgconf-pkg-config \
  wayland-devel libxkbcommon-devel libinput-devel \
  libseat-devel mesa-libgbm-devel mesa-libEGL-devel mesa-libGL-devel \
  libdrm-devel systemd-devel pam-devel
```

Debian/Ubuntu (Rust desde [rustup](https://rustup.rs) si el del repositorio es más antiguo):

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

### Dependencias de ejecución

Obligatorio: un controlador de GPU con EGL y OpenGL ES (Mesa) y las bibliotecas
anteriores. La sesión nativa necesita además logind o `seatd`. Lo demás es
opcional; `packaging/install.sh` indica la mayor parte de lo que falta.

| Programa | Para qué |
| --- | --- |
| `Xwayland` | aplicaciones X11 |
| `quickshell` | `sora-shell`, la barra de demostración, el selector de fondos |
| `cliphist`, `wl-clipboard`, `wf-recorder` | historial del portapapeles y grabación en `sora-shell` |
| `swaylock` | otra pantalla de bloqueo en lugar de `sora-lock` (o `hyprlock`, `gtklock`, `waylock`) |
| `kitty` / `foot` | terminal, `alt+enter` (o `alacritty`, `wezterm`, `xterm`) |
| `swaybg` | fondo de pantalla (`sora-wallpaper`) |
| `ffmpeg` | vídeos como fondo |
| `grim` | capturas, `print` |
| `wpctl` (WirePlumber) | teclas de volumen y la barra |
| `brightnessctl` | teclas de brillo |
| `wl-clipboard`, `cliphist` | historial del portapapeles |
| `playerctl` | teclas multimedia |
| `cava`, `songrec` | el sonido en barras; qué canción suena |
| `translate-shell`, `ddcutil`, `wvkbd` | traducciones, brillo de otras pantallas, teclado en pantalla |
| `nmcli` (NetworkManager) | nombre de la red en la barra |
| `xdg-desktop-portal-wlr` | compartir pantalla |

### Compilar

```sh
cargo build            # debug → target/debug/sora
cargo build --release  # → target/release/sora
```

### Instalar

```sh
packaging/install.sh
```

Un solo paso: compila los binarios release, instala `sora`, `sora-cli`,
`sora-lock`, `sora-wallpaper`, `sora-shell` y `sora-session` en `/usr/local/bin` (pide `sudo`), añade el servicio
PAM `/etc/pam.d/sora-lock`, registra la sesión **sora**
para los gestores de inicio (SDDM, GDM, interfaces de greetd) y crea la
configuración y la barra Gruvbox/ámbar por defecto en `~/.config`; nunca
sobrescribe archivos existentes. También indica qué programas opcionales
faltan (barra, lanzador, terminal).

Después cierra la sesión y elige **sora**, o ejecuta `exec sora-session` en una
TTY. `packaging/install.sh --uninstall` elimina los archivos del sistema;
`--help` describe `--prefix`, `--destdir` (para empaquetadores) y `--no-build`.

## Ejecución

### Anidado (desarrollo y prueba)

```sh
sora                    # o ./target/debug/sora
```

Aparece una ventana dentro de tu sesión actual. Apunta los clientes hacia
ahí:

```sh
WAYLAND_DISPLAY=sora-0 foot
WAYLAND_DISPLAY=sora-0 kitty
```

Los registros usan `info` por defecto; cámbialo con `RUST_LOG`, p. ej.
`RUST_LOG=sora=debug`.

En `packaging/sora.desktop` hay una entrada de escritorio para pruebas
anidadas.

### Sesión nativa (DRM/KMS + libinput)

```sh
sora --drm            # o SORA_BACKEND=drm sora
```

Debe iniciarse desde un login activo en TTY (o un gestor de sesiones), no
desde dentro de una sesión gráfica existente. Los gestores de inicio arrancan
el envoltorio `sora-session`: crea la configuración de usuario que falte,
prepara el entorno de la sesión y registra en
`~/.local/state/sora/session.log` (sesión anterior: `session.log.old`).

```sh
exec sora-session     # desde una TTY; `exec` para que salir de sora cierre el login
```

greetd con tuigreet: `tuigreet --sessions /usr/share/wayland-sessions`, o
directamente `command = "sora-session"`. `ctrl+alt+F1`…`F12` cambian de terminal
virtual.

Multi-GPU aún no está implementado, varias pantallas están sin probar, y el
backend nativo solo se ha probado en un portátil (2880×1800, 120 Hz): conserva
otra sesión instalada.

### Pantalla de bloqueo

`ctrl+alt+l` o `sora-cli lock` inicia `sora-lock`, la pantalla de bloqueo incluida
en sora: reloj, fecha, campo de contraseña, distribución de teclado activa y una
línea de estado (contraseña incorrecta, Bloq Mayús). `Esc` vacía el campo. Los
ajustes de `[lock]` se leen en cada bloqueo:

| Clave | Significado |
| --- | --- |
| `show_clock` | el reloj |
| `show_date` | la fecha |
| `show_input` | el campo de contraseña; sin él también se puede escribir |
| `show_layout` | la distribución junto al campo |
| `show_status` | la línea de estado |
| `fingerprint` | un dedo conocido por `fprintd` también desbloquea; requiere `/etc/pam.d/sora-lock-fingerprint` |
| `language` | `en`, `uk`, `es`, `ja`, `de`, `fr`, `pl`; por defecto, el idioma del sistema |
| `background` | una imagen (PNG, JPEG, WebP) o un color; por defecto, el fondo de pantalla |
| `text_color`, `input_color`, `accent_color`, `error_color` | `"#rrggbb"` o `"#rrggbbaa"` |
| `font` | familia tipográfica |
| `command` | usar otro cliente `ext-session-lock-v1`; las claves anteriores dejan de tener efecto. `""` desactiva el bloqueo |

Todas las claves `show_*` son `true` por defecto. Sin `command`, sora inicia el
primero instalado de `sora-lock`, `swaylock`, `hyprlock`, `gtklock` y `waylock`.
La contraseña la comprueba el servicio PAM `sora-lock` o, si falta, `swaylock` o
`login`; sin ninguno, `sora-lock` no bloquea, porque nadie podría desbloquear.

La pantalla de bloqueo empieza siempre con la **primera** distribución de
`[input.keyboard] layout`, así que pon primero la que usas para tu contraseña.
Allí se puede cambiar de distribución como siempre; al desbloquear vuelve la
anterior.

Si el bloqueador falla, la sesión **sigue bloqueada** en una pantalla rojo
oscuro, como exige el protocolo. Pulsa `ctrl+alt+l` para iniciarlo de nuevo (ahí
este atajo funciona siempre, aunque no esté en tus atajos), o ejecuta
`sora-cli lock` desde otra TTY o por SSH. Solo un bloqueador puede desbloquear
la sesión.

### Suspensión y bloqueo por inactividad

Segundos sin entrada; 0 o sin la clave, nunca (por defecto):

```toml
[idle]
lock = 600
screen_off = 660
screen_off_locked = 60    # en lugar de screen_off, ya bloqueada
suspend = 1800
suspend_on_ac = false     # también con el cargador conectado
```

Lo hace sora misma; no hacen falta `swayidle` ni `hypridle`. Un vídeo en marcha lo
retiene, igual que `sora-cli awake on` (AWAKE en el panel derecho). También está en los
ajustes, en SLEEP & NIGHT.

En una sesión nativa, `sora-sleep-lock` bloquea la pantalla **antes** de suspender, sea
quien sea quien lo pida: la tapa, el botón de encendido o `systemctl suspend`. También
funciona `loginctl lock-session`. Requiere `gdbus` (glib2).

### Luz nocturna

```toml
[night_light]
mode = "auto"             # on, off, auto (from … to)
temperature = 4000        # 1800 … 6500 K
from = "21:00"
to = "7:00"
```

Integrada, sin `wlsunset`; cambia poco a poco y las capturas conservan los colores
reales. `sora-cli nightlight toggle`, NIGHT LIGHT en el panel derecho o los ajustes. Con
`auto`, lo que cambies a mano vale hasta el siguiente cambio.

### Fondo de pantalla y tema de colores

```sh
sora-wallpaper pick        # carrusel de miniaturas con búsqueda
sora-wallpaper set FILE
sora-wallpaper random
sora-wallpaper restore     # la última elección; para [autostart]
```

Sobre la barra se abre un panel con el mismo marco que las ventanas (`[appearance]`)
y el escritorio muestra la imagen del centro y sus colores (salvo en los terminales). Escribe para buscar, muévete con las
flechas o la rueda y aplica con `Enter` o un clic; `Ctrl+R` elige una imagen al azar y `Esc` cierra. En la
configuración incluida son `alt+w` (elegir) y `alt+shift+w` (al azar). Admite
JPEG, PNG y WebP, y también mp4, webm, mkv, mov y GIF: `swaybg` dibuja las imágenes;
`quickshell` reproduce los vídeos (sin sonido) y muestra el panel. Los vídeos necesitan
`ffmpeg` y Qt 6 Multimedia. Los decodifica la tarjeta gráfica si su controlador tiene el
códec (`vainfo` los enumera; VP9 y AV1 suelen funcionar, H.264 a menudo necesita otro
paquete). Se detienen mientras una ventana a pantalla completa los tapa. Para empezar
con un vídeo, ponga `default = "~/Videos/loop.webm"` en `[wallpaper]`.

Los colores del escritorio siguen a la imagen: bordes de ventana, barra de
demostración, indicadores y `sora-lock`, que además muestra el fondo si no se
define `[lock] background`. El tema es siempre oscuro y el texto, legible.

```toml
[wallpaper]
directory = "~/Pictures/Wallpapers"
default = "~/Pictures/wallpaper.png"   # hasta que elijas algo
theme = true                           # false: cambiar solo la imagen
on_change = "dunstctl reload"          # opcional; $WALLPAPER es la imagen
```

Archivos generados, reescritos en cada cambio:

| Archivo | Uso |
| --- | --- |
| `~/.config/sora/theme.toml` | colores que sora y `sora-lock` leen por encima de `config.toml`; bórralo para recuperar los tuyos |
| `~/.config/sora/theme/kitty.conf` | `include ~/.config/sora/theme/kitty.conf`; las ventanas abiertas cambian al instante |
| `~/.config/sora/theme/fuzzel.ini` | `include=~/.config/sora/theme/fuzzel.ini` al principio de `fuzzel.ini`, sin sección `[colors]` propia |
| `~/.config/sora/theme/foot.ini`, `alacritty.toml`, `ghostty` | los demás terminales; las ventanas abiertas cambian al momento |
| `~/.config/sora/theme/gtk.css` | programas GTK 3 (mejor con `adw-gtk3`) y GTK 4, desde su próximo inicio |
| `~/.config/sora/theme/qt5ct.conf`, `qt6ct.conf` | esquemas de color para qt5ct y qt6ct; requiere `QT_QPA_PLATFORMTHEME=qt6ct` |
| `~/.config/sora/theme/dunstrc` | `dunstctl reload ~/.config/dunst/dunstrc ~/.config/sora/theme/dunstrc` en `on_change` |
| `~/.config/sora/theme/colors.json` | para barras y scripts |

`sora-wallpaper apps` muestra los programas que pueden usarlos, `sora-wallpaper apps on foot` añade la
línea a la configuración de uno y `apps off foot` la quita. El archivo anterior queda al lado como
`.before-sora`. Los botones de Settings > COLOURS & FONT hacen lo mismo.

### Claro y oscuro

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

Todas las líneas son opcionales. Sin `theme_mode` los colores son oscuros y siguen al
fondo, y sora no toca otros programas. Con él, sora cambia a la vez los colores, el
fondo y el ajuste de escritorio `color-scheme` (GTK y, mediante xdg-desktop-portal, Qt
y los navegadores; los temas GTK 3 `NOMBRE` y `NOMBRE-dark` se intercambian). Ese
ajuste se comparte con sus otras sesiones. Un fondo elegido mientras hay `light` o
`dark` vale solo para esa mitad. `[palette.light]` y `[palette.dark]` fijan colores
concretos: `background`, `surface`, `outline`, `muted`, `foreground`, `accent`,
`accent_dim`, `alert` y de `color0` a `color15` para terminales.

Se cambia con `sora-shell toggle theme`, en la barra lateral derecha o con
`sora-config set appearance.theme_mode auto`.

### Pantallas táctiles

```toml
[input.touch]
enabled = true
transform = "normal"       # 90, 180, 270, flipped, flipped-90, ...
```

Omita `transform` salvo que los toques caigan en otro sitio porque el panel está girado
respecto a la imagen (sora no gira la imagen). En `sora-shell`, deslizar desde el borde
izquierdo o derecho abre esa barra lateral, deslizar hacia abajo desde el tercio central
del borde superior abre el panel superior, y un toque fuera cierra lo que esté abierto.

### Preajustes

```sh
sora-cli preset list
sora-cli preset apply gruvbox     # clyde, gruvbox, ascii-cyber
sora-cli preset save my-rice      # el aspecto actual como preajuste nuevo
sora-cli preset reset             # como dice config.toml
```

Un preajuste es una carpeta en `~/.config/sora/presets/` con un `preset.toml`:
`[appearance]` (bordes, radio, opacidad, desenfoque, separaciones), `[shell]` `font` y
`opacity`, `[palette.dark]`, `[palette.light]` y `[wallpaper]` `dark` y `light` con
archivos de la carpeta. Sin fondo se queda el suyo. `presets/gruvbox` del repositorio es
un ejemplo. Un preajuste solo cambia el aspecto: todo lo demás, sobre todo las órdenes,
se ignora. Puede traer `kitty.conf`, `btop.theme` y `fastfetch.jsonc` (o
`kitty-light.conf`, ...); sin ellos sora crea los archivos a partir de los colores:

| Archivo | Uso |
|---|---|
| `~/.config/sora/theme/kitty.conf` | `include ~/.config/sora/theme/kitty.conf`, cambia al momento |
| `~/.config/sora/theme/btop.theme` | `color_theme` en `btop.conf`, con la ruta completa; se lee al iniciar btop |
| `~/.config/sora/theme/fastfetch.jsonc` | `fastfetch -c ~/.config/sora/theme/fastfetch.jsonc` |

### La ventana de ajustes

`sora-shell toggle settings`, SETTINGS en la barra lateral derecha o «Sora Settings» en el
lanzador: preajustes, claro y oscuro, fondo, esquinas, separaciones, opacidad y
desenfoque; frecuencia y escala de la pantalla, panel táctil, ratón y pantalla táctil;
paneles, tiempo e IA; y todos los atajos, que se pueden cambiar de teclas. Todo se aplica
al momento y se guarda en `overrides.toml`; ↺ vuelve a lo que dice `config.toml`. La
frecuencia de la tarjeta de IA es `[shell] ai_interval` (15) y `ai_limits_interval` (300),
en segundos.

La ventana también sirve para crear un aspecto propio: BAR tiene posición, estilo,
etiquetas, tamaño y orden de todo lo que hay en la barra; COLOURS & FONT, los colores de
claro y oscuro y la fuente; APPEARANCE, mosaico y animaciones. SAVE AS PRESET lo guarda
todo. En el archivo:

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

[shell.dock]             # programas fijados y en marcha; también el módulo de barra `tasks`
show = "never"           # auto: en el borde inferior; always: siempre
size = 40
pinned = "firefox foot"  # id de escritorio; clic derecho en un icono lo fija
```

### Cambiar ajustes desde programas: overrides.toml

`config.toml` es suyo: ningún programa lo escribe. `sora-config set CLAVE VALOR` y los
botones de `sora-shell` escriben `~/.config/sora/overrides.toml`, con el mismo formato
y prioridad sobre `config.toml`. Las tablas se combinan clave a clave, `[[monitor]]` por
`name`, y un `[[bind]]` sustituye al que tiene las mismas teclas (`action = "none"` lo
quita). Borre una línea o el archivo para volver atrás; la versión anterior queda en
`overrides.toml.bak`.

### El shell: sora-shell

Un escritorio completo para sora hecho con [Quickshell](https://quickshell.outfoxxed.me/):
barra, lanzador, notificaciones, indicadores, menú de sesión y tres paneles
ocultos. Los marcos siguen `[appearance]` y los colores, el fondo de pantalla.

**Deja el puntero medio segundo en el borde de la pantalla** para abrir un panel; se cierra al
salir de él. Arriba, en el tercio central del borde: reloj, calendario, música, tiempo.
Izquierda: carga del sistema, tráfico de red, programas más activos, AI. Derecha: Wi-Fi, Bluetooth,
VPN, luz nocturna, perfil de energía, no molestar, no dormir, modo juego, modo avión, grabación,
volumen (también de cada programa), dispositivos, micrófono, brillo, notificaciones.
Abierto con un clic en la barra o una tecla, el panel queda hasta Esc o un clic fuera.

```toml
[autostart]
exec-once = ["sora-shell", "wl-paste --watch cliphist store"]

[shell]
edges = true      # abrir los paneles en los bordes de la pantalla
city = ""         # tiempo; consulta open-meteo.com solo si hay una ciudad
lyrics = false    # true: pide a lrclib.net la letra de la canción que suena
battery_suspend = 3   # porcentaje, con batería; 0: nunca
calendars = ""    # archivos ics, carpetas, direcciones https: "~/.calendars, https://..."
translate_to = "" # p. ej. es; vacío: el idioma del sistema
desktop_clock = "none"   # reloj sobre el fondo: center, top-left, ... bottom-right
# El chat: cualquier servidor con el protocolo de OpenAI. Vacío: OpenRouter si hay
# openrouter_key_file; si no, el servidor de ai_url.
chat_url = ""     # p. ej. http://127.0.0.1:11434/v1
chat_model = ""   # p. ej. llama3.2; OpenRouter elige si falta
# chat_key_file = "~/.config/chat.key"
ai_url = ""       # dirección que responde mientras funciona el servidor de modelos, p. ej. .../health
# openrouter_key_file = "~/.config/openrouter.key"   # muestra el saldo
```

Un módulo propio para la barra: su texto es la última línea que escribe una orden. Pon su
nombre en un grupo de `[shell.bar]` o añádelo en Settings > BAR. Sin `interval` la orden sigue
en marcha y cada línea nueva se muestra al momento.

```toml
[shell.module.updates]
command = "dnf -q check-update | grep -c ."
interval = 3600          # segundos
word = "UPD"             # e `icon`, para la barra con iconos
click = "kitty -e sudo dnf upgrade"
```

Con `lyrics = true` el panel superior muestra la letra sincronizada de la canción; un
clic en una línea salta allí. Un archivo `.lrc` junto a una canción local se usa sin
consultar a nadie.

Si tu configuración tiene `[animations.layer_open]` o `layer_close`, añade esta regla;
sin ella sora mueve los paneles por segunda vez:

```toml
[[layer_rule]]
namespace = "sora-shell-*"
animate = false
```

La tarjeta AI de la izquierda muestra si funciona el servidor de modelos de `ai_url`
(cada 15 segundos, con aviso cuando cambia; `ai_name` sustituye el nombre) y los tokens
de hoy de Claude Code y opencode según sus registros locales, sin lecturas de caché. La
hora de reinicio de Claude es una estimación: los límites de las suscripciones no se
publican. Requiere `python3` y `curl`.

`sora-shell` también es el demonio de notificaciones: no inicies dunst ni mako a la vez.
Las notificaciones sin descartar se guardan una semana en `~/.local/state/sora/notifications.json`, que
solo tú puedes leer; `[shell] notification_history = false` no guarda nada.

Para atajos: `sora-shell toggle PANEL` con `launcher`, `clipboard`, `emoji`, `calculator`, `web`, `commands`, `translate`, `top`, `dashboard`, `sidebar`, `session`, `keys`, `chat`, `desk`;
además `sora-shell bar`, `dock`, `keyboard`, `player`, `quiet`, `clear`, `record`, `close` y `snip`.

`sora-shell snip` congela la pantalla para elegir una parte: arrastra una región, haz clic en una ventana
o pulsa Enter para todo. La fila de abajo, o Tab, dice qué se hace con ella: `copy` (copia y guarda en
`~/Pictures/Screenshots`), `edit` (dibujar antes), `text` (requiere `tesseract`), `qr` (requiere
`zbarimg`), `record`, `colour`. También directamente: `sora-shell snip colour`; `snip window` y
`snip screen` no preguntan nada. `[shell] screenshots` es otra carpeta y `record_sound` es `none`,
`system` o `microphone`.

El lanzador encuentra programas, lo que ofrecen («Nueva ventana privada»), ventanas abiertas y las
órdenes de sora. `=` calcula, `;` busca en el portapapeles (Supr borra una entrada), `:` emoji, `>`
órdenes, `?` la web, con la dirección de `[shell] search`, y `@` traduce tras Enter (requiere
`translate-shell` o un modelo para el chat).

`calendars` se leen al abrir el panel superior; un punto marca los días con citas y un clic las muestra.
`alt+u` abre una lista de tareas, notas y un temporizador, guardados en
`~/.local/state/sora/desk.json`. Las pantallas externas tienen un control de brillo en el panel derecho
(requiere `ddcutil` y acceso a `/dev/i2c-*`). `sora-shell keyboard` muestra un teclado en pantalla
(requiere `wvkbd`).

### Con un shell (barra de demostración Quickshell)

```sh
cp -r examples/quickshell-sora-demo ~/.config/quickshell/sora-demo
WAYLAND_DISPLAY=sora-0 quickshell -c sora-demo
```

La demostración es una barra inferior cálida estilo Gruvbox/ámbar:
etiquetas a la izquierda (la activa resaltada, las ocupadas marcadas),
fecha/hora al centro (`04 Nov   23:20`) y CPU, MEM, BRI, VOL y WLAN a la
derecha. Habla con sora únicamente a través de `sora-cli` (sobrescribe la
ruta del binario con `SORA_CLI=/path/to/sora-cli`). Hay una configuración
cálida a juego en
[`examples/config.gruvbox.toml`](../examples/config.gruvbox.toml).

### Adaptar un shell de Quickshell existente

Las configuraciones mínimas de Quickshell (barra, reloj, widgets del
sistema, barra de tareas) pueden adaptarse a sora con cambios pequeños:

- **Funciona sin cambios**:
  - Barras, paneles y fondos mediante `zwlr_layer_shell_v1` (con
    `exclusiveZone` y callbacks `wl_surface.frame`).
  - Barras de tareas / listas de ventanas mediante `ToplevelManager`
    (`zwlr_foreign_toplevel_manager_v1` v3: título, app id, activación,
    estados y peticiones activate/close).
  - Módulos independientes del compositor (reloj, audio con
    PipeWire/WirePlumber, batería, NetworkManager, Bluetooth, MPRIS,
    notificaciones D-Bus e iconos de bandeja SNI).
- **Cambios necesarios en el shell**:
  1. Reemplazar el proveedor de espacios de trabajo específico de otro
     compositor por el flujo de eventos IPC (`sora-cli subscribe` emite
     `workspace active=N count=M`, `tags active=N occupied=... layout=... count=M`
     `keyboard ...` y `activewindow`) y el cambio mediante `sora-cli workspace N` / `tag N`
     (**base 0**).
  2. Reemplazar los widgets de ventana activa por `ToplevelManager`
     (basado en eventos, recomendado) o `sora-cli activewindow`, y las
     acciones de cierre/foco por `sora-cli` o peticiones `ToplevelHandle`.
  3. Desactivar el módulo de bloqueo de pantalla si usas Quickshell 0.3.1
     (su cliente incumple el orden estricto de configure de
     `ext-session-lock-v1` y smithay lo desconecta).
  4. Las vistas previas y widgets de captura funcionan mediante
     `zwlr_screencopy_v1` (implementado); el desenfoque, las esquinas
     redondeadas y los bordes los dibuja sora, así que el shell no necesita
     emularlos.
  5. En modo anidado, iniciar el shell con `WAYLAND_DISPLAY=sora-0`.
- **Limitaciones actuales** (registradas en `STATUS.md`):
  - Los popups/menús usan seat-grabs completos de pointer + keyboard para
    `xdg_popup` (cierre al clicar fuera, `Esc`, grabs anidados,
    `reposition_request`).
  - La barra de demostración incluida usa el flujo de eventos IPC `subscribe`
    (sin sondeo).
  - Las capas `Background`/`Bottom` se comprueban antes que las ventanas
    normales para eventos de puntero.

Conviene partir de una barra/shell ligera en lugar de una suite de
escritorio muy acoplada a otro compositor.

## Configuración

Archivo: `~/.config/sora/config.toml` — **se recarga automáticamente al
cambiar**. Las claves desconocidas se ignoran y los atajos desconocidos se
descartan con un aviso (un error tipográfico no puede romper tu mapa de
teclas). Sin archivo de configuración se aplican los valores por defecto.

### Ejemplo completo

Hay un ejemplo comentado listo para copiar en la raíz del repo:
[`config.example.toml`](../config.example.toml). Forma mínima:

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
speed = 1.0         # todas las animaciones a la vez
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
duration = 220      # milisegundos, solo bezier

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
gestures = true          # tres dedos a un lado: espacios; arriba: vista general
swipe_fingers = 3        # o 4
pinch = "sora-shell toggle launcher"   # tres dedos o más; "" para nada

[input.mouse]
natural_scroll = false
accel = 1.0

[[monitor]]
name = "*"          # coincide con la salida anidada NESTED-0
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
pinned = true       # flotante y en todos los espacios
width = 900
height = 600
opacity = 0.95

[[window_rule]]
app_id = "mpv"
workspace = 3

[[layer_rule]]              # barras, lanzadores, avisos
namespace = "sora-shell-*"  # exacto, o el principio y `*`
animate = false             # para programas que se mueven solos

# Pantalla de bloqueo para ctrl+alt+l / `sora-cli lock`.
[lock]
background = "~/Pictures/wallpaper.png"   # o un color
language = "es"            # en uk es ja de fr pl
show_date = false          # cada elemento se puede ocultar
# command = "swaylock"     # usar otro bloqueador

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
arg = 1             # índice de espacio de trabajo basado en 0
```

### Animaciones

Cada evento tiene su propia tabla en `[animations]`; escribirla activa el
evento y `enabled = false` lo desactiva (en `[animations]`: todos). Sin la
sección, las ventanas hacen zoom y se deslizan, igual que los espacios.

- Eventos: `window_open` `window_close` `window_move` `fullscreen` `floating`
  `workspace` (activos por defecto), `minimize` `restore` `special` `layer_open`
  `layer_close` `border` `pulse` `dim`
- Estilos de ventanas y capas: `fade` `zoom` `popin` `slide` `drop` `squash` `none`
- Estilos de espacios de trabajo: `slide` `slidevert` `fade` `slidefade` `zoom` `stack` `none`
- Curvas: `soft` `smooth` `gentle` `bouncy` `snappy` `linear` `ease` `ease-in`
  `ease-out` `ease-in-out` `expo-out` `overshoot`, o un nombre de `[animations.curves]`: `{ stiffness, damping }` o `[x1, y1, x2, y2]`
- Otras claves: `side` (`auto` `top` `bottom` `left` `right`, para `slide`), `scale` (tamaño inicial de `zoom`/`popin`), `speed`, `duration`, `strength` (`pulse`, `dim`)

Una ventana nueva aparece cuando el programa ha dibujado con el tamaño de su mosaico
(como mucho medio segundo), y las demás le hacen sitio a la vez.
La página ANIMATIONS de los ajustes tiene todos estos eventos y un botón para probar.

`refresh` en `[[monitor]]` es opcional: una sesión nativa toma el modo más
rápido del panel en su resolución preferida y una anidada la frecuencia del
monitor padre. El modo nativo cambia al momento, pero solo
con una regla que nombre la salida (`eDP-1`), no con `"*"`.

**Varias pantallas.** Cada una muestra su propio espacio; ir a un espacio que muestra otra
pantalla lleva a esa pantalla. El puntero cruza donde se tocan: `x` e `y` en una regla que nombre la
salida dicen dónde está, en píxeles lógicos, y las demás siguen a la derecha. Una ventana arrastrada
va con él. Al desconectar una pantalla, sus ventanas quedan en su espacio. Puede haber tantas
pantallas como espacios. `SORA_NESTED_SCREENS=2` divide una ventana anidada en dos pantallas, para
probarlo.

La recarga en caliente actualiza gaps, radio de esquinas, opacidad,
desenfoque, colores, número de espacios, disposición por defecto, diseño XKB
y scale/refresh del monitor sin reiniciar; `exec-once` se ejecuta una vez al
arrancar. Las window rules se aplican en el primer commit (cuando el cliente ya
envió `app_id` y título).

> Nota: **los dígitos de los atajos son humanos (alt+1 = primer espacio de
> trabajo), pero `arg` y los índices de IPC se basan en 0**
> (`movetoworkspace arg = 1` mueve al *segundo* espacio de trabajo).

### Referencia de atajos

| Campo | Significado |
| --- | --- |
| `keys` | Modificadores separados por espacios: cualquiera de `super`, `shift`, `ctrl`, `alt` (predeterminado: `alt`) |
| `key` | Nombre de tecla: letras `a`–`z`, dígitos `0`–`9`, `enter`, `escape`, `tab`, `space`, `print`, flechas (`up`…), `volumeup`/`volumedown`/`mute`/`micmute`, `playpause`, `brightnessup`/`brightnessdown`. También `comma`, `period`, `slash`, `semicolon`, `minus`, `equal`, `nexttrack`, `prevtrack`, `play`, `pause`, `wheelup`, `wheeldown`; `keys = ""` asigna una tecla sin modificadores |
| `action` | Acción (tabla más abajo) |
| `arg` | Argumento numérico (índice de espacio, basado en 0) para `workspace` / `movetoworkspace` |
| `command` | Comando de shell para `action = "spawn"` (obligatorio) |
| `x`, `y` | Píxeles para `action = "resize"` (negativos reducen) |
| `repeat` | `true`: se repite mientras se mantiene la tecla |
| `locked` | `true`: un atajo `spawn` que también funciona en la pantalla de bloqueo |

### Acciones

| Acción | Campos extra | Efecto |
| --- | --- | --- |
| `close` | — | Cierra la ventana enfocada |
| `togglefloating` | — | Flotante / mosaico de la ventana enfocada |
| `togglepin` | — | La hace flotar y la mantiene en todos los espacios |
| `focusoutput` / `movetooutput` | `output` (`next`, `prev` o un nombre) | Ir a otra pantalla / llevar allí la ventana |
| `togglemaximized` | — | Maximizar / restaurar |
| `togglefullscreen` | — | Pantalla completa / restaurar |
| `toggleminimized` | — | Minimizar / restaurar |
| `focusnext` / `focusprev` | — | Ciclo de foco |
| `overview` | — | Todos los espacios a la vez |
| `zoomin` / `zoomout` | — | Ampliar la pantalla alrededor del puntero |
| `switchernext` / `switcherprev` | — | Selector de ventanas: miniaturas en vivo de todas mientras se mantiene el modificador; al soltarlo se elige, `escape` cancela |
| `swapnext` / `swapprev` | — | Intercambia la ventana enfocada con su vecina |
| `focusleft` / `focusright` / `focusup` / `focusdown` | — | Enfoca la ventana más cercana en esa dirección |
| `swapleft` / `swapright` / `swapup` / `swapdown` | — | Intercambia mosaicos en esa dirección |
| `resize` | `x`, `y` | Redimensiona: las flotantes crecen a la derecha/abajo, los mosaicos (`spiral`) mueven el borde contiguo |
| `togglesplit` | — | Gira la división del mosaico enfocado (lado a lado / apilado) |
| `togglepseudo` | — | Pseudomosaico: la ventana solo ocupa el centro de su mosaico |
| `togglespecial` / `movetospecial` | — | Muestra/oculta el espacio especial (superpuesto) / envía allí la ventana |
| `workspacenext` / `workspaceprev` | — | Espacio ocupado siguiente/anterior |
| `layoutnext` | — | Cicla la disposición del espacio activo (`spiral` → `master` → `grid`) |
| `workspace` / `tag` | `arg` | Cambia al espacio/etiqueta `arg` |
| `movetoworkspace` / `movetotag` | `arg` | Mueve la ventana enfocada al espacio/etiqueta `arg` |
| `spawn` | `command` | Ejecuta un comando; el proceso hijo recibe el socket Wayland de sora, así que se une a este compositor |
| `lock` | — | Inicia el bloqueador, o lo reinicia tras un fallo |
| `exit` | — | Sale de sora |

### Atajos predeterminados

El modificador principal es **Alt**, porque las configuraciones anidadas
(el ciclo de desarrollo) dejan `super` para la sesión padre. Reasigna para
una sesión independiente mediante entradas `[[bind]]`.

| Teclas | Acción |
| --- | --- |
| `alt` + `enter` | abre una terminal (la primera de kitty, foot, alacritty, wezterm, xterm) |
| `alt` + `q` | cierra la ventana enfocada |
| `alt` + `v` | alterna flotante |
| `alt` + `f` | alterna pantalla completa |
| `alt` + `m` | minimiza / restaura |
| `alt shift` + `m` | alterna maximizado |
| `alt` + `r` | cicla la disposición (spiral → master → grid) |
| `alt` + `1`…`9` | cambia de espacio de trabajo |
| `alt shift` + `1`…`9` | mueve la ventana a un espacio de trabajo |
| `alt` + `o` | vista de los espacios: clic, arrastrar ventanas, flechas, `tab`, `enter`, `1`…`9`, `q` cierra una ventana |
| `alt` + `tab` | selector de ventanas |
| `alt` + `h` / `j` | foco en la anterior |
| `alt` + `k` / `l` | foco en la siguiente |
| `alt shift` + `h` / `j` | intercambia con la vecina anterior |
| `alt shift` + `k` / `l` | intercambia con la vecina siguiente |
| `ctrl alt` + `l` | bloquea la sesión / reinicia un bloqueador caído |
| `alt` + `d`, `c`, `period` | lanzador, portapapeles, emoji |
| `alt` + `a` / `t` / `s` | panel izquierdo, superior, derecho |
| `alt` + `i`, `u` | chat, tareas y temporizador |
| `alt` + `/` | todas las teclas |
| `alt` + `p` | mantiene la ventana en todos los espacios |
| `alt` + `n` / `alt shift` + `n` | siguiente pantalla / lleva allí la ventana |
| `alt` + `=`, `-` | amplía, reduce la pantalla |
| `alt` + `b` | oculta o muestra la barra |
| `alt` + `comma`, `escape` | ajustes, menú de sesión |
| `alt` + `w` / `alt shift` + `w` | elige un fondo, toma uno al azar |
| `print`, `alt` + `print`, `shift` + `print` | captura de una parte, la ventana, la pantalla |
| `alt shift` + `c` | toma un color de la pantalla |
| teclas multimedia | volumen, micrófono, brillo, reproductor; también en la pantalla de bloqueo |
| `alt shift` + `q` | sale de sora |

El compositor padre suele reservarse Super, así que `nested_modifier` permite usar
una sola configuración en ambos casos:

```toml
[general]
nested_modifier = "alt"

[input.mouse]
drag_modifier = "super"   # mover/redimensionar ventanas con el ratón (por defecto: alt)
focus_follows_mouse = true # pasar el puntero sobre una ventana la enfoca (por defecto: true)
```

`super` en los atajos significa Alt en modo anidado y Super en una sesión nativa.

### Ratón

- **Pantalla táctil**: un toque enfoca una ventana o cierra un menú; los programas reciben todos los dedos.
- **Puntero** sobre una ventana: le da el foco sin elevarla (`focus_follows_mouse`).
- **Clic** sobre una ventana: la enfoca y la eleva.
- **alt + arrastrar con el botón izquierdo** sobre un mosaico: sacarlo de la
  disposición. Vuelve a ella donde se suelta: a la izquierda, a la derecha,
  encima o debajo del mosaico bajo el puntero (antes o después de él en
  `master` y `grid`).
- **alt + arrastrar con el botón derecho** sobre un mosaico: mover sus bordes
  más cercanos (solo `spiral`).
- **alt + arrastrar con el botón izquierdo** sobre una ventana flotante:
  moverla. Sigue siendo flotante.
- **alt + arrastrar con el botón derecho** sobre una ventana flotante:
  redimensionarla (cerca de un borde la redimensión empieza por ese borde,
  si no, por la esquina inferior derecha; mínimo 50×50).
- Mientras hay un arrastre/redimensión activo, los eventos del puntero son
  solo del compositor: el cliente no ve movimiento ni clics durante el
  arrastre.

### Estados de ventana

Los clientes pueden pedir maximizar / pantalla completa / minimizar mediante
`xdg_toplevel`; sora los aplica (una ventana flotante maximizada llena la zona
entre las barras, una en mosaico conserva su sitio; la pantalla completa cubre
toda la salida, barras incluidas, y solo las capas overlay y los lanzadores
quedan encima; las ventanas minimizadas se ocultan y omiten la entrada) y refleja los estados a las barras de tareas mediante
`zwlr_foreign_toplevel_management_v1`.

## IPC

Socket: `$XDG_RUNTIME_DIR/sora.sock` (alternativa `/tmp/sora.sock`). Una
línea de texto de entrada, una de salida. `sora-cli`
reenvía sus argumentos tal cual:

| Comando | Respuesta | Significado |
| --- | --- | --- |
| `sora-cli workspaces` | `active=N count=M` | Espacio activo y número total |
| `sora-cli tags` | `tags active=N occupied=... layout=... count=M` | Etiqueta activa, ocupadas, disposición actual y total |
| `sora-cli keyboard [next]` | `keyboard layout=ua index=N caps=on\|off name=...` | Distribución del teclado y Bloq Mayús; `keyboard next` cambia la distribución |
| `sora-cli workspace N` / `tag N` | `ok` | Cambia al espacio/etiqueta `N` (basado en 0) |
| `sora-cli movetoworkspace N` / `movetotag N` | `ok` | Mueve la ventana enfocada al espacio/etiqueta `N` |
| `sora-cli layout [spiral\|master\|grid\|next]` | `layout <name>` | Consulta o cambia la disposición del espacio activo |
| `sora-cli focus next` / `prev` | `ok` | Ciclo de foco (alias: `r`/`l`, `p`) |
| `sora-cli togglefloating` | `ok` | Alterna flotante |
| `sora-cli togglepin` | `ok` | Mantiene la ventana enfocada en todos los espacios |
| `sora-cli close` | `ok` | Cierra la ventana enfocada |
| `sora-cli activewindow` | `title WxH` | Información de la ventana enfocada (`none` si no hay) |
| `sora-cli lock` | `ok` / `error: ...` | Inicia o reinicia el bloqueador (nunca desbloquea) |
| `sora-cli output [NOMBRE]` | `output name=eDP-1 size=… scale=… refresh=… rates=…` | Una pantalla (sin nombre, la actual) y sus frecuencias |
| `sora-cli zoom [in\|out\|off\|N]` | `zoom 2.00` | Amplía alrededor del puntero |
| `sora-cli outputs` | `[{"name":"eDP-1","workspace":0,"focused":true,"x":0,…}]` | Todas las pantallas como JSON, de izquierda a derecha |
| `sora-cli focusoutput [next\|prev\|NOMBRE]` / `movetooutput …` | `ok` / `error: …` | Ir a otra pantalla / llevar allí la ventana |
| `sora-cli theme` | `theme mode=auto scheme=dark` | Modo del tema y cuál es ahora |
| `sora-cli reload` | `ok` / `error: …` | Lee la configuración ahora e informa de errores |
| `sora-cli lockstatus` | `unlocked` / `locked` / `locked no-locker` | Estado del bloqueo |
| `sora-cli overview [on\|off\|toggle]` | `ok` | Todos los espacios a la vez |
| `sora-cli windows` | lista JSON | Todas las ventanas desde la más baja: id, título, programa, espacio, lugar, estado |
| `sora-cli focuswindow ID` | `ok` | Ir a una ventana de `windows` |
| `sora-cli awake [on\|off\|toggle]` | `awake on\|off` | Retiene todo lo de `[idle]` |
| `sora-cli nightlight [on\|off\|auto\|toggle]` | `nightlight mode=… on=… temperature=…` | Colores cálidos |
| `sora-cli gamemode [on\|off\|toggle]` | `gamemode on\|off` | Sin efectos ni suspensión |
| `sora-cli screen [on\|off\|toggle]` | `screen on\|off` | La pantalla; cualquier entrada la enciende |
| `sora-cli exit` | `ok` | Sale de sora |
| `sora-cli version` | `sora X.Y.Z` | Versión |
| `subscribe` | flujo de eventos | Flujo duradero de cambios de estado |

Cualquier programa puede hablar con el socket directamente (es un socket
unix normal, una petición por conexión). Enviar `subscribe` convierte la
conexión en un flujo de eventos: recibe de inmediato las líneas actuales
`workspace active=N count=M`,
`tags active=N occupied=... layout=... count=M`, `activewindow <info>` y
`keyboard ...`, y después una línea cada vez que cambie alguno de los valores (sin sondeo).

## Desarrollo y pruebas

```sh
cargo fmt
cargo clippy --all-targets
cargo test                     # tests unitarios (disposición, config, IPC, estado, render)
node shell/tests/ics.test.mjs
```

El gate de conformidad wlcs (necesita un wlcs ya compilado:
[wlcs](https://github.com/canonical/wlcs)):

```sh
WLCS_BIN=/path/to/wlcs bash crates/sora-wlcs/conformance/run.sh
```

Lanza el binario real de `sora` bajo un **padre cage headless**, ejecuta
contra él el suite oficial de conformidad de Wayland y compara los fallos
con `crates/sora-wlcs/conformance/expected-failures.txt` (cada entrada
lleva una justificación escrita; las entradas obsoletas se señalan).
Última ejecución
completa (alpha 0.1): **121 superados, 5 fallos esperados, exit 0**. Nunca toca
tu sesión.

El CI (GitHub Actions) ejecuta fmt, clippy con `-D warnings`, compilación
y tests en cada push.

## Limitaciones conocidas (Alpha 0.3)

- **Una sola GPU**: las pantallas de una segunda tarjeta gráfica quedan apagadas. Varias
  pantallas en una tarjeta funcionan, pero no se han probado con hardware real.
- **Sin portal de compartición de pantalla integrado**: la captura funciona
  con `wlr-screencopy`, pero compartir por PipeWire requiere un portal
  externo (p. ej. `xdg-desktop-portal-wlr`). XWayland está implementado.
- **`xdg-decoration` solo del lado servidor**: sora anuncia
  `zxdg_decoration_manager_v1` y responde siempre `Mode::ServerSide`
  (la única decoración es el fino borde SDF). Los clientes que no
  implementan el protocolo aún pueden dibujar su propia barra de título.
- **La escala** se hereda de la sesión padre en modo anidado y es 1.0 en una
  sesión nativa; se cambia con `scale` en `[[monitor]]`.
- Los tests de conformidad de entrada de puntero (inyección sintética) no
  se ejecutan — se necesita uinput o un arnés dentro del proceso.

### Solución de problemas

- **Una terminal se abre maximizada en vez de en mosaico**: revisa la
  caché de estados de la propia terminal (kitty: `~/.cache/kitty/main.json`
  → `"window-state"`). Una entrada `"maximized"` obsoleta se restaura en
  cada arranque.
- **Los clientes no aparecen**: hay que apuntarlos al socket de sora —
  `WAYLAND_DISPLAY=sora-0 <app>`.
- **Depuración**: `RUST_LOG=sora=debug sora` registra entrada, disposición
  e IPC.

## Contribuir

Se agradecen los informes de bugs y los pull requests. Mantén el flujo de
trabajo: `cargo fmt` + `cargo clippy` + `cargo test` limpios antes de
enviar; para cambios visibles por el protocolo, vuelve a ejecutar el gate
wlcs. Mensajes de commit en inglés; no hagas rebase de historial público.

## Licencia

MIT — consulta [LICENSE](../LICENSE).