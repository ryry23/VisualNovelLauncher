---
name: win32-display-and-dpi
description: >-
  Use this skill when modifying Windows display mode switching, DPI scaling
  overrides, .lnk shortcut resolution, command-line parsing, or target process
  monitoring in VisualNovelLauncher.
---

# Win32 Display, DPI, Shortcut & Process Safety Guide

`crates/vnl-platform-windows/` の低レイヤー Windows 連携処理を変更する際に守るべき設計仕様と注意点。

## 1. Display (`display.rs` / `WindowsDisplayAdapter`)

- `EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut mode)` で現在の `DEVMODEW` を取得し、`dmSize` を `size_of::<DEVMODEW>() as u16` に初期化する。
- `dmFields` ビットマスク：
  - `DM_PELSWIDTH | DM_PELSHEIGHT`：解像度変更時のみ設定
  - `DM_DISPLAYFREQUENCY`：リフレッシュレート変更時のみ設定
- 復元は `WindowsDisplayRestoreGuard`（`RestoreGuard` + `Drop`）で必ず実行する。

## 2. DPI Override (`dpi.rs` / `WindowsDpiAdapter`)

- `current_dpi_percent()`: `GetDpiForSystem()` を `96.0` で割ってパーセント換算（0 の場合は `100`）。
- `DpiOverrideGuard::apply_ignore_scaling(target_path)`:
  - `HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers` の `target_path` 値へ `HIGHDPIAWARE` を一時付与する。
  - 既存値（`previous_value: Option<String>`）を保持し、`RestoreGuard::restore(&mut self) -> Result<(), String>` / `Drop` で必ず復元する（元が `None` なら値ごと削除）。
  - レジストリにゴミを残さないことが最重要。

## 3. Target Resolution (`target_resolver.rs`, `shortcut.rs`, `cmdline.rs`)

- `WindowsTargetResolverAdapter`（`TargetResolverPort` 実装）が `.exe` / `.lnk` から `LaunchTarget`（`launch_path` / `target_path` / `arguments` / `working_directory` / `icon_path`）を解決する。
- `.lnk` は `IShellLinkW` / `IPersistFile` COM（`ComGuard` で `CoUninitialize`）で読み取る。
- 前駆プロセス経由のショートカット（引数内に別の `.exe` を含むケース）では `cmdline::parse_arguments`（`CommandLineToArgvW` + `LocalFreeGuard`）で解析し、実在する `.exe` を監視対象（`target_path`）として優先採用する。

## 4. Process Launch & Monitoring (`process.rs` / `WindowsProcessAdapter`)

- 起動前に `capture_pids(target_path)` で既存 PID を記録する。
- `ShellExecuteExW`（`SEE_MASK_NOCLOSEPROCESS`）で起動ファイル（`launch_path`）を起動し、新規出現した監視対象（`target_path`）プロセスを `250ms` ポーリングで検出して終了待機する。
- 前駆プロセスが終了しても監視対象が見つからない場合は、`10` 秒間の猶予後に終了扱いとする（`vnl-app::launcher`）。
- `ProcessHandle`（`Drop` で `CloseHandle`）でハンドルを確実に解放する。
