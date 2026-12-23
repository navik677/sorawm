<div align="center">

<h1>空 sora</h1>

<p><a href="https://github.com/Smithay/smithay">smithay</a> 上に Rust で書かれた、アニメーション付きタイリング Wayland コンポジター。<br>名前の <em>sora</em> は「空」です。</p>

<p>
<a href="https://github.com/navik677/sorawm/actions/workflows/ci.yml"><img src="https://github.com/navik677/sorawm/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/navik677/sorawm/releases/latest"><img src="https://img.shields.io/badge/release-0.3.0%20alpha-fe8019.svg" alt="0.3.0 alpha"></a>
<a href="../LICENSE"><img src="https://img.shields.io/badge/license-MIT-fabd2f.svg" alt="MIT"></a>
</p>

<p><a href="../README.md">English</a> · <a href="README.uk.md">Українська</a> · <b>日本語</b> · <a href="README.es.md">Español</a></p>

<p><a href="#インストール">インストール</a> · <a href="#設定">設定</a> · <a href="#ipc">IPC</a> · <a href="../CHANGELOG.md">変更履歴</a></p>

<img src="assets/demo.webp" alt="同梱の Gruvbox 設定と Quickshell バーを使い、sora 0.2.0 で録画。" width="100%">

<sub>同梱の Gruvbox 設定と Quickshell バーを使い、sora 0.2.0 で録画。 <a href="https://github.com/navik677/sorawm/releases/download/v0.2.0/sora-0.2-demo.mp4">フル品質の動画（1080p、60 fps）</a></sub>

</div>

> **⚠️ アルファ 0.3** — 初期段階のソフトウェアです。バグ、荒削りな箇所、破壊的
> 変更があり得ます。ネイティブセッション（`sora --drm`）でも、ウィンドウ内の
> ネストでも動作します。ネイティブバックエンドの検証はまだノート PC 1 台のみです。

## スクリーンショット

<table>
<tr><td width="50%"><img src="assets/spiral.webp" alt="Spiral (dwindle)"><br><sub>Spiral (dwindle)</sub></td><td width="50%"><img src="assets/master.webp" alt="Master"><br><sub>Master</sub></td></tr>
<tr><td width="50%"><img src="assets/grid.webp" alt="Grid"><br><sub>Grid</sub></td><td width="50%"><img src="assets/floating.webp" alt="フローティングウィンドウ"><br><sub>フローティングウィンドウ</sub></td></tr>
</table>

## 目的

- **純 Wayland 上の滑らかなタイリング体験**: spiral dwindle / master / grid レイアウト、
  ワークスペース、高速キーバインド、滑らかなアニメーション — X11 の
  習慣を後からくっつけたものではありません。
