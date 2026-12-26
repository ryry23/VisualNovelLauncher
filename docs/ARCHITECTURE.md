# Visual Novel Launcher アーキテクチャ

[現行仕様](SPEC.md) · [検証手順](TESTING.md) · [計画](plans/README.md)

## ファイル構成

```text
Cargo.toml                   # Rust (edition 2024) + GPUI 0.3 プロジェクト定義
Cargo.lock                   # 依存バージョン固定
src/
  main.rs                    # エントリポイント・GPUI 起動・ウィンドウ終了フック
  model.rs                   # AppProfile / AppSettings モデル・profiles.json / settings.json 読込/保存
  win32/
    mod.rs                   # UTF-16 変換ヘルパー・ローカル時刻取得
    display.rs               # EnumDisplaySettingsW / ChangeDisplaySettingsW 表示切替・復帰
    dpi.rs                   # GetDpiForSystem / AppCompatFlags\Layers 一時適用と Drop 復元
    shortcut.rs              # IShellLinkW / IPersistFile COM による .lnk 解決
    cmdline.rs               # CommandLineToArgvW 引数分割と LocalFree 解放
    icon.rs                  # SHGetFileInfoW / GetDIBits によるアイコン抽出・RenderImage 化
    launch.rs                # LaunchInfo 解決・ShellExecuteExW 起動
    process.rs               # ToolHelp スナップショット・新規ターゲット監視（10 秒猶予）
    tray.rs                  # Shell_NotifyIconW トレイ常駐・右クリックメニュー・作業領域取得
  ui/
    mod.rs                   # UI モジュール入口
    theme.rs                 # クールスレート系モダンダークパレット・寸法定数
    text_input.rs            # 日本語 IME（EntityInputHandler）対応テキスト入力
    runtime.rs               # AppRuntime 共有状態・ウィンドウ/トレイ制御・起動オーケストレーション
    mini_launcher.rs         # タスクトレイ用ミニランチャー（PopUp ウィンドウ）
    app.rs                   # メイン画面・左上メニュー・追加/編集モーダル・削除確認
scripts/
  setup-toolchain.ps1        # toolchain/ フォルダ完結のポータブル Rust ツールチェーン導入
  toolchain.ps1              # プロセスローカル PATH 設定（システム環境非汚染）
build-release.ps1            # Release ビルドと配布フォルダ出力
verify.ps1                   # 検証ゲートスクリプト（Docs / Code / All）
.github/workflows/build.yml  # push 時の検証・ビルド CI
.github/workflows/release.yml# Release 公開時の ZIP 生成・アップロード
```

## モジュール責務

| 区分 | モジュール | 責務 |
| --- | --- | --- |
| Entry | `src/main.rs` | GPUI アプリ起動、`AppRuntime` 初期化、トレイイベントループ開始 |
| Model / Storage | `src/model.rs` | `AppProfile` / `AppSettings` と EXE 同フォルダ `profiles.json` / `settings.json` の永続化 |
| UI Runtime | `src/ui/runtime.rs` | トレイ・メイン/ミニウィンドウ管理、終了制御、起動オーケストレーション |
| UI (GPUI) | `src/ui/app.rs` | 一覧表示、左上ハンバーガーメニュー、追加/編集/削除/並替、ドラッグ＆ドロップ |
| UI (GPUI) | `src/ui/mini_launcher.rs` | タスクトレイ左クリックで開くミニランチャー（1 行一覧＋ホバー時設定表示） |
| UI (GPUI) | `src/ui/text_input.rs` | フォーカス・クリップボード・日本語 IME 対応テキスト入力 |
| UI (GPUI) | `src/ui/theme.rs` | 配色・角丸定数 |
| Win32 / Tray | `src/win32/tray.rs` | `Shell_NotifyIconW` 常駐、`TrackPopupMenu` 右クリックメニュー、`TaskbarCreated` 再登録 |
| Win32 / Launch | `src/win32/launch.rs` | `.exe` / `.lnk` の起動パス・ターゲット・引数・作業フォルダ・アイコン解決、`ShellExecuteExW` |
| Win32 / COM | `src/win32/shortcut.rs` | `IShellLinkW` / `IPersistFile` による `.lnk` 読み取りと COM 解放 |
| Win32 / Args | `src/win32/cmdline.rs` | `CommandLineToArgvW` による引数分割と `LocalFree` 解放 |
| Win32 / Process | `src/win32/process.rs` | 起動前 PID スナップショット、新規ターゲットプロセス検出・終了待機 |
| Win32 / Icon | `src/win32/icon.rs` | `SHGetFileInfoW` / `GetDIBits` による 32-bit アイコン抽出と GDI 解放 |
| Win32 / DPI | `src/win32/dpi.rs` | `GetDpiForSystem`、レジストリ `HIGHDPIAWARE` 一時適用と `Drop` 復元 |
| Win32 / Display | `src/win32/display.rs` | `EnumDisplaySettingsW` / `ChangeDisplaySettingsW` による表示切替・復帰 |

## 起動シーケンスの依存関係

```text
LauncherApp::launch_selected / MiniLauncherApp::launch_at
  └─ runtime::start_launch ──▶ run_launch_sequence (worker thread)
       ├─ LaunchInfo::resolve ──▶ ShortcutInfo::read / cmdline::parse_arguments
       ├─ DisplayMode::current / change_to / restore (終了時必ず実行)
       ├─ DpiOverrideGuard::apply_ignore_scaling (Drop で必ず復元)
       └─ process::capture_pids / launch_shell_execute / process::wait_for_target
```
