---
name: win32-display-and-dpi
description: >-
  Use this skill when modifying Windows display mode switching, DPI scaling
  overrides, .lnk shortcut resolution, command-line parsing, or target process
  monitoring in VisualNovelLauncher.
---

# Win32 Display, DPI, Shortcut & Process Safety Guide

`Program.cs` の低レイヤー Windows 連携処理を変更する際に守るべき設計仕様と注意点。

## 1. DisplayMode (`user32.dll`)

- `EnumDisplaySettings(null, -1, ref mode)` (`ENUM_CURRENT_SETTINGS = -1`) で現在の `DevMode` を取得してから切り替える。
- `DevMode` は `CharSet.Ansi` の固定レイアウト構造体。フィールド順序や `SizeConst = 32` を変更すると P/Invoke が破損するため変更しない。
- `Fields` ビットマスク:
  - `0x00080000` (`DM_PELSWIDTH`) + `0x00100000` (`DM_PELSHEIGHT`): 解像度変更時のみ設定
  - `0x00400000` (`DM_DISPLAYFREQUENCY`): リフレッシュレート変更時のみ設定
- 復帰時は `MainForm.LaunchSelectedAsync` の `finally` 内で `RestoreDelayMs` 待機後に `DisplayMode.Restore(original)` を必ず呼ぶ。

## 2. DpiCompatibility & DpiScaling

- `DpiScaling.CurrentPercent`: `GetDpiForSystem()` を `96.0` で割ってパーセント換算（失敗時 `100`）。
- `DpiCompatibility.ApplyIgnoreScaling(targetPath)`:
  - `HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers` に対して `targetPath` の値へ `HIGHDPIAWARE` を一時付与する。
  - 既存値 (`previousValue`) を `OverrideState` に保持し、`finally` 内の `Restore()` で元に戻す（元が `null` なら値ごと削除）。
  - レジストリにゴミを残さないことが最重要。

## 3. LaunchInfo / ShortcutInfo / CommandLineArguments

- `.lnk` が指定された場合、`ShortcutInfo.Read` が `WScript.Shell` COM 経由で `TargetPath` / `Arguments` / `WorkingDirectory` を読み取る。
  - COM オブジェクトは `finally` で `Marshal.FinalReleaseComObject` により確実に解放する。
- ラッパー経由のショートカット（引数内に別の `.exe` パスを含むケース）に対応するため、`LaunchInfo.FindExecutableArgument` が `CommandLineArguments.Parse`（`shell32.dll` `CommandLineToArgvW`）で引数を解析し、存在する `.exe` を `TargetPath` として優先採用する。
  - `CommandLineToArgvW` の戻りポインタは `finally` で必ず `LocalFree` する。

## 4. ProcessMonitor

- 起動直前に `CapturePids(launchInfo.TargetPath)` で既に起動済みの同一実行ファイル PID を記録する。
- `WaitForTargetAsync` は新規出現した `TargetPath` プロセスを 250ms ポーリングで検出し、`WaitForExitAsync()` で終了を待つ。
- ランチャープロセス自身が終了しても対象プロセスが見つからない場合は、10 秒間の猶予後に終了扱いとする。
- `Process.GetProcesses()` で取得した全 `Process` インスタンス（不一致・アクセス拒否例外時を含む）を漏れなく `Dispose()` する。
