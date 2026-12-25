---
trigger: glob
description: C# / .NET 8 WinForms の編集規約と安全制約。C# ファイルや csproj を編集するときに使う。
globs: "**/*.cs, **/*.csproj"
---

# C# / WinForms

- C# 12 / .NET 8（`net8.0-windows10.0.19041.0`、`Nullable=enable`、`ImplicitUsings=enable`）の既存スタイル（file-scoped namespace、コレクション式 `[]`、target-typed `new()`）に合わせる。
- 既存の単一ファイル構成（`Program.cs`）を前提とし、明示的な指示がない限り大規模なファイル分割やフレームワーク変更は行わない。
- ポータブル運用を維持する：設定は `AppContext.BaseDirectory` 直下の `profiles.json` に保存し、`AppProfile` の既存プロパティ・JSON 互換性を破壊しない（追加時は後方互換なデフォルト値を設定する）。
- `DisplayMode.ChangeTo` や `DpiCompatibility.ApplyIgnoreScaling` を変更する場合は、例外発生時でも `finally` で確実に元の状態へ復元する。起動中（`running == true`）のウィンドウ終了抑止・ボタン無効化を壊さない。
- Win32 / COM / OS リソース（`Icon`, `Image`, `Process`, `RegistryKey`, `Marshal.FinalReleaseComObject`, `LocalFree` 等）を漏れなく解放する。詳細は `win32-display-and-dpi` スキルを参照する。
- UI ラベル・ダイアログ・エラーメッセージは日本語で統一し、DPI 対応（`AutoScaleMode.Dpi`）を維持する。
- ゲーム実行ファイルの改変や認証・DRM への介入を行う機能は追加しない。
- 検証は `vnl-verify` スキルと `docs/TESTING.md` に従う。
