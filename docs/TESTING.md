# 検証手順

[現行仕様](SPEC.md) · [構成](ARCHITECTURE.md) · [計画](plans/README.md)

## ポータブルツールチェーン（ローカル開発）

システム PATH・`~\.cargo`・Visual Studio Build Tools を汚さず、gitignore 済みの `toolchain/` フォルダ内で完結します。

```powershell
# 初回のみ（winlibs gcc / fxc.exe / rustup を toolchain/ へ導入）
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\setup-toolchain.ps1
```

## 自動検証（`verify.ps1`）

```powershell
# 変更ファイルから自動判定（コード変更あり→Code、文書のみ→Docs）
./verify.ps1

# 文書・ルール・スクリプトのみ変更時
./verify.ps1 -Scope Docs

# Rust / Cargo / CI 変更時（コミット・PR 前）
./verify.ps1 -Scope Code

# リリース前（検証 + Release ビルド・パッケージ確認）
./verify.ps1 -Scope All

# 実行計画のみ確認
./verify.ps1 -PlanOnly
```

### 各スコープで実行される内容

| スコープ | 内容 |
| --- | --- |
| `Docs` | `git diff --check`、全 `.ps1`（`verify.ps1` / `build-release.ps1` / `scripts/*.ps1` / `.agents/hooks/safety-guard.ps1`）の構文チェック |
| `Code` | `Docs` の内容 ＋ `cargo fmt --all -- --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked` |
| `All` | `Code` の内容 ＋ `build-release.ps1` による Release ビルド・配布フォルダ生成検証（出力先は `artifacts/verification/` 配下） |

## CI / リリースワークフロー

- **`.github/workflows/build.yml`**：`push` / `pull_request` で `windows-2022` 上の `verify.ps1 -Scope Code` と `build-release.ps1` を実行し、`VisualNovelLauncher.exe` / `LICENSE` / `README.md` 同梱アーティファクトを生成する。
- **`.github/workflows/release.yml`**：GitHub Release 公開時に `VisualNovelLauncher-v<version>-win-x64.zip` を作成・添付する。

## 実機目視チェック（UI / Win32 変更時）

UI レイアウトや Win32 連携を変更した際は、以下を実機確認対象とする（コミット条件外・未実施時は完了報告へ記載）：

- 高 DPI 環境でスリムリスト・モーダルの文字・ボタンが見切れないこと
- `.exe` と `.lnk` の登録・ドラッグ＆ドロップ・アイコン取得が動作すること
- 解像度／リフレッシュレート変更後に終了時へ自動復帰し、復帰後の GPUI 描画が正常であること
- `IgnoreDpiScaling` 有効時、終了後に `HKCU\...\AppCompatFlags\Layers` の対象値が元に戻ること
