---
name: vnl-verify
description: >-
  VisualNovelLauncher の検証・ビルド・リリース手順。Rust/スクリプト/CI の変更、verify.ps1、
  cargo build/test、build-release.ps1、GitHub Actions（build.yml / release.yml）で使う。
---

# 検証・ビルド・リリース

詳細（CI・配布パッケージ・実機目視項目）は `docs/TESTING.md`。

- 用途別コマンド（`-Scope`: `Auto` / `Code` / `Docs` / `All`、他: `-PlanOnly` / `-SkipPublish`）：
  | 場面 | コマンド |
  | --- | --- |
  | 変更から自動判定 | `./verify.ps1` |
  | 文書・ルールのみ | `./verify.ps1 -Scope Docs` |
  | コード変更（コミット・PR 前） | `./verify.ps1 -Scope Code` |
  | リリース前確認 | `./verify.ps1 -Scope All` |
  | 実行計画の確認のみ | `./verify.ps1 -PlanOnly` |
- ローカルにポータブルツールチェーン（`toolchain/`）が無い場合は `.\scripts\setup-toolchain.ps1` を案内するか、未検証項目として明示報告する（GitHub Actions の `build.yml` で検証する）。
- PowerShell スクリプト（`verify.ps1` / `build-release.ps1` / `.agents/hooks/safety-guard.ps1`）は Windows PowerShell 5.1 互換を保つ。
- 実機での表示モード切替・DPI 互換上書き・ショートカット起動の目視確認はコミット条件外。未実施は報告する。詳細ログは会話へ貼らず、完了報告は `AGENTS.md` に従う。
