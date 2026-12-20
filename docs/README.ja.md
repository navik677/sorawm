# sora

**[🇬🇧 English](../README.md)** · **[🇺🇦 Українська](README.uk.md)** · **[🇯🇵 日本語](README.ja.md)** · **[🇪🇸 Español](README.es.md)**

[![CI](https://github.com/navik677/sorawm/actions/workflows/ci.yml/badge.svg)](https://github.com/navik677/sorawm/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](../LICENSE)
![Status](https://img.shields.io/badge/status-alpha%200.1-orange.svg)

> **⚠️ アルファ 0.1** — 初期のプレリリースです。バグ、荒削りな箇所、
> 破壊的な変更があり得ます。ネストされた環境での実用的なデイリー
> ドライバーとしてはすでに使えますが、ログインマネージャーの唯一の
> セッションとして組み込むのはまだ時期尚早です。

[Hyprland](https://hyprland.org) にインスパイアされた、
[smithay](https://github.com/Smithay/smithay) 上に書かれた Rust 製の
タイリング Wayland コンポジターです。

名前 *sora*（空）は日本語で「空」を意味します。

## 目的

- **純 Wayland 上の Hyprland 風タイリング体験**: spiral dwindle レイアウト、
  ワークスペース、高速キーバインド、滑らかなアニメーション — X11 の
  習慣を後からくっつけたものではありません。
- **コンポジターはコアのみ**: sora が実装するのはウィンドウ管理のコアだけ。
  バー、ランチャー、ロック画面、タスクバーは *外部* のシェルモジュール
  （例: [Quickshell](https://quickshell.outfoxxed.me/) の設定）であり、
  標準 Wayland プロトコルと hyprctl 風の IPC ソケットで結合されます。
- **プロトコル準拠を最優先に**: wlcs 互換性ゲートが、実コンポジターを公式
  Wayland テストスイートに対して実行します。sora が意図的に落ちる少数の
  テストについては、理由を明記した allowlist を持たせます。
- **読めるコードベース**: 小さなクレート、単体テスト済みの純粋なレイアウト
  エンジン、すべての設計判断とその根拠を記録した `HANDOFF.md`。

## 機能

### タイリングとウィンドウ
- ワークスペースごとの spiral dwindle レイアウト（新しいウィンドウは
  フォーカス中のウィンドウを分割; 分割方向はウィンドウのアスペクト比に
  応じる）
- Hyprland 風のワークスペース切替アニメーション（carousel スライド）
- フローティングウィンドウ: 切り替え、ポインタによるドラッグ、エッジからの
  リサイズ
- タイリングウィンドウ間の隙間（gap）を設定可能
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
  の上に描画; 死んだロッククライアントは自動でアンロック）
- アイドル抑制: `zwp_idle_inhibit_manager_v1`
- IPC 制御ソケット + `sora-cli` フロントエンド（hyprctl 風）

### レンダリング
- damage 追跡付きの独自 GLES レンダリングパイプライン
- ばねベースのアニメーション: 表示時のフェードイン、ワークスペース切替の
  スライド
- フォーカス枠線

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

意図的に先送り（バックログ）: blur、Xwayland、portal/画面共有、真の
マルチモニター（winit バックエンドはウインドウ1つ分; 前提として DRM
バックエンドが必要）。

`HANDOFF.md` に完全な意思決定ログ、検証済みの挙動、既知の制限を記録して
います。`PLAN.md` はマイルストーンロードマップへの案内です。

## アーキテクチャ

```
crates/
  sora/               コンポジター
    main.rs             イベントループ、レンダリング経路、キーバインド処理
    state.rs            プロトコルハンドラ、ウィンドウマップ、フォーカス、
                        レイアウトとの橋渡し
    layout.rs           純粋な dwindle エンジン（wayland 依存なし、テスト済み）
    zwlr_toplevel.rs    zwlr-foreign-toplevel サーバー
    ipc.rs              unix ソケット制御インターフェース
    config.rs           TOML 設定（キーバインド、ワークスペース、gap）
    anim.rs             ばねアニメーションヘルパー
  sora-cli/           薄い IPC クライアント（`sora-cli workspaces` 等）
  sora-wlcs/           wlcs 互換性ゲートのハーネス
  test-client/         プロトコルプローブ: --lock, --toplevels, --inhibit
examples/
  quickshell-sora-demo/ デモバーシェル（Quickshell）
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
cargo install --path crates/sora
cargo install --path crates/sora-cli
```

`sora` と `sora-cli` が `~/.cargo/bin` にインストールされます。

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

### シェル付き（Quickshell デモバー）

```sh
cp -r examples/quickshell-sora-demo ~/.config/quickshell/sora-demo
WAYLAND_DISPLAY=sora-0 quickshell -c sora-demo
```

デモバーはワークスペース、タスクバー、時計を表示します。sora との通信は
`sora-cli` 経由のみ（バイナリのパスは `SORA_CLI=/path/to/sora-cli` で
上書き可能）。

## 設定

ファイル: `~/.config/sora/config.toml` — **変更を自動的にリロードします**。
不明なキーは無視され、不明なバインドは警告を出して破棄されます（タイプ
ミスでキーマップが壊れることはありません）。設定ファイルがなければ既定値
が適用されます。

### 完全な例

```toml
[general]
workspaces = 4      # ワークスペース数（既定: 4）
gap = 6             # タイリングウィンドウ間の論理ピクセル、0 = なし（既定: 0）

# alt+enter でターミナルを起動（既定）。
[[bind]]
keys = "alt"
key = "enter"
action = "spawn"
command = "kitty"

# alt+shift+2 でフォーカス中のウィンドウをワークスペース 2 へ移動。
[[bind]]
keys = "alt shift"
key = "2"
action = "movetoworkspace"
arg = 1             # 0 始まりのワークスペースインデックス
```

> 注意: **バインドの数字は人的（alt+1 = 最初のワークスペース）ですが、
> `arg` と IPC のインデックスは 0 始まりです**（`movetoworkspace
> arg = 1` は *2番目* のワークスペースへ移動します）。

### バインド リファレンス

| フィールド | 意味 |
| --- | --- |
| `keys` | 修飾キー（スペース区切り）: `super`、`shift`、`ctrl`、`alt` のいずれか（既定: `alt`） |
| `key` | キー名: 英字 `a`〜`z`、数字 `1`〜`9`、`enter` |
| `action` | アクション（下の表） |
| `arg` | `workspace` / `movetoworkspace` の数値引数（ワークスペースインデックス、0 始まり） |
| `command` | `action = "spawn"` のシェルコマンド（必須） |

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
| `workspace` | `arg` | ワークスペース `arg` へ切替 |
| `movetoworkspace` | `arg` | フォーカス中ウィンドウをワークスペース `arg` へ移動 |
| `spawn` | `command` | コマンドを実行; 子プロセスは sora の Wayland ソケットを受け取りこのコンポジターに参加します |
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
| `alt` + `1`〜`9` | ワークスペースへ切替 |
| `alt shift` + `1`〜`9` | ウィンドウをワークスペースへ移動 |
| `alt` + `h` / `j` | 前のウィンドウへフォーカス |
| `alt` + `k` / `l` | 次のウィンドウへフォーカス |
| `alt shift` + `h` / `j` | 前の隣と交換 |
| `alt shift` + `k` / `l` | 次の隣と交換 |
| `alt shift` + `q` | sora を終了 |

### マウス

- ウィンドウ上の **クリック**: フォーカス（click-to-focus）。
- フローティングウィンドウ上の **alt + 左ドラッグ**: 移動。
- フローティングウィンドウ上の **alt + 右ドラッグ**: リサイズ（エッジ付近
  ではそのエッジから、そうでなければ右下の角から; 最小 50×50）。
- ドラッグ/リサイズ中、ポインタ入力はコンポジター内部でのみ処理されます —
  クライアントは移動もクリックも受け取りません（Hyprland 風）。

### ウィンドウ状態

クライアントは `xdg_toplevel` 経由で maximize / fullscreen / minimize を
要求できます; sora はそれらを適用します（maximized と fullscreen は
タイリングゾーンを満たす; 最小化されたウィンドウは非表示で入力を
スキップ）し、フラグを `zwlr_foreign_toplevel_management_v1` 経由で
タスクバーへミラーリングします。

## IPC

ソケット: `$XDG_RUNTIME_DIR/sora.sock`（フォールバック `/tmp/sora.sock`）。
1 行のリクエスト、1 行のレスポンス — hyprctl 風。`sora-cli` は引数をそのまま
転送します:

| コマンド | レスポンス | 意味 |
| --- | --- | --- |
| `sora-cli workspaces` | `active=N count=M` | アクティブ + ワークスペース総数 |
| `sora-cli workspace N` | `ok` | ワークスペース `N` へ切替（0 始まり） |
| `sora-cli movetoworkspace N` | `ok` | フォーカス中ウィンドウをワークスペース `N` へ移動 |
| `sora-cli focus next` / `prev` | `ok` | フォーカス循環（別名: `r`/`l`、`p`） |
| `sora-cli togglefloating` | `ok` | フローティング切り替え |
| `sora-cli close` | `ok` | フォーカス中ウィンドウを閉じる |
| `sora-cli activewindow` | `title WxH` | フォーカス中ウィンドウ情報（なければ `none`） |
| `sora-cli exit` | `ok` | sora を終了 |
| `sora-cli version` | `sora X.Y.Z` | バージョン |

どんなプログラムもソケットに直接話しかけられます（通常の unix ソケット、
接続ごとに1リクエスト）。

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
- **Xwayland なし、portal/画面共有なし、blur なし**（意図的なバックログ）。
- **`xdg-decoration` なし**: CSD クライアント（kitty、GTK レイヤーシェル
  アプリ）は自前の装飾を描画; sora は描画しません。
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