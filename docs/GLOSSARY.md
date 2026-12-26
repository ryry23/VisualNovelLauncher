# ユビキタス言語（用語集）

[現行仕様](SPEC.md) · [構成](ARCHITECTURE.md) · [検証手順](TESTING.md)

本リポジトリの論理用語・物理名（Rust 型 / フィールド / モジュール）・UI 表記・JSON 互換キーの正本。

## 1. 用語対応表

| 論理名 | 英語 / 型・識別子 | UI 表記 | 定義 | JSON 互換キー | 避ける表現・注意点 |
| --- | --- | --- | --- | --- | --- |
| **ランチャー** | Launcher / `LauncherApp` | ランチャー | 本アプリ（`Visual Novel Launcher`）本体 | - | 登録タイトルと混同しないよう「アプリ」単独使用を避ける |
| **プロファイル** | `Profile` | **タイトル**（UI 上） | 一覧に登録された 1 作品分の起動設定（表示名・パス・引数・表示設定・DPI 設定・復元待機時間・最終起動日時） | `profiles.json` | 論理・物理は `Profile`、UI は「タイトル」で統一（「アプリ」「エントリ」と混在させない） |
| **ランチャー設定** | `AppSettings` | - | ランチャー全体の動作設定 | `settings.json` | 個別の `Profile` と区別する |
| **登録ファイル** | `entry_path` | 登録ファイル (.exe / .lnk) | ユーザーが登録した元のファイルパス | `Path` | 解決後の起動ファイル・監視対象と混同しない |
| **起動ファイル** | `launch_path` | - | `ShellExecuteExW` 等で実際に起動する実行ファイル | - | 監視対象（`target_path`）と区別する |
| **監視対象** | `target_path` | - | 終了監視と DPI 互換上書きを適用する実行ファイル | - | 「ターゲット」「本体」と揺らさない |
| **アイコン元** | `icon_path` | - | アイコン抽出に使用するファイルパス | - | - |
| **起動対象** | `LaunchTarget` | - | 登録ファイルから解決した `launch_path` / `target_path` / `arguments` / `working_directory` / `icon_path` の組 | - | - |
| **前駆プロセス** | `WrapperProcess` (`wrapper_*`) | - | ショートカット等から先に起動し、別の監視対象を立ち上げてすぐ終了するプロセス | - | 本アプリ（ランチャー）と混同しないよう「ランチャー経由」と呼ばない |
| **表示モード** | `DisplayMode` / `DisplayModeRequest` | 表示モード | 解像度（幅 × 高さ）とリフレッシュレートの組 | `ChangeResolution`, `ChangeRefreshRate`, `Width`, `Height`, `RefreshRate` | 「画面設定」と曖昧にしない |
| **DPI 互換上書き** | `DpiOverride` | DPI 無視（短縮） / DPI スケーリング（設定欄） | 監視対象に対して一時的にシステム DPI スケーリングを無視させる設定 | `IgnoreDpiScaling` | `HIGHDPIAWARE` 等のレジストリ値をドメイン用語にしない |
| **復元** | Restore | **復元** | 終了・失敗時に変更前の表示モード・DPI 互換状態を元に戻すこと | `RestoreDelayMs`（復元待機時間） | 「復帰」と混在させず「復元」に統一する |
| **復元ガード** | `RestoreGuard` | - | `Drop` および明示的 `restore() -> Result<(), String>` で元の状態を復元する統一 trait | - | 手動復元のみに依存しない |
| **起動状態** | `LaunchState` | 実行中… / 〇〇 を実行中 | 起動要求から適用・実行・復元・完了/失敗までを表す純粋な状態機械 | - | `vnl-domain` に UI 表示文言を持たせない（`vnl-ui::runtime::launch_status_text` で変換） |
| **表示レイアウト** | `ViewMode` | 横長カード / 正方形カード / リスト | 一覧の描画形式（`WideCard` / `SquareCard` / `List`） | - | `SlimList` は使わず `List` に統一する |
| **ミニランチャー** | `MiniLauncher` / `MiniLauncherApp` | **クイック起動**（見出し） | タスクトレイアイコンのホバー／左クリックで開く簡易起動ポップアップ | - | 機能名・内部名は「ミニランチャー」、UI 見出しは意図的に「クイック起動」 |
| **トレイに収納** | `minimize_to_tray_on_close` | ウィンドウ終了時にタスクトレイに収納 | ウィンドウを閉じても終了せずタスクトレイへ常駐する動作 | `MinimizeToTrayOnClose` | 「最小化」と区別する |
| **プラットフォーム能力** | `PlatformCapabilities` | - | 実行環境の機能差（DPI 互換上書き可否、対応拡張子、保存先フォルダ） | - | UI 内にプラットフォーム分岐を散らさない |
| **最終起動日時** | `last_launched_at` | - | ローカル時刻 `YYYY-MM-DD HH:MM:SS`（未起動は `null`） | `LastLaunchedAt` | - |

## 2. 物理命名規則

- **JSON 後方互換**：`profiles.json` / `settings.json` の PascalCase フィールド名と既定値は変更しない。
- **Port / Adapter**：
  - 抽象 Port（`vnl-app::ports`）：`*Port`（`DisplayPort`, `DpiPort`, `TargetResolverPort`, `ProcessPort`, `IconPort`, `TrayPort`, `StoragePort`, `ClockPort`）。
  - 実装 Adapter（`vnl-platform-windows`, `vnl-storage-json`）：`*Adapter`（`WindowsDisplayAdapter`, `WindowsDpiAdapter`, `WindowsTargetResolverAdapter`, `WindowsProcessAdapter`, `WindowsIconAdapter`, `WindowsTrayAdapter`, `WindowsClockAdapter`, `JsonStorageAdapter`）。
- **Rust モジュール責務**：
  - `vnl-platform-windows/src/target_resolver.rs`：登録ファイル解決（`TargetResolverPort`）
  - `vnl-platform-windows/src/process.rs`：`ShellExecuteExW` 起動とプロセス監視（`ProcessPort`）
  - `vnl-ui/src/components/header.rs`：`render_header`
  - `vnl-ui/src/runtime.rs`：起動状態から UI 表示文言への変換（`launch_status_text`）
