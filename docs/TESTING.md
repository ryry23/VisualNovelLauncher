# 検証手順

[現行仕様](SPEC.md) · [構成](ARCHITECTURE.md) · [計画](plans/README.md)

## 自動検証（`verify.ps1`）

```powershell
# 変更ファイルから自動判定（コード変更あり→Code、文書のみ→Docs）
./verify.ps1

# 文書・ルール・スクリプトのみ変更時
./verify.ps1 -Scope Docs

# C# / csproj / CI 変更時（コミット・PR 前）
./verify.ps1 -Scope Code

# リリース前（ビルド + publish 確認）
./verify.ps1 -Scope All

# 実行計画のみ確認
./verify.ps1 -PlanOnly
```

### 各スコープで実行される内容

| スコープ | 内容 |
| --- | --- |
| `Docs` | `git diff --check`、全 `.ps1`（`verify.ps1` / `build-release.ps1` / `.agents/hooks/safety-guard.ps1`）の構文チェック |
| `Code` | `Docs` の内容 ＋ `dotnet build VisualNovelLauncher.csproj -c Release` |
| `All` | `Code` の内容 ＋ `build-release.ps1` による軽量版 publish 検証（出力先は `artifacts/verification/` 配下） |

## `.NET 8 SDK` 未導入環境での扱い

- `dotnet --list-sdks` で `8.x` が見つからない場合、ローカルでの `Code` / `All` 検証は実行できない。
- その場合は `Docs` スコープの検証を実行したうえで、ビルド未検証であることを明示報告し、PR 作成後に GitHub Actions（`.github/workflows/build.yml`）でビルド・publish 結果を検証する。

## CI / リリースワークフロー

- **`.github/workflows/build.yml`**：`push` / `pull_request` で `windows-latest` 上の `dotnet build` と軽量版 `dotnet publish` を実行し、`LICENSE` / `README.md` 同梱アーティファクトを生成する。
- **`.github/workflows/release.yml`**：GitHub Release 公開時に `VisualNovelLauncher-v<version>-win-x64.zip` を作成・添付する。

## 実機目視チェック（UI / Win32 変更時）

UI レイアウトや Win32 連携を変更した際は、以下を実機確認対象とする（コミット条件外・未実施時は完了報告へ記載）：

- 高 DPI 環境で `MainForm` / `ProfileDialog` の文字・ボタンが見切れないこと
- `.exe` と `.lnk` の登録・ドラッグ＆ドロップ・アイコン取得が動作すること
- 解像度／リフレッシュレート変更後に終了時へ自動復帰すること
- `IgnoreDpiScaling` 有効時、終了後に `HKCU\...\AppCompatFlags\Layers` の対象値が元に戻ること