- **コンポジターはコアのみ**: sora が実装するのはウィンドウ管理のコアだけ。
  バー、ランチャー、ロック画面、タスクバーは *外部* のシェルモジュール
  （例: [Quickshell](https://quickshell.outfoxxed.me/) の設定）であり、
  標準 Wayland プロトコルとシンプルな行ベースの IPC ソケットで結合されます。
- **プロトコル準拠を最優先に**: wlcs 互換性ゲートが、実コンポジターを公式
  Wayland テストスイートに対して実行します。sora が意図的に落ちる少数の
  テストについては、理由を明記した allowlist を持たせます。
- **読めるコードベース**: 小さなクレート、単体テスト済みの純粋なレイアウト
  エンジン、すべての設計判断とその根拠を記録した `HANDOFF.md`。

## 機能

### タイリングとウィンドウ
- ワークスペースごとに 3 つのタイリングレイアウト: spiral dwindle（既定）、
  master（大きなマスター + 右カラムにスタック）、grid。IPC やキーバインドで切替
- ワークスペース／タグの滑らかな切替アニメーション（carousel スライド）
- フローティングウィンドウ: 切り替え、ポインタドラッグ、エッジリサイズ、
  z-order とフォーカス
- 外観設定: 内側／外側の gap、角丸、細いアクティブ／非アクティブ枠線、
  透過、Dual Kawase 背景ブラー
- 順番または方向によるフォーカスと入れ替え、キーボードでのリサイズ、分割方向の
  反転、疑似タイル、special ワークスペース（オーバーレイ）
- ウィンドウ状態: クライアントからの maximize / fullscreen / minimize 要求
  （`xdg_toplevel` 要求を尊重し、タスクバーへミラーリング）
- 全ワークスペースの一覧、固定ウィンドウ、複数の画面、タッチパッドジェスチャー、画面の拡大

### シェルと統合
- レイヤーシェル（`zwlr_layer_shell_v1`）と専属ゾーン（バーは領域を確保;
  タイリングゾーンはその周囲に再配置される）
- 外部 toplevel の両方: `ext_foreign_toplevel_list_v1` と
  `zwlr_foreign_toplevel_manager_v1`（Quickshell のような wlroots 風シェル）
- 出力管理: `wl_output` v4 + `zxdg_output_manager_v1` v3、親セッションから
  継承した分数スケーリング（HiDPI）
- セッションロック: `ext_session_lock_v1` サーバー（ロック画面はすべて
  の上に描画; ロッカーがクラッシュしてもロックは維持され、ホットキーで
  再起動可能）
- アイドル抑制・通知: `zwp_idle_inhibit_manager_v1` と `ext_idle_notify_v1`
- クリップボードとアクティベーション: `wl_data_device`、プライマリ選択
  (`zwp_primary_selection_device_manager_v1`)、クリップボードマネージャ向け
  `zwlr_data_control_v1` / `ext_data_control_v1`、`xdg_activation_v1`
- HiDPI とカーソル: `wp_fractional_scale_v1`、`wp_viewporter`、
  `wp_cursor_shape_v1`
- 画面キャプチャ: `zwlr_screencopy_v1`（shm）— `grim`、録画ツール、
  `xdg-desktop-portal-wlr` に対応
- XWayland: `Xwayland` を自動起動し、X11 ウィンドウも同じタイル／
  フローティング配置とタスクバーに参加。`DISPLAY` は autostart と
  キーバインド起動コマンドへ渡され、Wayland↔X11 のクリップボードと
  プライマリ選択を同期
- IPC 制御ソケット + `sora-cli` フロントエンド（`subscribe` イベントストリーム付き）

### レンダリング
- damage 追跡付きの独自 GLES レンダリングパイプライン
- 出力のリフレッシュレートで動くアニメーション: ウィンドウ、レイヤー、
  ワークスペース、枠線、フォーカスごとにスタイルとカーブ（ばね／ベジェ）を設定可能
- 角丸、SDF のアクティブ／非アクティブ枠線、フローティングシャドウ、
  半透明ウィンドウ／レイヤー背後の Dual Kawase ブラー
- `[appearance]` による外観設定（ホットリロード）

### 工学
- ホットリロード対応の TOML 設定（`~/.config/sora/config.toml`）
- レイアウトエンジンと設定パーサーの単体テスト
- headless cage 親の下で動く wlcs 互換性ゲート（自分のセッションには
  絶対に触れない）
- GitHub Actions CI: fmt + clippy（`-D warnings`）+ ビルド + テスト

## 状態 — アルファ 0.3

タイリング、入力、レンダリング、アニメーション、シェル統合、ネイティブ DRM
セッションが動作します。0.2 からの変更点は[変更履歴](../CHANGELOG.md)（英語）を
参照してください。

wlcs の最後の完全な実行はアルファ 0.1 で行ったものです: **121 テスト通過 +
5 件の期待失敗**（書面による理由付き allowlist 済み）。それ以降は再実行して
いません。

未実装: multi-GPU と内蔵の画面共有ポータル。複数の画面とその抜き差しはネスト環境と
テストでは動作しますが、実際のディスプレイではまだ試していません。

`HANDOFF.md` に完全な意思決定ログ、検証済みの挙動、既知の制限を、`STATUS.md` に
未完了の作業を記録しています。

## アーキテクチャ

```
crates/
  sora/                 コンポジター
    main.rs             calloop の設定とイベントソース
    app.rs              共有状態、tick、設定リロード、autostart
    drm.rs              ネイティブセッション: DRM/KMS、libinput、libseat
    input.rs            ポインタ/キーボード入力、バインド、コマンド起動
    actions.rs          方向フォーカス/交換、リサイズ、special ワークスペース
    render.rs           GLES シーン、角丸、枠線、影、ブラー
    drag.rs             マウスによるウィンドウの移動とリサイズ
    state.rs            プロトコルハンドラ、ウィンドウマップ、フォーカス
    layout.rs           純粋なレイアウトエンジン: spiral/master/grid（wayland 非依存）
    effects.rs          [animations] の設定、スタイル、カーブ（純粋）
    anim.rs             アニメーションの実行: ばね、ベジェ、最後の画像
    session_lock.rs     ext-session-lock の所有権、ロッカー再起動
    xwayland.rs         Xwayland と X11 ウィンドウ
    screencopy.rs       zwlr-screencopy（grim、wf-recorder）
    night.rs            ナイトライト
    idle.rs             [idle]: ロック、画面オフ、サスペンド
    zoom.rs             ポインター周辺の拡大
    screens.rs          複数の画面
    overview.rs         全ワークスペースの一覧
    gestures.rs         タッチパッドジェスチャー
    idle_notify.rs      ext-idle-notify
    zwlr_toplevel.rs    zwlr-foreign-toplevel サーバー
    ipc.rs              unix ソケット制御インターフェース
    config.rs           TOML 設定（バインド、モニター、入力、ルール等）
    test_support.rs     テスト用 headless Wayland クライアント
  sora-cli/             薄い IPC クライアント（`sora-cli workspaces` 等）
  sora-lock/            ロック画面（独立した ext-session-lock クライアント）
  sora-config/          the config in its layers; `sora-config` writes overrides.toml
  sora-wallpaper/       壁紙の切替と、画像からの配色テーマ生成
  sora-wlcs/            wlcs 互換性ゲートのハーネス
  test-client/          プロトコルプローブ: --lock, --toplevels, --inhibit
packaging/              インストーラー、ログインセッション、ポータル設定
shell/                  sora-shell: バー、ランチャー、隠しパネル、通知
presets/                clyde, gruvbox, ascii-cyber
examples/
  quickshell-sora-demo/ Gruvbox/amber のボトムバーと OSD（Quickshell）
  quickshell-sora-wallpaper/ 壁紙の選択画面（`sora-wallpaper pick`）
  config.gruvbox.toml   対応する設定例（既定でインストール）
```

データフロー: キーボード/ポインタの入力は winit（ネスト）または libinput（ネイティブ）から届き、
smithay の入力機構を経て `state.rs` に届きます。`state.rs` がウィンドウ
マップを所有し、純粋な `layout.rs` エンジンにウィンドウの配置位置を問い
ます。クライアントには標準準拠の Wayland コンポジターとして見え、シェル
には外部 toplevel と IPC ソケットとして見えます。シェル固有のものは一切
コンパイルされません。

## ビルド

### 要件

- Linux。既存の Wayland/X11 セッション内でのネスト（winit）と、libseat/logind
  経由の DRM/KMS + libinput によるネイティブ動作（`--drm`）の両方に対応
- ネイティブセッションには、アクティブな TTY またはログインマネージャーと、KMS
  対応 GPU が必要
- 新しい安定版 Rust（edition 2024 → Rust **1.88+**; 開発は 1.100 で実施）
- システムライブラリ（Fedora）:

```sh
sudo dnf install rust cargo gcc pkgconf-pkg-config \
  wayland-devel libxkbcommon-devel libinput-devel \
  libseat-devel mesa-libgbm-devel mesa-libEGL-devel mesa-libGL-devel \
  libdrm-devel systemd-devel pam-devel
```

Debian/Ubuntu（パッケージの Rust が古い場合は [rustup](https://rustup.rs) を使用）:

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

### 実行時の依存関係

必須: EGL と OpenGL ES に対応した GPU ドライバー（Mesa）と、上記ライブラリの
共有版。ネイティブセッションには logind か `seatd` も必要です。その他は任意で、
不足しているものの多くは `packaging/install.sh` が表示します。

| プログラム | 用途 |
| --- | --- |
| `Xwayland` | X11 アプリケーション |
| `quickshell` | `sora-shell`、デモバー、壁紙の選択画面 |
| `cliphist`、`wl-clipboard`、`wf-recorder` | `sora-shell` のクリップボード履歴と録画 |
| `swaylock` | `sora-lock` の代わりのロック画面（または `hyprlock`、`gtklock`、`waylock`） |
| `kitty` / `foot` | ターミナル、`alt+enter`（または `alacritty`、`wezterm`、`xterm`） |
| `swaybg` | 壁紙（`sora-wallpaper`） |
| `ffmpeg` | 動画の壁紙 |
| `grim` | スクリーンショット、`print` |
| `wpctl` (WirePlumber) | 音量キーとバー |
| `brightnessctl` | 輝度キー |
| `wl-clipboard`, `cliphist` | クリップボード履歴 |
| `playerctl` | メディアキー |
| `cava`, `songrec` | 音のバー表示、再生中の曲名 |
| `translate-shell`, `ddcutil`, `wvkbd` | 翻訳、外部ディスプレイの明るさ、画面キーボード |
| `nmcli` (NetworkManager) | バーのネットワーク名 |
| `xdg-desktop-portal-wlr` | 画面共有 |

### ビルド

```sh
cargo build            # debug → target/debug/sora
cargo build --release  # → target/release/sora
```

### インストール

```sh
packaging/install.sh
```

これ一つで、release バイナリをビルドし、`sora`・`sora-cli`・`sora-lock`・
`sora-wallpaper`・`sora-shell`・`sora-session` を `/usr/local/bin` にインストール（`sudo` を使用）、PAM サービス
`/etc/pam.d/sora-lock` を追加し、ログインマネージャー（SDDM、
GDM、greetd フロントエンド）に **sora** セッションを登録し、既定の
Gruvbox/amber 設定とバーを `~/.config` に作成します。既存のファイルは決して
上書きしません。不足している任意プログラム（バー、ランチャー、
ターミナル）も表示します。

その後ログアウトして **sora** を選ぶか、TTY で `exec sora-session` を実行して
ください。`packaging/install.sh --uninstall` でシステムファイルを削除、
`--help` で `--prefix`・`--destdir`（パッケージ作成者向け）・`--no-build` を
確認できます。

## 実行

### ネスト（開発・試用）

```sh
sora                    # または ./target/debug/sora
```

現在のセッションの中にウィンドウが現れます。クライアントはそこに向けて:

```sh
WAYLAND_DISPLAY=sora-0 foot
WAYLAND_DISPLAY=sora-0 kitty
```

ログは既定で `info`; `RUST_LOG` で変更できます（例: `RUST_LOG=sora=debug`）。

ネスト試用用のデスクトップエントリが `packaging/sora.desktop` に
同梱されています。

### ネイティブセッション（DRM/KMS + libinput）

```sh
sora --drm            # または SORA_BACKEND=drm sora
```

アクティブな TTY ログイン（またはディスプレイマネージャー）から起動します。
既存のグラフィカルセッション内からは起動しないでください。ログイン
マネージャーはラッパー `sora-session` を起動します。これは不足しているユーザー
設定の作成、セッション環境の設定、`~/.local/state/sora/session.log`（前回分は
`session.log.old`）へのログ出力を行います。

```sh
exec sora-session     # TTY から。`exec` により sora 終了時にログアウト
```

greetd + tuigreet の場合は `tuigreet --sessions /usr/share/wayland-sessions`、
または直接 `command = "sora-session"` を指定します。`ctrl+alt+F1`…`F12` で仮想
端末を切り替えます。

multi-GPU は未実装、複数ディスプレイは未検証で、ネイティブバックエンドの検証は
ノート PC 1 台（2880×1800、120 Hz）のみです。別のセッションも残しておいて
ください。

### ロック画面

`ctrl+alt+l` または `sora-cli lock` で、sora 付属のロック画面 `sora-lock` を起動
します。時計、日付、パスワード欄、現在のキーボード配列、状態表示（パスワード
の誤り、Caps Lock）があります。`Esc` で入力を消去します。`[lock]` の設定は
ロックするたびに読み込まれます。

| キー | 意味 |
| --- | --- |
| `show_clock` | 時計 |
| `show_date` | 日付 |
| `show_input` | パスワード欄（非表示でも入力できます） |
| `show_layout` | 欄の横の配列表示 |
| `show_status` | 状態表示 |
| `fingerprint` | `fprintd` に登録した指でも解除。`/etc/pam.d/sora-lock-fingerprint` が必要 |
| `language` | `en`、`uk`、`es`、`ja`、`de`、`fr`、`pl`。既定はシステムの言語 |
| `background` | 画像（PNG、JPEG、WebP）または色。既定は壁紙 |
| `text_color`, `input_color`, `accent_color`, `error_color` | `"#rrggbb"` または `"#rrggbbaa"` |
| `font` | フォント名 |
| `command` | 別の `ext-session-lock-v1` クライアントを使う（上のキーは無効になります）。`""` でロックを無効化 |

`show_*` の既定値はすべて `true` です。`command` が無い場合は `sora-lock`・
`swaylock`・`hyprlock`・`gtklock`・`waylock` のうち最初に見つかったものを起動
します。パスワードは PAM サービス `sora-lock`（無ければ `swaylock` か `login`）
で確認します。どれも無い場合、解除できなくなるため `sora-lock` はロックしません。

ロック画面は常に `[input.keyboard] layout` の**最初の**配列で始まります。
パスワードの入力に使う配列を先頭に置いてください。配列の切替は通常どおり使え、
ロックを解除すると元の配列に戻ります。

ロッカーがクラッシュした場合、プロトコルの要求どおりセッションは暗い赤の画面
で**ロックされたまま**になります。`ctrl+alt+l` でロッカーを再起動できます
（この状態ではバインドに無くても常に有効）。別の TTY や SSH から
`sora-cli lock` を実行することもできます。ロックを解除できるのはロッカーだけ
です。

### 無操作時のロックとサスペンド

入力がない秒数です。0 または未指定なら何もしません（既定）:

```toml
[idle]
lock = 600
screen_off = 660
screen_off_locked = 60    # ロック後は screen_off の代わりに使う
suspend = 1800
suspend_on_ac = false     # 電源接続中もサスペンドする
```

sora 自身が行うため、`swayidle` や `hypridle` は不要です。動画の再生中と
`sora-cli awake on`（右パネルの AWAKE）の間は止まります。設定ウィンドウの
SLEEP & NIGHT でも変更できます。

ネイティブセッションでは `sora-sleep-lock` が、蓋、電源キー、`systemctl suspend` の
どれによる場合でも、スリープの**前に**画面をロックします。`loginctl lock-session` も
使えます。`gdbus`（glib2）が必要です。

### ナイトライト

```toml
[night_light]
mode = "auto"             # on, off, auto (from … to)
temperature = 4000        # 1800 … 6500 K
from = "21:00"
to = "7:00"
```

内蔵機能で `wlsunset` は不要です。滑らかに変化し、スクリーンショットは本来の色の
ままです。`sora-cli nightlight toggle`、右パネルの NIGHT LIGHT、設定から切り替え
られます。`auto` のとき、手動の切り替えは次の時刻まで有効です。

### 壁紙と配色テーマ

```sh
sora-wallpaper pick        # 検索付きのサムネイルカルーセル
sora-wallpaper set FILE
sora-wallpaper random
sora-wallpaper restore     # 最後に選んだ壁紙（[autostart] 用）
```

バーの上にウィンドウと同じ枠（`[appearance]`）のパネルが開き、中央の画像が
配色ごとデスクトップにプレビュー表示されます（端末の色を除く）。文字入力で検索、矢印キーかホイールで移動、`Enter` かクリックで適用、
`Ctrl+R` でランダム、`Esc` で閉じます。付属の設定では `alt+w`（選択）と
`alt+shift+w`（ランダム）です。JPEG、PNG、WebP に対応し、描画は `swaybg`、
パネルは `quickshell` が表示します。

mp4、webm、mkv、mov、GIF の動画も壁紙にできます（音なし）。再生は `quickshell` が行い、
`ffmpeg` と Qt 6 Multimedia が必要です。ドライバがコーデックに対応していれば GPU で
デコードします（`vainfo` で確認。VP9 と AV1 は多くの環境で動作し、H.264 は追加パッケージが
必要なことがあります）。全画面ウィンドウに隠れている間は一時停止します。最初から動画に
するには `[wallpaper]` に `default = "~/Videos/loop.webm"` と書きます。

デスクトップの配色は画像に従います。対象はウィンドウの枠、デモバー、OSD、
`sora-lock` です。`[lock] background` が無ければ `sora-lock` も壁紙を表示します。
テーマは常に暗色で、どの画像でも文字が読めます。

```toml
[wallpaper]
directory = "~/Pictures/Wallpapers"
default = "~/Pictures/wallpaper.png"   # 選択するまで
theme = true                           # false: 画像だけを変更
on_change = "dunstctl reload"          # 任意。$WALLPAPER は画像
```

生成されるファイル（変更のたびに上書き）:

| ファイル | 用途 |
| --- | --- |
| `~/.config/sora/theme.toml` | sora と `sora-lock` が `config.toml` の上に重ねて読む色。削除すると元の色に戻ります |
| `~/.config/sora/theme/kitty.conf` | `include ~/.config/sora/theme/kitty.conf`。開いているウィンドウにもすぐ反映 |
| `~/.config/sora/theme/fuzzel.ini` | `fuzzel.ini` の先頭に `include=~/.config/sora/theme/fuzzel.ini`（独自の `[colors]` は不可） |
| `~/.config/sora/theme/foot.ini`, `alacritty.toml`, `ghostty` | その他のターミナル。開いているウィンドウも即時に変わる |
| `~/.config/sora/theme/gtk.css` | GTK 3（`adw-gtk3` を推奨）と GTK 4 のプログラム。次の起動から有効 |
| `~/.config/sora/theme/qt5ct.conf`, `qt6ct.conf` | qt5ct と qt6ct の配色。`QT_QPA_PLATFORMTHEME=qt6ct` が必要 |
| `~/.config/sora/theme/dunstrc` | `on_change` で `dunstctl reload ~/.config/dunst/dunstrc ~/.config/sora/theme/dunstrc` |
| `~/.config/sora/theme/colors.json` | バーやスクリプト用 |

`sora-wallpaper apps` は対応プログラムを一覧表示し、`sora-wallpaper apps on foot` はその設定に
1 行を追加、`apps off foot` は取り除きます。元のファイルは隣に `.before-sora` として残ります。
Settings > COLOURS & FONT のボタンも同じ動作です。

### ライトとダーク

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

どの行も省略できます。`theme_mode` がなければ配色はダークで壁紙に従い、他のプログラムには
触れません。設定すると、配色、壁紙、デスクトップ設定 `color-scheme` が一緒に切り替わります
（GTK、および xdg-desktop-portal 経由で Qt とブラウザー。GTK 3 のテーマは `名前` と
`名前-dark` を入れ替えます）。この設定は他のデスクトップセッションと共有されます。
`light` や `dark` があるときに選んだ壁紙は、その側だけに使われます。
`[palette.light]` と `[palette.dark]` は個々の色を固定します: `background`、`surface`、
`outline`、`muted`、`foreground`、`accent`、`accent_dim`、`alert`、端末用の `color0`〜`color15`。

切り替えは `sora-shell toggle theme`、右サイドバー、または
`sora-config set appearance.theme_mode auto` で行います。

### タッチスクリーン

```toml
[input.touch]
enabled = true
transform = "normal"       # 90, 180, 270, flipped, flipped-90, ...
```

`transform` は、パネルが画面に対して回転していてタッチ位置がずれる場合だけ指定します
（sora は画面自体を回転しません）。`sora-shell` では左右の端からのスワイプでその側の
サイドバーが、上端中央 3 分の 1 から下へのスワイプで上パネルが開き、外側のタップで閉じます。

### プリセット

```sh
sora-cli preset list
sora-cli preset apply gruvbox     # clyde, gruvbox, ascii-cyber
sora-cli preset save my-rice      # 現在の見た目を新しいプリセットに
sora-cli preset reset             # config.toml の見た目に戻す
```

プリセットは `~/.config/sora/presets/` 内のフォルダーで、`preset.toml` を含みます:
`[appearance]`（枠、角の半径、不透明度、ぼかし、間隔）、`[shell]` の `font` と `opacity`、
`[palette.dark]`、`[palette.light]`、フォルダー内の画像を指す `[wallpaper]` の `dark` と
`light`。壁紙がなければ今の壁紙のままです。例はリポジトリの `presets/gruvbox` です。
プリセットが変えられるのは見た目だけで、コマンドなど他の内容は無視されます。
`kitty.conf`、`btop.theme`、`fastfetch.jsonc`（または `kitty-light.conf` など）も置けます。
なければ sora が配色から作ります:

| ファイル | 使い方 |
|---|---|
| `~/.config/sora/theme/kitty.conf` | `include ~/.config/sora/theme/kitty.conf`、すぐに反映 |
| `~/.config/sora/theme/btop.theme` | `btop.conf` の `color_theme` に絶対パスで指定、btop の起動時に読み込み |
| `~/.config/sora/theme/fastfetch.jsonc` | `fastfetch -c ~/.config/sora/theme/fastfetch.jsonc` |

### 設定ウィンドウ

`sora-shell toggle settings`、右サイドバーの SETTINGS、またはランチャーの「Sora Settings」で
開きます。プリセット、ライトとダーク、壁紙、角、間隔、不透明度、ぼかし、画面のリフレッシュ
レートと倍率、タッチパッド、マウス、タッチスクリーン、パネル、天気、AI、そしてキー割り当ての
変更ができます。変更はすぐに反映され `overrides.toml` に保存されます。↺ で `config.toml` の値に
戻ります。AI カードの更新間隔は `[shell] ai_interval`（15）と `ai_limits_interval`（300）、
単位は秒です。

このウィンドウで自分だけの見た目も作れます。BAR はバーの位置、スタイル、ラベル、大きさ、
項目の並び、COLOURS & FONT はライトとダークそれぞれの色とフォント、APPEARANCE はタイリングと
アニメーションです。SAVE AS PRESET ですべて保存できます。ファイルでは：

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

[shell.dock]             # 固定したプログラムと実行中のプログラム。バーのモジュール `tasks` もある
show = "never"           # auto: 画面の下端で表示、always: 常に表示
size = 40
pinned = "firefox foot"  # desktop id。アイコンの右クリックで固定
```

### プログラムからの設定変更: overrides.toml

`config.toml` を書き換えるプログラムはありません。`sora-config set キー 値` と `sora-shell` の
ボタンは `~/.config/sora/overrides.toml` に書き込みます。形式は同じで、`config.toml` より
優先されます。テーブルはキーごとに、`[[monitor]]` は `name` ごとに統合され、`[[bind]]` は同じ
キーの割り当てを置き換えます（`action = "none"` で削除）。元に戻すには行かファイルを
削除します。直前の版は `overrides.toml.bak` に残ります。

### シェル: sora-shell

[Quickshell](https://quickshell.outfoxxed.me/) で作られた sora 用のデスクトップ一式です:
バー、ランチャー、通知、OSD、セッションメニュー、隠れた 3 つのパネル。
枠は `[appearance]`、色は壁紙に従います。

**ポインターを画面の端に 0.5 秒置く**とパネルが開き、離れると閉じます。上
（端の中央 3 分の 1）: 時計、カレンダー、メディア、天気。左: システム負荷、通信量、負荷の高いプログラム、AI。右: Wi-Fi、Bluetooth、VPN、
ナイトライト、電源プロファイル、おやすみモード、スリープ抑止、ゲームモード、機内モード、録画、
音量、マイク、明るさ、通知。バーのクリックやキーで開いたパネルは、Esc か外側の
クリックまで開いたままです。

```toml
[autostart]
exec-once = ["sora-shell", "wl-paste --watch cliphist store"]

[shell]
edges = true      # 画面の端でパネルを開く
city = ""         # 天気。都市を設定したときだけ open-meteo.com に問い合わせる
lyrics = false    # true: 再生中の曲の歌詞を lrclib.net に問い合わせる
battery_suspend = 3   # バッテリー残量 %、0: サスペンドしない
calendars = ""    # ics ファイル、フォルダー、https アドレス: "~/.calendars, https://..."
translate_to = "" # 例: ja。空ならシステムの言語
desktop_clock = "none"   # 壁紙上の時計: center, top-left, ... bottom-right
# チャット: OpenAI のプロトコルを話すサーバー。空なら、openrouter_key_file があれば
# OpenRouter、なければ ai_url のサーバー。
chat_url = ""     # 例: http://127.0.0.1:11434/v1
chat_model = ""   # 例: llama3.2。OpenRouter では省略可
# chat_key_file = "~/.config/chat.key"
ai_url = ""       # モデルサーバーの稼働中に応答するアドレス（例: .../health）
# openrouter_key_file = "~/.config/openrouter.key"   # 残高を表示
```

バーに独自のモジュールを追加できます。コマンドが最後に書いた行が表示されます。名前を
`[shell.bar]` のグループに入れるか、Settings > BAR で追加してください。`interval` がなければ
コマンドは動き続け、新しい行がすぐ表示されます。

```toml
[shell.module.updates]
command = "dnf -q check-update | grep -c ."
interval = 3600          # 秒
word = "UPD"             # アイコン表示のバーでは `icon`
click = "kitty -e sudo dnf upgrade"
```

`lyrics = true` にすると、上のパネルに再生中の曲の同期歌詞が表示されます。行をクリックすると
そこへ移動します。ローカルの曲と同じ場所にある `.lrc` は問い合わせなしで使われます。

設定に `[animations.layer_open]` や `layer_close` がある場合は、次のルールを追加してください。
ないと sora がパネルを二重に動かします:

```toml
[[layer_rule]]
namespace = "sora-shell-*"
animate = false
```

左の AI カードは、`ai_url` のモデルサーバーが動いているか（15 秒ごとに確認し、変化を通知。
`ai_name` でモデル名を上書き）と、Claude Code と opencode の今日のトークン数をローカルの
ログから表示します（キャッシュ読み取りは除く）。Claude のリセット時刻は推定です。
サブスクリプションの上限は公開されていません。`python3` と `curl` が必要です。

`sora-shell` は通知デーモンでもあるため、dunst や mako と同時に起動しないでください。
閉じていない通知は、本人だけが読める `~/.local/state/sora/notifications.json` に 1 週間残ります。
`[shell] notification_history = false` なら何も残しません。

キー割り当て用: `sora-shell toggle パネル`。パネルは `launcher`、`clipboard`、`emoji`、`calculator`、`web`、`commands`、`translate`、`top`、`dashboard`、`sidebar`、`session`、`keys`、`chat`、`desk`。
ほかに `sora-shell bar`、`dock`、`keyboard`、`player`、`quiet`、`clear`、`record`、`close`、`snip`。

`sora-shell snip` は画面を静止させ、範囲をドラッグ、ウィンドウをクリック、または Enter で全体を
選びます。下の行か Tab で動作を選択します: `copy`（コピーして `~/Pictures/Screenshots` に保存）、
`edit`（先に描き込む）、`text`（`tesseract` が必要）、`qr`（`zbarimg` が必要）、`record`、`colour`。
`sora-shell snip colour` のように直接指定もできます。`snip window` と `snip screen` は確認なしで
撮影します。`[shell] screenshots` は保存先、`record_sound` は `none`、`system`、`microphone` です。

ランチャーはプログラムとその機能（「新しいプライベートウィンドウ」など）、開いているウィンドウ、sora の
コマンドを探します。`=` は計算、`;` はクリップボード（Delete で項目を削除）、`:` は絵文字、`>` は
コマンド、`?` は `[shell] search` のアドレスでのウェブ検索、`@` は Enter の後に翻訳します
（`translate-shell` かチャットのモデルが必要）。

`calendars` は上のパネルを開いたときに読み込まれます。予定のある日には点が付き、クリックすると表示
されます。`alt+u` は ToDo、メモ、タイマーを開き、`~/.local/state/sora/desk.json` に保存します。外部
ディスプレイの明るさは右パネルで変えられます（`ddcutil` と `/dev/i2c-*` へのアクセスが必要）。
`sora-shell keyboard` は画面キーボードを表示します（`wvkbd` が必要）。

### シェル付き（Quickshell デモバー）

```sh
cp -r examples/quickshell-sora-demo ~/.config/quickshell/sora-demo
WAYLAND_DISPLAY=sora-0 quickshell -c sora-demo
```

デモは Gruvbox/amber の暖色系ボトムバーです: 左にタグ（アクティブは強調、
使用中はマーク）、中央に日付と時刻（`04 Nov   23:20`）、右に CPU・MEM・
BRI・VOL・WLAN。sora との通信は `sora-cli` 経由のみ（バイナリのパスは
`SORA_CLI=/path/to/sora-cli` で上書き可能）。対応する暖色系設定は
[`examples/config.gruvbox.toml`](../examples/config.gruvbox.toml) にあります。

### 既存の Quickshell シェルを適応させる

軽量な Quickshell 構成（バー、時計、システムウィジェット、タスクバー）
であれば、小さな変更で sora に適応できます。

- **そのまま動作するもの**:
  - `zwlr_layer_shell_v1` 経由のバー・パネル・壁紙（`exclusiveZone` と
    `wl_surface.frame` コールバックに対応; バーの表示・サイズ変更・終了に
    合わせて作業領域が動的に再計算され、タイル／フローティング両ウィンドウが
    自動で収まります）。
  - `ToplevelManager`（`zwlr_foreign_toplevel_manager_v1` v3）経由の
    タスクバー／ウィンドウ一覧（title、app id、アクティブ状態、各種
    状態、activate/close 要求）。
  - コンポジタ非依存のモジュール（時計、PipeWire/WirePlumber 音声、
    バッテリー、NetworkManager、Bluetooth、MPRIS、D-Bus 通知、SNI
    トレイアイコン）。
- **シェル側で必要な変更**:
  1. 他コンポジタ固有のワークスペースプロバイダを、IPC イベントストリーム
     （`sora-cli subscribe` が `workspace active=N count=M`、
     `tags active=N occupied=... layout=... count=M`、`keyboard ...`、`activewindow` を送出）
     と `sora-cli workspace N` / `tag N`（**0 始まり**）での切り替えに置き換える。
  2. アクティブウィンドウ表示を `ToplevelManager`（イベント駆動で推奨）
     または `sora-cli activewindow` に、閉じる／フォーカス操作を
     `sora-cli` または `ToplevelHandle` 要求に置き換える。
  3. Quickshell 0.3.1 を使う場合は内蔵ロックスクリーンを無効化する
     （厳密な `ext-session-lock-v1` の configure 順序に違反し、smithay
     に切断されるため）。
  4. ウィンドウプレビューとスクリーンショットウィジェットは
     `zwlr_screencopy_v1`（実装済み）で動作します。ブラー、角丸、枠線は sora
     自身が描画するため、シェル側でエミュレートする必要はありません。
  5. ネスト起動時は `WAYLAND_DISPLAY=sora-0` を指定して起動する。
- **既知の制約**（`STATUS.md` で追跡中）:
  - ポップアップ／メニューは xdg-popup の完全な pointer + keyboard
    seat-grab を使用します（外側クリック解除、`Esc`、ネスト grab、
    `reposition_request`）。
  - 同梱のデモバーは IPC `subscribe` イベントストリームを使用します
    （ポーリングなし）。
  - `Background`/`Bottom` レイヤーが通常ウィンドウより先にヒット判定
    されます。

大規模なデスクトップスイートより、軽量なバー／シェル構成をベースに
する方が簡単です。

## 設定

ファイル: `~/.config/sora/config.toml` — **変更を自動的にリロードします**。
不明なキーは無視され、不明なバインドは警告を出して破棄されます（タイプ
ミスでキーマップが壊れることはありません）。設定ファイルがなければ既定値
が適用されます。

### 完全な例

コメント付きのコピー用サンプルはリポジトリ直下の
[`config.example.toml`](../config.example.toml) にあります。最小構成:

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
speed = 1.0         # 全アニメーション共通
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
duration = 220      # ミリ秒、ベジェのみ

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
gestures = true          # 3 本指で横: ワークスペース、上: 一覧
swipe_fingers = 3        # または 4
pinch = "sora-shell toggle launcher"   # 3 本指以上。"" で無効

[input.mouse]
natural_scroll = false
accel = 1.0

[[monitor]]
name = "*"          # ネスト出力 NESTED-0 に一致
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
pinned = true       # フローティングにして全ワークスペースに表示
width = 900
height = 600
opacity = 0.95

[[window_rule]]
app_id = "mpv"
workspace = 3

[[layer_rule]]              # バー、ランチャー、通知
namespace = "sora-shell-*"  # 完全一致、または先頭と `*`
animate = false             # 自分で動くプログラム向け

# ctrl+alt+l / `sora-cli lock` 用のロック画面。
[lock]
background = "~/Pictures/wallpaper.png"   # または色
language = "ja"            # en uk es ja de fr pl
show_date = false          # 各要素を非表示にできます
# command = "swaylock"     # 別のロッカーを使う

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
arg = 1             # 0 始まりのワークスペースインデックス
```

### アニメーション

各イベントは `[animations]` の下に専用テーブルを持ちます。テーブルを書くと有効になり、
`enabled = false` で無効になります（`[animations]` に書くとすべて無効）。
このセクションがない場合、ウィンドウはズームと移動、ワークスペースはスライドします。

- イベント: `window_open` `window_close` `window_move` `fullscreen` `floating`
  `workspace` (既定で有効), `minimize` `restore` `special` `layer_open`
  `layer_close` `border` `pulse` `dim`
- ウィンドウとレイヤーのスタイル: `fade` `zoom` `popin` `slide` `drop` `squash` `none`
- ワークスペースのスタイル: `slide` `slidevert` `fade` `slidefade` `zoom` `stack` `none`
- カーブ: `soft` `smooth` `gentle` `bouncy` `snappy` `linear` `ease` `ease-in`
  `ease-out` `ease-in-out` `expo-out` `overshoot`, または `[animations.curves]` の名前: `{ stiffness, damping }` か `[x1, y1, x2, y2]`
- その他のキー: `side`（`auto` `top` `bottom` `left` `right`、`slide` 用）、`scale`（`zoom`/`popin` の開始サイズ）、`speed`、`duration`、`strength`（`pulse`、`dim`）

新しいタイルは、プログラムがタイルの大きさで描画してから現れ（最長 0.5 秒）、
同時に他のタイルが場所を空けます。
設定ウィンドウの ANIMATIONS ですべてのイベントを変更し、試すことができます。

`[[monitor]]` の `refresh` は省略できます。ネイティブセッションは推奨解像度で最速の
モードを、ネスト時は親モニターのレートを使います。ネイティブのモードは即時に変わりますが、
`"*"` ではなく出力名（`eDP-1`）を指定したルールで選ばれます。

**複数の画面。** 画面ごとに 1 つのワークスペースを表示します。別の画面に表示中のワークスペースへ
移動すると、その画面へ移ります。ポインターは画面が接する場所で行き来します。出力名を指定したルールの
`x` と `y`（論理ピクセル）が位置を決め、残りは右に並びます。ドラッグ中のウィンドウも一緒に移ります。
画面を外しても、ウィンドウは元のワークスペースに残ります。画面の数はワークスペースの数までです。
`SORA_NESTED_SCREENS=2` でネストしたウィンドウを 2 画面に分けて試せます。

ホットリロードで gap、角丸/半径、透過、ブラー、枠線色、ワークスペース数、
既定レイアウト、XKB レイアウト、モニターの scale/refresh が再起動なしで
反映されます。`exec-once` は起動時に一度だけ実行され、window rules は最初の
commit（`app_id` とタイトル送信後）に適用されます。

> 注意: **バインドの数字は人的（alt+1 = 最初のワークスペース）ですが、
> `arg` と IPC のインデックスは 0 始まりです**（`movetoworkspace
> arg = 1` は *2番目* のワークスペースへ移動します）。

### バインド リファレンス

| フィールド | 意味 |
| --- | --- |
| `keys` | 修飾キー（スペース区切り）: `super`、`shift`、`ctrl`、`alt` のいずれか（既定: `alt`） |
| `key` | キー名: 英字 `a`〜`z`、数字 `0`〜`9`、`enter`、`escape`、`tab`、`space`、`print`、矢印（`up`…）、`volumeup`/`volumedown`/`mute`/`micmute`、`playpause`、`brightnessup`/`brightnessdown`。ほかに `comma`, `period`, `slash`, `semicolon`, `minus`, `equal`, `nexttrack`, `prevtrack`, `play`, `pause`, `wheelup`, `wheeldown`。`keys = ""` で修飾キーなし |
| `action` | アクション（下の表） |
| `arg` | `workspace` / `movetoworkspace` の数値引数（ワークスペースインデックス、0 始まり） |
| `command` | `action = "spawn"` のシェルコマンド（必須） |
| `x`, `y` | `action = "resize"` のピクセル数（負の値で縮小） |
| `repeat` | `true`: キーを押している間繰り返す |
| `locked` | `true`: `spawn` バインドをロック画面でも有効にする |

### アクション

| アクション | 追加フィールド | 効果 |
| --- | --- | --- |
| `close` | — | フォーカス中のウィンドウを閉じる |
| `togglefloating` | — | フォーカス中ウィンドウのフローティング/タイリングを切り替え |
| `togglepin` | — | フローティングにして全ワークスペースに表示 |
| `focusoutput` / `movetooutput` | `output` (`next`、`prev` または名前) | 別の画面へ移動 / ウィンドウを移す |
| `togglemaximized` | — | 最大化/復元 |
| `togglefullscreen` | — | フルスクリーン/復元 |
| `toggleminimized` | — | 最小化/復元 |
| `focusnext` / `focusprev` | — | フォーカス循環 |
| `overview` | — | 全ワークスペースの一覧 |
| `zoomin` / `zoomout` | — | ポインター周辺を拡大・縮小 |
| `switchernext` / `switcherprev` | — | ウィンドウ切り替え: 修飾キーを押している間、全ウィンドウのライブサムネイルを表示。離すと決定、`escape` で取り消し |
| `swapnext` / `swapprev` | — | フォーカス中ウィンドウと隣を交換 |
| `focusleft` / `focusright` / `focusup` / `focusdown` | — | その方向の最も近いウィンドウへフォーカス |
| `swapleft` / `swapright` / `swapup` / `swapdown` | — | その方向のタイルと交換 |
| `resize` | `x`, `y` | リサイズ: フローティングは右/下へ拡大、タイル（`spiral`）は隣の境界を移動 |
| `togglesplit` | — | フォーカス中タイルの分割方向を反転（左右／上下） |
| `togglepseudo` | — | 疑似タイル: タイルの中央だけを使う |
| `togglespecial` / `movetospecial` | — | special ワークスペース（オーバーレイ）の表示切替／ウィンドウを送る |
| `workspacenext` / `workspaceprev` | — | 次／前の使用中ワークスペース |
| `layoutnext` | — | アクティブワークスペースのレイアウトを循環（`spiral` → `master` → `grid`） |
| `workspace` / `tag` | `arg` | ワークスペース／タグ `arg` へ切替 |
| `movetoworkspace` / `movetotag` | `arg` | フォーカス中ウィンドウをワークスペース／タグ `arg` へ移動 |
| `spawn` | `command` | コマンドを実行; 子プロセスは sora の Wayland ソケットを受け取りこのコンポジターに参加します |
| `lock` | — | ロッカーを起動、クラッシュ後は再起動 |
| `exit` | — | sora を終了 |

### 既定のキーバインド

主要な修飾キーは **Alt** です。ネスト構成（開発ループ）では `super` が
親セッションに取られるためです。スタンドアロンセッションでは `[[bind]]`
項目で再マッピングしてください。

| キー | アクション |
| --- | --- |
| `alt` + `enter` | ターミナルを開く（kitty、foot、alacritty、wezterm、xterm のうち最初に見つかったもの） |
| `alt` + `q` | フォーカス中ウィンドウを閉じる |
| `alt` + `v` | フローティング切り替え |
| `alt` + `f` | フルスクリーン切り替え |
| `alt` + `m` | 最小化/復元 |
| `alt shift` + `m` | 最大化切り替え |
| `alt` + `r` | タイリングレイアウトを循環（spiral → master → grid） |
| `alt` + `1`〜`9` | ワークスペースへ切替 |
| `alt shift` + `1`〜`9` | ウィンドウをワークスペースへ移動 |
| `alt` + `o` | ワークスペース一覧: クリック、ウィンドウのドラッグ、矢印、`tab`、`enter`、`1`…`9`、`q` で閉じる |
| `alt` + `tab` | ウィンドウ切り替え |
| `alt` + `h` / `j` | 前のウィンドウへフォーカス |
| `alt` + `k` / `l` | 次のウィンドウへフォーカス |
| `alt shift` + `h` / `j` | 前の隣と交換 |
| `alt shift` + `k` / `l` | 次の隣と交換 |
| `ctrl alt` + `l` | セッションをロック／クラッシュしたロッカーを再起動 |
| `alt` + `d`, `c`, `period` | ランチャー、クリップボード、絵文字 |
| `alt` + `a` / `t` / `s` | 左、上、右のパネル |
| `alt` + `i`, `u` | チャット、ToDo とタイマー |
| `alt` + `/` | キー一覧 |
| `alt` + `p` | ウィンドウを全ワークスペースに表示 |
| `alt` + `n` / `alt shift` + `n` | 次の画面 / ウィンドウを移す |
| `alt` + `=`, `-` | 画面の拡大、縮小 |
| `alt` + `b` | バーの表示を切り替え |
| `alt` + `comma`, `escape` | 設定、セッションメニュー |
| `alt` + `w` / `alt shift` + `w` | 壁紙を選ぶ、ランダムに変える |
| `print`, `alt` + `print`, `shift` + `print` | 範囲、ウィンドウ、画面のスクリーンショット |
| `alt shift` + `c` | 画面から色を取得 |
| メディアキー | 音量、マイク、明るさ、プレーヤー。ロック画面でも有効 |
| `alt shift` + `q` | sora を終了 |

親コンポジターは通常 Super を自分で使うため、`nested_modifier` で一つの設定を
両方の環境に使えます:

```toml
[general]
nested_modifier = "alt"

[input.mouse]
drag_modifier = "super"   # マウスでのウィンドウ移動/リサイズ（既定: alt）
focus_follows_mouse = true # ポインタを重ねるとフォーカス（既定: true）
```

バインドの `super` はネスト時には Alt、ネイティブセッションでは Super になります。

### マウス

- **タッチスクリーン**: タップでウィンドウにフォーカス、またはメニューを閉じる。複数の指にも対応。
- ウィンドウに **ポインタを重ねる**: 前面に出さずフォーカス（`focus_follows_mouse`）。
- ウィンドウ上の **クリック**: フォーカスして前面に表示。
- タイル上の **alt + 左ドラッグ**: レイアウトから取り出します。離した位置で再び
  タイルになり、ポインタ下のタイルの左・右・上・下に入ります（`master` と
  `grid` ではその前または後）。
- タイル上の **alt + 右ドラッグ**: 最も近い境界を動かします（`spiral` のみ）。
- フローティングウィンドウ上の **alt + 左ドラッグ**: 移動。フローティングのままです。
- フローティングウィンドウ上の **alt + 右ドラッグ**: リサイズ（エッジ付近
  ではそのエッジから、そうでなければ右下の角から; 最小 50×50）。
- ドラッグ/リサイズ中、ポインタ入力はコンポジター内部でのみ処理されます —
  クライアントは移動もクリックも受け取りません。

### ウィンドウ状態

クライアントは `xdg_toplevel` 経由で maximize / fullscreen / minimize を
要求できます; sora はそれらを適用し（最大化したフローティングウィンドウはバーの間の
領域を満たし、タイルは元の位置を保ちます。fullscreen はバーも含めて出力全体を
覆い、その上に残るのは overlay レイヤーとランチャーだけです。最小化ウィンドウは
非表示・入力対象外）、
フラグを `zwlr_foreign_toplevel_management_v1` 経由でタスクバーへ
ミラーリングします。

## IPC

ソケット: `$XDG_RUNTIME_DIR/sora.sock`（フォールバック `/tmp/sora.sock`）。
1 行のリクエスト、1 行のレスポンス。`sora-cli` は引数をそのまま
転送します:

| コマンド | レスポンス | 意味 |
| --- | --- | --- |
| `sora-cli workspaces` | `active=N count=M` | アクティブ + ワークスペース総数 |
| `sora-cli tags` | `tags active=N occupied=... layout=... count=M` | アクティブ／使用中タグ、現在のレイアウト、総数 |
| `sora-cli keyboard [next]` | `keyboard layout=ua index=N caps=on\|off name=...` | キーボード配列と Caps Lock。`keyboard next` で配列を切替 |
| `sora-cli workspace N` / `tag N` | `ok` | ワークスペース／タグ `N` へ切替（0 始まり） |
| `sora-cli movetoworkspace N` / `movetotag N` | `ok` | フォーカス中ウィンドウをワークスペース／タグ `N` へ移動 |
| `sora-cli layout [spiral\|master\|grid\|next]` | `layout <name>` | アクティブワークスペースのレイアウトを取得／切替 |
| `sora-cli focus next` / `prev` | `ok` | フォーカス循環（別名: `r`/`l`、`p`） |
| `sora-cli togglefloating` | `ok` | フローティング切り替え |
| `sora-cli togglepin` | `ok` | フォーカス中のウィンドウを全ワークスペースに表示 |
| `sora-cli close` | `ok` | フォーカス中ウィンドウを閉じる |
| `sora-cli activewindow` | `title WxH` | フォーカス中ウィンドウ情報（なければ `none`） |
| `sora-cli lock` | `ok` / `error: ...` | ロッカーを起動／再起動（解除はしない） |
| `sora-cli output [名前]` | `output name=eDP-1 size=… scale=… refresh=… rates=…` | 画面（名前なしは現在の画面）とリフレッシュレート |
| `sora-cli zoom [in\|out\|off\|N]` | `zoom 2.00` | ポインター周辺の拡大 |
| `sora-cli outputs` | `[{"name":"eDP-1","workspace":0,"focused":true,"x":0,…}]` | 全画面の JSON、左から右 |
| `sora-cli focusoutput [next\|prev\|名前]` / `movetooutput …` | `ok` / `error: …` | 別の画面へ移動 / ウィンドウを移す |
| `sora-cli theme` | `theme mode=auto scheme=dark` | テーマのモードと現在の状態 |
| `sora-cli reload` | `ok` / `error: …` | 設定を読み直し、誤りを報告 |
| `sora-cli lockstatus` | `unlocked` / `locked` / `locked no-locker` | ロック状態 |
| `sora-cli overview [on\|off\|toggle]` | `ok` | 全ワークスペースの一覧 |
| `sora-cli windows` | JSON の一覧 | 全ウィンドウを下から順に: id、タイトル、アプリ、ワークスペース、位置、状態 |
| `sora-cli focuswindow ID` | `ok` | `windows` のウィンドウへ移動 |
| `sora-cli awake [on\|off\|toggle]` | `awake on\|off` | `[idle]` をすべて止める |
| `sora-cli nightlight [on\|off\|auto\|toggle]` | `nightlight mode=… on=… temperature=…` | 暖かい色 |
| `sora-cli gamemode [on\|off\|toggle]` | `gamemode on\|off` | エフェクトもスリープもなし |
| `sora-cli screen [on\|off\|toggle]` | `screen on\|off` | ディスプレイ。入力があると点灯する |
| `sora-cli exit` | `ok` | sora を終了 |
| `sora-cli version` | `sora X.Y.Z` | バージョン |
| `subscribe` | イベントストリーム | 状態変化の長時間ストリーム |

どんなプログラムもソケットに直接話しかけられます（通常の unix ソケット、
接続ごとに1リクエスト）。`subscribe` を送ると接続はイベントストリームに
切り替わり、現在の `workspace active=N count=M`、
`tags active=N occupied=... layout=... count=M`、`activewindow <info>`、
`keyboard ...` の行を
即座に受け取った後、いずれかの値が変わるたびに 1 行ずつ受信します
（ポーリング不要）。

## 開発とテスト

```sh
cargo fmt
cargo clippy --all-targets
cargo test                     # 単体テスト（レイアウト、設定、IPC、状態、描画）
node shell/tests/ics.test.mjs
```

wlcs 互換性ゲート（事前ビルド済みの [wlcs](https://github.com/canonical/wlcs)
が必要）:

```sh
WLCS_BIN=/path/to/wlcs bash crates/sora-wlcs/conformance/run.sh
```

これは実物の `sora` バイナリを **headless cage 親の下**で起動し、公式の
Wayland 互換性スイートをそれに向けて実行し、失敗を
`crates/sora-wlcs/conformance/expected-failures.txt` と照合します（各項目
には書面による理由; 古い項目はフラグされます）。最後の完全な実行（アルファ 0.1）:
**121 通過、5 件の期待失敗、exit 0**。自分のセッションには決して触れません。

CI（GitHub Actions）は push ごとに fmt、`-D warnings` 付き clippy、ビルド、
テストを実行します。

## 既知の制限（アルファ 0.3）

- **単一 GPU**: 2 枚目のグラフィックカードにつないだ画面は映りません。1 枚のカードでの
  複数画面には対応していますが、実機では未検証です。
- **画面共有ポータルは未同梱**: 画面キャプチャは `wlr-screencopy` で動作
  しますが、PipeWire 画面共有には外部ポータル（例:
  `xdg-desktop-portal-wlr`）が必要です。XWayland は実装済みです。
- **`xdg-decoration` はサーバーサイドのみ**: sora は
  `zxdg_decoration_manager_v1` を公開し、常に `Mode::ServerSide` を返します
  （装飾は細い SDF 枠線のみ）。プロトコル未対応のクライアントは自前の
  タイトルバーを描く場合があります。
- **スケール**の既定値は、ネスト時は親セッションの値、ネイティブでは 1.0 です。
  `[[monitor]]` の `scale` で変更できます。
- ポインタ入力互換性テスト（合成注入）は未実施 — uinput または
  プロセス内ハーネスが必要。

### トラブルシューティング

- **ターミナルがタイリングでなく最大化で開く**: ターミナル自身の状態
  キャッシュを確認（kitty: `~/.cache/kitty/main.json` の
  `"window-state"`）。古い `"maximized"` エントリは起動ごとに復元されます。
- **クライアントが表示されない**: sora のソケットに向ける必要があります —
  `WAYLAND_DISPLAY=sora-0 <app>`。
- **デバッグ**: `RUST_LOG=sora=debug sora` で入力、レイアウト、IPC のログ。

## コントリビュート

バグ報告と pull request は歓迎します。開発フローを維持してください:
提出前に `cargo fmt` + `cargo clippy` + `cargo test` が clean なこと;
プロトコルに見える変更には wlcs ゲートを再実行してください。コミット
メッセージは英語; 公開済みの履歴はリベースしないこと。

## ライセンス

MIT — [LICENSE](../LICENSE) を参照。