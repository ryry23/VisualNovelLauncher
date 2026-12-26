---
trigger: glob
description: Rust (edition 2024) + GPUI workspace の編集規約と安全制約。Rust ファイルや Cargo.toml を編集するときに使う。
globs: "**/*.rs, **/Cargo.toml"
---

# Rust / GPUI

- 依存方向（`vnl-bin` → `vnl-ui` / `vnl-platform-windows` / `vnl-storage-json` → `vnl-app` → `vnl-domain`）を必ず守る。`vnl-domain` / `vnl-app` に `gpui`, `windows`, `rfd` を持ち込まない。
- 用語・命名は `docs/GLOSSARY.md` に従う（論理・物理は `Profile`、UI は「タイトル」、戻す動作は「復元」、`*Port` / `*Adapter`）。
- ポータブル運用を維持する：`profiles.json` / `settings.json` は実行ファイル同フォルダに保存し、既存 PascalCase キーと既定値の互換性を破壊しない。
- 表示モード切替・DPI 互換上書きは、単一の `RestoreGuard`（`Drop` および `restore() -> Result<(), String>`）で終了時・失敗時に必ず復元する。
- `LaunchState` に UI 表示文言を持たせない。表示文言の変換は `vnl-ui::runtime::launch_status_text` で行う。
- 実行中（`LaunchState::is_busy()`）はプロファイルの追加・編集・削除・並び替え・二重起動・ランチャー終了を抑止する。
- `unsafe` ブロックには `// SAFETY:` コメントを付け、OS リソースは RAII ガードで解放する。詳細は `win32-display-and-dpi` スキルを参照する。
- ゲーム実行ファイルの改変や認証・DRM への介入を行う機能は追加しない。
- 検証は `vnl-verify` スキルと `docs/TESTING.md` に従う。
