# 思想・ユビキタス言語・アーキテクチャ再設計

[計画一覧](README.md) · [現行仕様](../SPEC.md) · [現行構成](../ARCHITECTURE.md) · [検証手順](../TESTING.md)

状態管理は [計画一覧](README.md) で行う。本書は、大規模リファクタに向けて本アプリの思想・ユビキタス言語・採用アーキテクチャ（ヘキサゴナル + Cargo workspace 分割）をまとめた設計文書である。

## 1. 思想・設計原則

本アプリは次の原則を判断基準とする。

1. **非侵襲（Non-invasive）**
   - ゲーム本体、認証機能、DRM には一切介入しない。
   - 起動時に一時変更した表示設定・DPI 互換設定は、起動中のみ有効とする。
2. **可逆性・復元保証（Always Restore）**
   - 解像度・リフレッシュレート・DPI 互換設定を変更した場合、正常終了・異常終了・起動失敗を問わず起動前の状態へ必ず戻す。
   - 異常系の安全性をコード構造（`Drop` ガードと状態機械）および自動テストで担保する。
3. **ポータブル完結（Portable & Zero-Runtime）**
   - 追加ランタイム不要の単一 EXE として配布する。
   - 永続データは実行ファイルと同じフォルダの `profiles.json` / `settings.json` に保存し、レジストリは永続保存先として使わない。
4. **OS 固有性の隔離（Isolate Platform Side Effects）**
   - 表示切替・DPI 互換・ショートカット解決・プロセス監視・アイコン取得・タスクトレイなどの OS 依存処理はアダプタ層に閉じ込める。
   - コア（ドメイン・ユースケース）は OS 固有 API や UI フレームワークを知らない純粋なコードに保つ。
5. **単一かつ予測可能な操作感**
   - 起動中は状態破壊につながる操作（追加・編集・削除・並び替え・アプリ終了）を一貫して抑止する。
   - 複雑な機能追加より、少ない手数で確実に起動・復帰できることを優先する。

## 2. ユビキタス言語（用語集）

文書・型名・UI 表記の揺れを防ぐため、以下の用語を統一する。

| 用語 | 英語 / 型名の目安 | 定義 | 避ける表現・注意点 |
| --- | --- | --- | --- |
| **ランチャー** | Launcher | 本アプリ（`Visual Novel Launcher`）本体 | ゲーム側のランチャーと紛らわしいときは「本アプリ」と呼ぶ |
| **プロファイル** | `Profile` | 一覧に登録された 1 作品分の起動設定（表示名・パス・引数・表示設定・DPI 設定・復元遅延・最終起動日時） | 文脈なしで「アプリ」「ゲーム」「エントリ」を混在させない |
| **登録ファイル** | `EntryPath` | ユーザーが登録した元のファイルパス（`.exe` / `.lnk`） | 解決後の実行ファイルと混同しない |
| **起動対象** | `LaunchTarget` | 実際に実行・終了監視する対象の実行ファイルと引数・作業フォルダ（ショートカットやラッパー経由の解決結果） | 「ターゲット」「本体」と揺らさない |
| **前駆プロセス** | `WrapperProcess` | ショートカット等から最初に起動され、別の起動対象を立ち上げてすぐ終了するプロセス | 起動対象の終了監視と区別する |
| **表示モード** | `DisplayMode` | 解像度（幅 × 高さ）とリフレッシュレートの組 | 「画面設定」と曖昧にしない |
| **DPI 互換上書き** | `DpiOverride` | 起動対象に対して一時的にシステム DPI スケーリングを無視させる設定 | レジストリキー名（`HIGHDPIAWARE`）をドメイン用語にしない |
| **復元ガード** | `RestoreGuard` | スコープ離脱時（`Drop`）に元の表示モード・DPI 互換状態を必ず復元する仕組み | 呼び出し側の手動復元を前提にしない |
| **起動セッション** | `LaunchSession` | 1 回の起動開始からプロセス終了待機・設定復元完了までの一連の実行単位 | 「起動中フラグ（`bool`）」だけで状態を表現しない |
| **保存形式の互換** | Storage Compatibility | 既存 `profiles.json` / `settings.json` の PascalCase フィールド名と型を維持すること | 内部リファクタを理由に JSON 形式を破壊しない |
| **ミニランチャー** | `MiniLauncher` | タスクトレイアイコンのホバー／左クリックで開く簡易起動ポップアップ | 「サブウィンドウ」「トレイ画面」と揺らさない |
| **トレイに収納** | Minimize to Tray | メインウィンドウを閉じても終了せずタスクトレイに常駐させる動作 | 「最小化」と区別して表記する |
| **プラットフォーム能力** | `PlatformCapabilities` | 実行環境が提供する機能差（DPI 互換上書きの可否、対応拡張子など）を表す値 | UI 内にプラットフォーム分岐を散らさない |

