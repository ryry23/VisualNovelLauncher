# Visual Novel Launcher アーキテクチャ

[現行仕様](SPEC.md) · [検証手順](TESTING.md) · [計画](plans/README.md)

## ファイル構成

```text
Cargo.toml                   # Rust (edition 2024) + GPUI 0.3 プロジェクト定義
Cargo.lock                   # 依存バージョン固定
src/
  main.rs                    # エントリポイント・GPUI ウィンドウ初期化・閉じる抑止
  model.rs                   # AppProfile モデル・profiles.json 読込/保存（ポータブル）
  win32/
    mod.rs                   # UTF-16 変換ヘルパー
    display.rs               # EnumDisplaySettingsW / ChangeDisplaySettingsW 表示切替・復帰
    dpi.rs                   # GetDpiForSystem / AppCompatFlags\Layers 一時適用と Drop 復元
    shortcut.rs              # IShellLinkW / IPersistFile COM による .lnk 解決
    cmdline.rs               # CommandLineToArgvW 引数分割と LocalFree 解放
    icon.rs                  # SHGetFileInfoW / GetDIBits によるアイコン抽出・RenderImage 化
    launch.rs                # LaunchInfo 解決・ShellExecuteExW 起動
    process.rs               # ToolHelp スナップショット・新規ターゲット監視（10 秒猶予）
  ui/
    mod.rs                   # UI モジュール入口
    theme.rs                 # クールスレート系モダンダークパレット・寸法定数
    text_input.rs            # 日本語 IME（EntityInputHandler）対応テキスト入力
    app.rs                   # スリムリスト画面・追加/編集モーダル・削除確認・起動制御
scripts/
  setup-toolchain.ps1        # toolchain/ フォルダ完結のポータブル Rust ツールチェーン導入
  toolchain.ps1              # プロセスローカル PATH 設定（システム環境非汚染）
build-release.ps1            # Release ビルドと配布フォルダ出力
verify.ps1                   # 検証ゲートスクリプト（Docs / Code / All）
.github/workflows/build.yml  # push / PR 時の検証・ビルド CI
.github/workflows/release.yml# Release 公開時の ZIP 生成・アップロード
```

## モジュール責務

| 区分 | モジュール | 責務 |
| --- | --- | --- |
| Entry | `src/main.rs` | GPUI アプリ起動、ウィンドウ作成、起動中の閉じる操作抑止 |
| Model / Storage | `src/model.rs` | `AppProfile`（PascalCase 互換）と EXE 同フォルダ `profiles.json` の永続化 |
| UI (GPUI) | `src/ui/app.rs` | スリムリスト表示、追加/編集/削除/並替、ドラッグ＆ドロップ、起動オーケストレーション |
| UI (GPUI) | `src/ui/text_input.rs` | フォーカス・クリップボード・日本語 IME 対応テキスト入力 |
| UI (GPUI) | `src/ui/theme.rs` | 配色・角丸定数 |
| Win32 / Launch | `src/win32/launch.rs` | `.exe` / `.lnk` の起動パス・ターゲット・引数・作業フォルダ・アイコン解決、`ShellExecuteExW` |
| Win32 / COM | `src/win32/shortcut.rs` | `IShellLinkW` / `IPersistFile` による `.lnk` 読み取りと COM 解放 |
| Win32 / Args | `src/win32/cmdline.rs` | `CommandLineToArgvW` による引数分割と `LocalFree` 解放 |
| Win32 / Process | `src/win32/process.rs` | 起動前 PID スナップショット、新規ターゲットプロセス検出・終了待機 |
| Win32 / Icon | `src/win32/icon.rs` | `SHGetFileInfoW` / `GetDIBits` による 32-bit アイコン抽出と GDI 解放 |
| Win32 / DPI | `src/win32/dpi.rs` | `GetDpiForSystem`、レジストリ `HIGHDPIAWARE` 一時適用と `Drop` 復元 |
| Win32 / Display | `src/win32/display.rs` | `EnumDisplaySettingsW` / `ChangeDisplaySettingsW` による表示切替・復帰 |

## 起動シーケンスの依存関係

```text
LauncherApp::launch_selected
  └─ run_launch_sequence (worker thread)
       ├─ LaunchInfo::resolve ──▶ ShortcutInfo::read / cmdline::parse_arguments
       ├─ DisplayMode::current / change_to / restore (終了時必ず実行)
       ├─ DpiOverrideGuard::apply_ignore_scaling (Drop で必ず復元)
       └─ process::capture_pids / launch_shell_execute / process::wait_for_target
```
