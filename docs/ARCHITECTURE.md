# Visual Novel Launcher アーキテクチャ

[現行仕様](SPEC.md) · [用語集](GLOSSARY.md) · [検証手順](TESTING.md) · [計画](plans/README.md)

軽量ヘキサゴナル（Ports & Adapters）＋ 状態機械（`LaunchState`）＋ Cargo workspace 分割を採用し、依存の向きを外から内への一方向に制限している。

## ファイル構成

```text
Cargo.toml                       # Rust (edition 2024) Cargo workspace 定義
Cargo.lock                       # 依存バージョン固定
crates/
  vnl-domain/                    # 純粋ドメイン・型・不変条件・状態機械（OS / UI 依存なし）
    src/
      lib.rs
      profile.rs                 # Profile / AppSettings・並替・バリデーション・サマリー
      display.rs                 # DisplayMode / DisplayModeRequest
      launch.rs                  # LaunchTarget / LaunchState 状態機械
      icon.rs                    # OS 非依存 RawIcon
      tray.rs                    # ScreenRect / TrayWorkArea / TrayEvent
  vnl-app/                       # ユースケース・Port(trait)・PlatformCapabilities（OS / UI 依存なし）
    src/
      lib.rs
      capabilities.rs            # PlatformCapabilities（DPI 上書き可否・対応拡張子・保存先フォルダ）
      ports.rs                   # Display / Dpi / TargetResolver / Process / Icon / Tray / Storage / Clock Port
      services.rs                # AppServices（Port 集約・起動日時記録・アイコン一括取得）
      launcher.rs                # 起動シーケンス（復元順序保証・前駆プロセス 10 秒猶予・Fake Port テスト）
  vnl-storage-json/              # profiles.json / settings.json 永続化（PascalCase 後方互換）
    src/
      lib.rs                     # JsonStorageAdapter（StoragePort 実装・互換テスト）
  vnl-platform-windows/          # Win32 アダプタ（gpui 非依存）
    src/
      lib.rs                     # windows_capabilities・UTF-16 変換ヘルパー
      clock.rs                   # GetLocalTime・単調時計・スリープ（ClockPort）
      display.rs                 # EnumDisplaySettingsW / ChangeDisplaySettingsW・Drop 復元（DisplayPort）
      dpi.rs                     # GetDpiForSystem / AppCompatFlags\Layers 一時適用と Drop 復元（DpiPort）
      shortcut.rs                # IShellLinkW / IPersistFile COM による .lnk 解決
      single_instance.rs         # 名前付き Mutex による多重起動防止と既存インスタンス前面化通知
      cmdline.rs                 # CommandLineToArgvW 引数分割と LocalFree 解放
      target_resolver.rs         # 登録ファイル解決（TargetResolverPort）
      process.rs                 # ShellExecuteExW 起動・ToolHelp スナップショット・PID 監視・終了待機（ProcessPort）
      icon.rs                    # SHGetFileInfoW / GetDIBits によるアイコン抽出（IconPort）
      tray.rs                    # Shell_NotifyIconW 常駐・右クリックメニュー・作業領域取得（TrayPort）
  vnl-ui/                        # GPUI 共通 UI（windows 非依存）
    src/
      lib.rs
      theme.rs                   # クールスレート系モダンダークパレット・寸法定数
      text_input.rs              # フォーカス・クリップボード・日本語 IME 対応テキスト入力
      runtime.rs                 # AppRuntime・ウィンドウ/トレイ制御・起動イベント購読
      mini_launcher.rs           # タスクトレイ用ミニランチャー（PopUp ウィンドウ）
      main_window.rs             # LauncherApp 状態管理・ドラッグ＆ドロップ・画面組み立て
      components/
        mod.rs
        widgets.rs               # RenderImage 変換・バッジ・共通ボタン/チェックボックス
        header.rs                # コンパクトヘッダー・表示切替・ウィンドウ操作
        footer.rs                # スリムフッター・DPI/表示情報・起動ボタン
        profile_card.rs          # 横長カード／正方形カード／リスト・ドラッグプレビュー
        context_menu.rs          # 右クリックメニュー・左上ハンバーガーメニュー
        modal_profile.rs         # 追加／編集モーダル
        modal_confirm.rs         # 削除確認モーダル
  vnl-bin/                       # Composition Root（依存の組み立て・配布バイナリ VisualNovelLauncher）
    src/
      main.rs                    # アダプタ組み立て・GPUI 起動・ウィンドウ終了フック
scripts/
  setup-toolchain.ps1            # toolchain/ フォルダ完結のポータブル Rust ツールチェーン導入
  toolchain.ps1                  # プロセスローカル PATH 設定（システム環境非汚染）
build-release.ps1                # Release ビルドと配布フォルダ出力
verify.ps1                       # 検証ゲートスクリプト（Docs / Code / All）
.github/workflows/build.yml      # push 時の検証・ビルド CI
.github/workflows/release.yml    # Release 公開時の ZIP 生成・アップロード
```

## クレート責務と依存方向

```mermaid
flowchart LR
  bin["vnl-bin"] --> ui["vnl-ui"]
  bin --> win["vnl-platform-windows"]
  bin --> store["vnl-storage-json"]
  ui --> app["vnl-app"]
  win --> app
  store --> app
  app --> domain["vnl-domain"]
  ui --> domain
  win --> domain
  store --> domain
```

| クレート | 主な責務 | 内部依存 | 禁止する外部依存 |
| --- | --- | --- | --- |
| `vnl-domain` | `Profile` / `AppSettings` / `DisplayMode` / `LaunchState` / バリデーション / 並び替え | なし | `gpui`, `windows`, `rfd` |
| `vnl-app` | Port 定義、`PlatformCapabilities`、`AppServices`、起動オーケストレーション | `vnl-domain` | `gpui`, `windows`, `rfd` |
| `vnl-storage-json` | `StoragePort` の JSON 実装（PascalCase 互換・BOM 対応） | `vnl-domain`, `vnl-app` | `gpui`, `windows` |
| `vnl-platform-windows` | Win32 各 Port 実装（表示切替・DPI・ショートカット・プロセス・アイコン・トレイ・時計） | `vnl-domain`, `vnl-app` | `gpui` |
| `vnl-ui` | GPUI メインウィンドウ、ミニランチャー、コンポーネント群、IME 対応入力 | `vnl-domain`, `vnl-app` | `windows` |
| `vnl-bin` | 実行時依存の組み立て（Composition Root）、バイナリ `VisualNovelLauncher` | 全クレート | - |

## 起動シーケンスの依存関係

```text
LauncherApp::launch_selected / MiniLauncherApp::launch_at
  └─ vnl_ui::runtime::start_launch ──▶ vnl_app::run_launch_sequence (worker thread)
       ├─ TargetResolverPort::resolve (WindowsTargetResolverAdapter)
       ├─ DisplayPort::apply ──▶ RestoreGuard (Drop / restore で必ず復元)
       ├─ DpiPort::apply_ignore_scaling ──▶ RestoreGuard (Drop / restore で必ず復元)
       ├─ ProcessPort::capture_pids / launch / find_new_pid / wait_for_pid_exit
       └─ 復元順序: DPI 復元 → RestoreDelayMs 待機 (ClockPort::sleep) → 表示モード復元
```