## 3. 採用アーキテクチャ

### 方針

**軽量ヘキサゴナル（Ports & Adapters）＋ 型安全な状態機械（`enum`）＋ Cargo workspace 分割** を採用する。

### 選定理由

- 本アプリは **ドメインルールは簡潔だが、OS 副作用と異常系の安全性が最重要** という性質を持つ。
- Port（trait）経由で OS 依存処理を抽象化することで、実機で解像度変更やレジストリ操作を伴わずに、Fake 実装で `cargo test` から異常系・復元順序・猶予判定を検証できる。
- Rust の `trait` / `enum` / `Drop` と相性が良く、フルスペックのクリーンアーキテクチャのような過剰な DTO 変換やボイラープレートを避けられる。
- Cargo workspace でクレート境界を分けることで、`#[cfg(...)]` の散在や誤った依存方向をコンパイル時に防げる。

### 他案との比較

| 案 | 評価 | 理由 |
| --- | --- | --- |
| **軽量ヘキサゴナル + 状態機械 + workspace** | **採用** | 依存方向をコンパイル時に強制でき、異常系テストと UI 分割の両方に効く |
| フル・クリーンアーキテクチャ | 不採用 | UseCase / Presenter / DTO が多層になり、この規模では過剰 |
| OOP（継承・Service 中心） | 不採用 | Rust の言語特性（所有権・トレイト）と不整合 |
| 単一クレートでのファイル分割のみ | 不採用 | UI・状態・Win32 副作用の結合やテストしにくさが解消しない |

## 4. Cargo workspace 構成

依存の向きは **外から内への一方向** のみとする。

```text
Cargo.toml (workspace)
crates/
  vnl-domain/            # 純粋ドメイン・型・不変条件・状態機械（OS / UI 依存ゼロ）
  vnl-app/               # ユースケース・Port(trait)・PlatformCapabilities（OS / UI 依存ゼロ）
  vnl-storage-json/      # profiles.json / settings.json 永続化（保存先パスは外から注入）
  vnl-ui/                # GPUI 共通 UI（OS 固有 API を直接呼ばない）
  vnl-platform-windows/  # Win32 アダプタ（display / dpi / shortcut / cmdline / process / icon / launch / tray）
  vnl-bin/               # Composition Root（依存の組み立て・起動・配布バイナリ生成）
```

### クレート責務と許可する依存

