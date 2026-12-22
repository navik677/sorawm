# sora

**[🇬🇧 English](../README.md)** · **[🇺🇦 Українська](README.uk.md)** · **[🇯🇵 日本語](README.ja.md)** · **[🇪🇸 Español](README.es.md)**

[![CI](https://github.com/navik677/sorawm/actions/workflows/ci.yml/badge.svg)](https://github.com/navik677/sorawm/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](../LICENSE)
![Status](https://img.shields.io/badge/status-alpha%200.1-orange.svg)

> **⚠️ アルファ 0.1** — 初期のプレリリースです。バグ、荒削りな箇所、
> 破壊的な変更があり得ます。ネストされた環境での実用的なデイリー
> ドライバーとしてはすでに使えますが、ログインマネージャーの唯一の
> セッションとして組み込むのはまだ時期尚早です。

アニメーションを備えた、
[smithay](https://github.com/Smithay/smithay) 上に書かれた Rust 製の
タイリング Wayland コンポジターです。

名前 *sora*（空）は日本語で「空」を意味します。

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
- フォーカス循環、隣接ウィンドウとの入れ替え
- ウィンドウ状態: クライアントからの maximize / fullscreen / minimize 要求
  （`xdg_toplevel` 要求を尊重し、タスクバーへミラーリング）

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
- IPC 制御ソケット + `sora-cli` フロントエンド

### レンダリング
- damage 追跡付きの独自 GLES レンダリングパイプライン
- 出力のリフレッシュレートに合わせたばねベースのアニメーション: ウィンドウの
  開閉とタイル移動、ワークスペース切替のスライド
- 角丸、SDF のアクティブ／非アクティブ枠線、フローティングシャドウ、
  半透明ウィンドウ／レイヤー背後の Dual Kawase ブラー
- `[appearance]` による外観設定（ホットリロード）

### 工学
- ホットリロード対応の TOML 設定（`~/.config/sora/config.toml`）
- レイアウトエンジンと設定パーサーの単体テスト
- headless cage 親の下で動く wlcs 互換性ゲート（自分のセッションには
  絶対に触れない）
- GitHub Actions CI: fmt + clippy（`-D warnings`）+ ビルド + テスト

## 状態 — アルファ 0.1

ロードマップの M0〜M6 は機能として完了しています（基盤、タイリング、
入力/フォーカス、レンダリングとアニメーション、シェル統合、仕上げ）。
互換性ゲートは green: **121 テスト通過 + 5 件の期待失敗**
（書面による理由付き allowlist 済み）。

意図的に先送り（バックログ）: 画面共有用の外部 PipeWire ポータル、真の
マルチモニター（winit バックエンドはウインドウ1つ分; 前提として DRM
バックエンドが必要）。ブラー・角丸・枠線・透過のエフェクト、XWayland、
`wlr_screencopy` は実装済みです。

`HANDOFF.md` に完全な意思決定ログ、検証済みの挙動、既知の制限を記録して
います。`PLAN.md` はマイルストーンロードマップへの案内です。

## アーキテクチャ

```
crates/
  sora/               コンポジター
    main.rs             イベントループ、レンダリング経路、キーバインド処理
    state.rs            プロトコルハンドラ、ウィンドウマップ、フォーカス、
                        レイアウトとの橋渡し
    render.rs           GLES シーン、角丸、枠線、ブラー、winit フレーム
    layout.rs           純粋なレイアウトエンジン: spiral/master/grid（wayland 非依存）
    zwlr_toplevel.rs    zwlr-foreign-toplevel サーバー
    ipc.rs              unix ソケット制御インターフェース
    config.rs           TOML 設定（キーバインド、ワークスペース、gap）
    effects.rs          [animations] config, styles and curves (pure)
    anim.rs             ばねアニメーションヘルパー
  sora-cli/           薄い IPC クライアント（`sora-cli workspaces` 等）
  sora-wlcs/           wlcs 互換性ゲートのハーネス
  test-client/         プロトコルプローブ: --lock, --toplevels, --inhibit
examples/
  quickshell-sora-demo/ Gruvbox/amber の暖色系ボトムバー（Quickshell）
    Osd.qml             音量・輝度・配列・電源・ネットワーク・メディアの OSD
  config.gruvbox.toml   対応する暖色系テーマ設定例
```

データフロー: キーボード/ポインタの入力は winit バックエンドから届き、
smithay の入力機構を経て `state.rs` に届きます。`state.rs` がウィンドウ
マップを所有し、純粋な `layout.rs` エンジンにウィンドウの配置位置を問い
ます。クライアントには標準準拠の Wayland コンポジターとして見え、シェル
には外部 toplevel と IPC ソケットとして見えます。シェル固有のものは一切
コンパイルされません。

## ビルド

### 要件

- Wayland セッションのある Linux（sora は現在 **ネスト**、すなわち既存の
  セッションの中で動作します — 開発・日常使いの構成です）
- 新しい安定版 Rust（edition 2024 → Rust **1.85+**; 開発は 1.100 で実施）
- システムライブラリ（Fedora）:

```sh
sudo dnf install rust cargo libwayland libxkbcommon libinput libseat \
  gbm mesa-libEGL mesa-libGL libdrm systemd-udev
```

他のディストリビューション: `libwayland`、`libxkbcommon`、`libinput`、
`libseat`、`libgbm`、`egl`/`gl`、`libdrm`、`libudev` の相当パッケージ。

### ビルド

```sh
cargo build            # debug → target/debug/sora
cargo build --release  # → target/release/sora
```

### インストール

```sh
packaging/install.sh
```

これ一つで、release バイナリをビルドし、`sora`・`sora-cli`・`sora-session` を
`/usr/local/bin` にインストール（`sudo` を使用）、ログインマネージャー（SDDM、
GDM、greetd フロントエンド）に **sora** セッションを登録し、既定の
Gruvbox/amber 設定とバーを `~/.config` に作成します。既存のファイルは決して
上書きしません。不足している任意プログラム（ロッカー、バー、ランチャー、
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

出力のホットプラグと multi-GPU は未実装で、ネイティブバックエンドは実機での
検証がまだ必要です。別のセッションも残しておいてください。

### ロック画面

`ctrl+alt+l` または `sora-cli lock` で `[lock] command` を実行します。既定では
`swaylock`・`hyprlock`・`gtklock`・`waylock` のうち最初に見つかったものです。
`ext-session-lock-v1` クライアントなら何でも使えます。

ロッカーがクラッシュした場合、プロトコルの要求どおりセッションは暗い赤の画面
で**ロックされたまま**になります。`ctrl+alt+l` でロッカーを再起動できます
（この状態ではバインドに無くても常に有効）。別の TTY や SSH から
`sora-cli lock` を実行することもできます。ロックを解除できるのはロッカーだけ
です。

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
width = 900
height = 600
opacity = 0.95

[[window_rule]]
app_id = "mpv"
workspace = 3

# ctrl+alt+l / `sora-cli lock` 用のロッカー。
[lock]
command = "swaylock"

[autostart]
exec-once = [
  "quickshell -c sora-demo",
  "swaybg -i ~/Pictures/wallpaper.png",
  "wl-paste --watch cliphist store",
  "mako",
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
- カーブ: `smooth` `gentle` `bouncy` `snappy` `linear` `ease` `ease-in`
  `ease-out` `ease-in-out` `expo-out` `overshoot`, または `[animations.curves]` の名前: `{ stiffness, damping }` か `[x1, y1, x2, y2]`
- その他のキー: `side`（`auto` `top` `bottom` `left` `right`、`slide` 用）、`scale`（`zoom`/`popin` の開始サイズ）、`speed`、`duration`、`strength`（`pulse`、`dim`）

`[[monitor]]` の `refresh` は省略できます。ネイティブセッションは推奨解像度で最速の
モードを、ネスト時は親モニターのレートを使います。ネイティブのモードは起動時にのみ、
`"*"` ではなく出力名（`eDP-1`）を指定したルールで選ばれます。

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
| `key` | キー名: 英字 `a`〜`z`、数字 `1`〜`9`、`enter`. ほかに `comma`, `period`, `slash`, `semicolon`, `minus`, `equal`, `nexttrack`, `prevtrack`, `play`, `pause`, `wheelup`, `wheeldown`。`keys = ""` で修飾キーなし |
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
| `togglemaximized` | — | 最大化/復元 |
| `togglefullscreen` | — | フルスクリーン/復元 |
| `toggleminimized` | — | 最小化/復元 |
| `focusnext` / `focusprev` | — | フォーカス循環 |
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
| `alt` + `enter` | kitty を起動（既定ターミナル） |
| `alt` + `q` | フォーカス中ウィンドウを閉じる |
| `alt` + `v` | フローティング切り替え |
| `alt` + `f` | フルスクリーン切り替え |
| `alt` + `m` | 最小化/復元 |
| `alt shift` + `m` | 最大化切り替え |
| `alt` + `r` | タイリングレイアウトを循環（spiral → master → grid） |
| `alt` + `1`〜`9` | ワークスペースへ切替 |
| `alt shift` + `1`〜`9` | ウィンドウをワークスペースへ移動 |
| `alt` + `h` / `j` | 前のウィンドウへフォーカス |
| `alt` + `k` / `l` | 次のウィンドウへフォーカス |
| `alt shift` + `h` / `j` | 前の隣と交換 |
| `alt shift` + `k` / `l` | 次の隣と交換 |
| `ctrl alt` + `l` | セッションをロック／クラッシュしたロッカーを再起動 |
| `alt shift` + `q` | sora を終了 |

親コンポジターは通常 Super を自分で使うため、`nested_modifier` で一つの設定を
両方の環境に使えます:

```toml
[general]
nested_modifier = "alt"

[input.mouse]
drag_modifier = "super"   # フローティングの移動/リサイズ（既定: alt）
focus_follows_mouse = true # ポインタを重ねるとフォーカス（既定: true）
```

バインドの `super` はネスト時には Alt、ネイティブセッションでは Super になります。

### マウス

- ウィンドウに **ポインタを重ねる**: 前面に出さずフォーカス（`focus_follows_mouse`）。
- ウィンドウ上の **クリック**: フォーカスして前面に表示。
- フローティングウィンドウ上の **alt + 左ドラッグ**: 移動。
- フローティングウィンドウ上の **alt + 右ドラッグ**: リサイズ（エッジ付近
  ではそのエッジから、そうでなければ右下の角から; 最小 50×50）。
- ドラッグ/リサイズ中、ポインタ入力はコンポジター内部でのみ処理されます —
  クライアントは移動もクリックも受け取りません。

### ウィンドウ状態

クライアントは `xdg_toplevel` 経由で maximize / fullscreen / minimize を
要求できます; sora はそれらを適用します（maximized はバーより下のタイリングゾーン、
fullscreen は出力全体を覆い、最小化ウィンドウは非表示・入力対象外）し、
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
| `sora-cli close` | `ok` | フォーカス中ウィンドウを閉じる |
| `sora-cli activewindow` | `title WxH` | フォーカス中ウィンドウ情報（なければ `none`） |
| `sora-cli lock` | `ok` / `error: ...` | ロッカーを起動／再起動（解除はしない） |
| `sora-cli lockstatus` | `unlocked` / `locked` / `locked no-locker` | ロック状態 |
| `sora-cli exit` | `ok` | sora を終了 |
| `sora-cli version` | `sora X.Y.Z` | バージョン |
| `subscribe` | イベントストリーム | 状態変化の長時間ストリーム |

どんなプログラムもソケットに直接話しかけられます（通常の unix ソケット、
接続ごとに1リクエスト）。`subscribe` を送ると接続はイベントストリームに
切り替わり、現在の `workspace active=N count=M`、
`tags active=N occupied=... layout=... count=M`、`activewindow <info>` の行を
即座に受け取った後、いずれかの値が変わるたびに 1 行ずつ受信します
（ポーリング不要）。

## 開発とテスト

```sh
cargo fmt
cargo clippy --all-targets
cargo test                     # 単体テスト（レイアウトエンジン、設定パーサー）
```

wlcs 互換性ゲート（事前ビルド済みの [wlcs](https://github.com/Smithay/wlcs)
が必要）:

```sh
WLCS_BIN=/path/to/wlcs bash crates/sora-wlcs/conformance/run.sh
```

これは実物の `sora` バイナリを **headless cage 親の下**で起動し、公式の
Wayland 互換性スイートをそれに向けて実行し、失敗を
`crates/sora-wlcs/conformance/expected-failures.txt` と照合します（各項目
には書面による理由; 古い項目はフラグされます）。現状: **121 通過、5 件の
期待失敗、exit 0**。自分のセッションには決して触れません。

CI（GitHub Actions）は push ごとに fmt、`-D warnings` 付き clippy、ビルド、
テストを実行します。

## 既知の制限（アルファ 0.1）

- **単一モニター**: winit バックエンドはウインドウ内; 真のマルチモニターに
  は DRM バックエンドが必要（バックログ）。
- **画面共有ポータルは未同梱**: 画面キャプチャは `wlr-screencopy` で動作
  しますが、PipeWire 画面共有には外部ポータル（例:
  `xdg-desktop-portal-wlr`）が必要です。XWayland は実装済みです。
- **`xdg-decoration` はサーバーサイドのみ**: sora は
  `zxdg_decoration_manager_v1` を公開し、常に `Mode::ServerSide` を返します
  （装飾は細い SDF 枠線のみ）。プロトコル未対応のクライアントは自前の
  タイトルバーを描く場合があります。
- **分数スケーリング**は親セッションのウィンドウから継承。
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