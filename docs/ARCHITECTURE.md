# Visual Novel Launcher アーキテクチャ

[現行仕様](SPEC.md) · [検証手順](TESTING.md) · [計画](plans/README.md)

## ファイル構成

```text
VisualNovelLauncher.csproj   # .NET 8 WinForms プロジェクト定義
Program.cs                   # アプリケーション本体（全12型を単一ファイルに収録）
build-release.ps1            # リリース用 publish スクリプト（軽量版 / -SelfContained）
verify.ps1                   # 検証ゲートスクリプト（Docs / Code / All）
.github/workflows/build.yml  # push / PR 時のビルド・publish 検証 CI
.github/workflows/release.yml# Release 公開時の ZIP 生成・アップロード
```

## `Program.cs` の型構成と責務

| 区分 | 型名 | 責務 |
| --- | --- | --- |
| Entry | `Program` | `[STAThread]` エントリポイント、`MainForm` の起動 |
| Model / Storage | `AppProfile` | プロファイル設定モデル（`profiles.json` の要素） |
| Model / Storage | `ProfileStore` | `AppContext.BaseDirectory\profiles.json` の読込・保存 |
| UI (WinForms) | `MainForm` | 一覧表示、追加/編集/削除/並替、ドラッグ＆ドロップ、起動オーケストレーション |
| UI (WinForms) | `ProfileDialog` | プロファイル追加・編集ダイアログ、アイコンプレビュー、入力検証 |
| Launch / Process | `LaunchInfo` | `.exe` / `.lnk` の起動パス・ターゲット・引数・作業フォルダ・アイコン解決 |
| Launch / Process | `ShortcutInfo` | `WScript.Shell` COM による `.lnk` 読み取りと COM 解放 |
| Launch / Process | `CommandLineArguments` | `shell32.dll` `CommandLineToArgvW` による引数分割と `LocalFree` 解放 |
| Launch / Process | `ProcessMonitor` | 起動前 PID スナップショット、新規ターゲットプロセス検出・終了待機 |
| Win32 Interop | `DpiScaling` | `user32.dll` `GetDpiForSystem` による現在 DPI パーセント取得 |
| Win32 Interop | `DpiCompatibility` | `HKCU\...\AppCompatFlags\Layers` の `HIGHDPIAWARE` 一時付与と復元 |
| Win32 Interop | `DisplayMode` | `user32.dll` `EnumDisplaySettings` / `ChangeDisplaySettings` による表示切替・復帰 |

## 起動シーケンスの依存関係

```text
MainForm.LaunchSelectedAsync
  ├─ LaunchInfo.Resolve ──▶ ShortcutInfo.Read / CommandLineArguments.Parse
  ├─ DisplayMode.GetCurrent / ChangeTo / Restore (finally)
  ├─ DpiCompatibility.ApplyIgnoreScaling / OverrideState.Restore (finally)
  └─ ProcessMonitor.CapturePids / WaitForTargetAsync
```