| クレート | 主な責務 | 許可する内部依存 | 禁止する外部依存 |
| --- | --- | --- | --- |
| `vnl-domain` | `Profile` / `AppSettings` / `DisplayMode` / `LaunchState` / バリデーション / 並び替え / 最終起動日時更新 | なし | `gpui`, `windows`, `rfd` |
| `vnl-app` | `Ports` 定義、`PlatformCapabilities`、起動オーケストレーション、ライブラリ操作（CRUD・並替）、イベント通知 | `vnl-domain` | `gpui`, `windows`, `rfd` |
| `vnl-storage-json` | `StoragePort` の JSON 実装（PascalCase 互換・整形出力・原子的保存検討） | `vnl-domain`, `vnl-app` | `gpui`, `windows` |
| `vnl-ui` | メインウィンドウ、ミニランチャー、モーダル、IME 対応入力、テーマ、アイコンの描画変換 | `vnl-domain`, `vnl-app` | `windows` |
| `vnl-platform-windows` | `DisplayPort` / `DpiPort` / `TargetResolverPort` / `ProcessPort` / `IconPort` / `TrayPort` の Win32 実装 | `vnl-domain`, `vnl-app` | `gpui` |
| `vnl-bin` | 実行時依存の組み立て（Composition Root）、保存先パス決定、ログ初期化、バイナリ名 `VisualNovelLauncher` | 全クレート | - |

### 依存関係図

```mermaid
flowchart LR
  bin["vnl-bin"] --> ui["vnl-ui"]
  bin --> win["vnl-platform-windows"]
  bin --> store["vnl-storage-json"]
  ui --> app["vnl-app"]
  win --> app
  store --> app
  app --> domain["vnl-domain"]
  ui --> domain
  win --> domain
  store --> domain
```

## 5. Port（trait）と能力値の設計

OS 固有の型（`DEVMODEW` やレジストリ値）や拡張子固有の概念（`.lnk` 等）は `vnl-platform-windows` 内に閉じ込め、`vnl-app` では抽象的な Port として定義する。

| Port | 主な責務 | 入出力のイメージ |
| --- | --- | --- |
| `DisplayPort` | 現在の表示モード取得、切替、復帰 | `DisplayMode { width, height, refresh_rate }` |
| `DpiPort` | DPI 互換上書きの一時適用と復元ガード返却 | `apply(target) -> Result<Box<dyn RestoreGuard>>`（非対応環境では No-op） |
| `TargetResolverPort` | 登録ファイルから起動対象（実行パス・引数・作業フォルダ）を解決 | `EntryPath -> LaunchTarget` |
| `ProcessPort` | 既存インスタンス PID 取得、起動、新規ターゲット終了待機（前駆プロセス終了後 10 秒猶予） | `LaunchTarget` / キャンセル・タイムアウト判定 |
| `IconPort` | 登録ファイルまたは起動対象からアイコンを抽出 | OS 非依存の RGBA / PNG バイト列（`RenderImage` 変換は `vnl-ui`） |
| `TrayPort` | 常駐アイコン、右クリックメニュー、ホバー／クリックイベント、ポップアップ基準位置の通知 | `TrayEvent` チャネル |
| `StoragePort` | プロファイル一覧・アプリ設定の読み込み／保存 | `Vec<Profile>`, `AppSettings` |
| `ClockPort` | 現在時刻（最終起動日時 `YYYY-MM-DD HH:MM:SS`）と待機時間の提供 | テスト時に時刻・スリープを高速化可能 |

### `PlatformCapabilities`

UI 側にプラットフォーム分岐を散らさないため、`vnl-platform-*` が以下を提供し、`vnl-app` / `vnl-ui` が参照する。

- `supports_dpi_override: bool`
- `supported_extensions: Vec<String>`（Windows 実装：`["exe", "lnk"]`）
- `default_storage_dir`: 実行ファイル同フォルダ（Windows ポータブル運用）

## 6. 状態機械と復元保証

現行の `running: bool` による簡易フラグから、型安全な状態機械へ移行する。

```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> Resolving: 起動要求
  Resolving --> ApplyingEnv: 解決成功
  Resolving --> Failed: 対象不明・解決エラー
  ApplyingEnv --> Running: 表示/DPI 適用成功
  ApplyingEnv --> Restoring: 適用失敗（ロールバック）
  Running --> Restoring: 対象終了 / 起動失敗
  Restoring --> Idle: 復元完了
  Failed --> Idle: エラー通知確認
```

### 守る不変条件

- `Idle` 以外の間は、プロファイルの追加・編集・削除・並び替え・二重起動・アプリ終了操作を抑止する。
- `ApplyingEnv` で変更したリソースは、`RestoreGuard`（`Drop` 実装）で必ず逆順に復元する（DPI 互換上書きの復元 → `RestoreDelayMs` 待機 → 表示モード復帰）。
- 起動シーケンス自体は `vnl-app::launcher` に集約し、UI は状態イベントを受け取って表示を更新するだけに保つ。

### テスト戦略

- `vnl-domain`：バリデーション、並び替え、状態遷移、最終起動日時フォーマットのユニットテスト。
- `vnl-app`：Fake Port を使った異常系テスト
  - 表示モード切替途中で失敗した場合でも復元が呼ばれること
  - 起動プロセス生成に失敗した場合でも DPI・表示モードが復元されること
  - 前駆プロセス終了後 10 秒以内に新規起動対象が見つからない場合に終了扱いとなること
  - 復元順序（DPI 復元 → 待機 → 表示モード復帰）が守られること
- `vnl-storage-json`：既存 `profiles.json` / `settings.json` の PascalCase 後方互換テスト。

## 7. `vnl-ui` の分解方針

現在 2,400 行超になっている `src/ui/app.rs` を、責務ごとに分割する。

```text
crates/vnl-ui/src/
  lib.rs
  theme.rs                 # パレット・寸法・角丸定数
  text_input.rs            # フォーカス・クリップボード・日本語 IME 対応入力
  runtime.rs               # AppRuntime（状態購読・vnl-app へのコマンド送信）
  mini_launcher.rs         # ミニランチャー（1 行一覧＋ホバー時設定サマリー）
  components/
    header.rs              # コンパクトヘッダー・表示切替・ウィンドウ操作
    footer.rs              # スリムフッター・起動ボタン
    profile_card.rs        # 横長カード／正方形カード／1 列リストの描画
    context_menu.rs        # 右クリックメニュー・左上ハンバーガーメニュー
    modal_profile.rs       # 追加／編集モーダル
    modal_confirm.rs       # 削除確認モーダル
  main_window.rs           # 画面全体の組み立て・ドラッグ＆ドロップ・イベント配線
```

## 8. 段階的移行ロードマップ

各ステップは **既存動作と JSON 互換を維持したまま** 個別に検証・マージできるように分ける。

1. **Workspace 骨格の作成**
   - `Cargo.toml` を workspace 化し、`vnl-bin` へ現行コードを移す（ビルド・テスト通過を確認）。
2. **`vnl-domain` と `vnl-storage-json` の抽出**
   - `src/model.rs` を分離し、`profiles.json` / `settings.json` の互換テストを追加。
3. **`vnl-app`（Port・状態機械・オーケストレーション）の抽出**
   - 起動シーケンスを Port 経由で書き換え、Fake Port による異常系テストを追加。
4. **`vnl-platform-windows` の抽出**
   - `src/win32/*` を各 Port 実装として移設し、OS 固有の型を完全に閉じ込める。
5. **`vnl-ui` の抽出と `app.rs` 分割**
   - UI を `vnl-ui` に移し、ヘッダー・フッター・カード・モーダル単位へ分割する。
6. **文書・ルール整備**
   - `docs/ARCHITECTURE.md` を新構成へ更新し、`.agents/` 配下の旧 C# 記述を Rust + GPUI / 新構成に合わせて更新する。
   - 本計画書を完了扱いとして削除し、`docs/plans/README.md` を更新する。

## 9. 移行時の制約・注意点

- 配布バイナリ名 `VisualNovelLauncher.exe` とリリース ZIP 形式は変更しない。
- `profiles.json` / `settings.json` のフィールド名（PascalCase）と既定値は後方互換を維持する。
- `scripts/toolchain.ps1` / `verify.ps1` / `build-release.ps1` / GitHub Actions が workspace 構成で正しく動くよう、骨格作成ステップで同時に調整する。
