# Visual Novel Launcher 設計・仕様

最終更新：2026-12-26。現行版の仕様の入口。用語定義は [GLOSSARY.md](GLOSSARY.md)、未着手の案は [実装状況と計画](plans/README.md) で管理する。

構成と責務は [ARCHITECTURE.md](ARCHITECTURE.md)、検証手順は [TESTING.md](TESTING.md) に定義する。日本語表記は「フォルダ」に統一する。

## 目的

- アプリ表示名・ウィンドウタイトル：`Visual Novel Launcher`
- 配布 EXE：`VisualNovelLauncher.exe`（Windows 10 / 11 x64、Rust + GPUI ネイティブ単一 EXE、追加ランタイム不要、MIT License）
- 配布物：GitHub Releases の `VisualNovelLauncher-v<version>-win-x64.zip`（同梱：`VisualNovelLauncher.exe` / `LICENSE` / `README.md`）。設定ファイルは同梱しない。
- ビジュアルノベルごとに解像度・リフレッシュレート・DPI 互換上書き・起動引数を切り替え、終了後に起動前の表示モード・DPI 互換状態へ自動復元する。

## 対応形式と登録

- 対応ファイル：`.exe` および `.lnk`（ショートカット）
- 登録方法：
  - 上部ヘッダーの `+` ボタンからモーダルで追加
  - メインウィンドウへのドラッグ＆ドロップ（`.exe` / `.lnk` のみ受付、実行中は拒否）
- 自動補完：監視対象（`.lnk` の場合は解決先）のアイコンと拡張子を除いたファイル名を初期値として取得する。
- 並び替え・編集・削除：カード／行のドラッグ＆ドロップで並び替え、右クリックメニューから `起動`・`編集`・`削除`（確認モーダルあり）を実行する。実行中はすべての操作を無効化し、ウィンドウを閉じる操作も抑止する。
- 画面構成：OS 標準タイトルバーを統合したコンパクトヘッダー（左上ハンバーガーメニュー・ドラッグ領域・表示切替・`+`・最小化/最大化/閉じる）と、スリムフッター（選択中パス・DPI/表示モード・`起動` ボタン）で構成する。
- 多重起動防止：同一ユーザーセッション内では名前付き Mutex（`Local\VisualNovelLauncher.SingleInstance`）で 1 インスタンスのみ起動する。2 つ目以降を起動した場合は既存インスタンス（トレイ収納中を含む）のメインウィンドウを前面に表示して終了する。
- タスクトレイ常駐とミニランチャー：
  - 左上ハンバーガーメニューに `ウィンドウ終了時にタスクトレイに収納`（既定 ON）と `ランチャーを終了` を配置する。
  - 収納 ON の場合、ウィンドウを閉じてもタスクトレイに常駐する（実行中もバックグラウンド監視を継続し、ランチャー終了操作は実行中抑止する）。
  - トレイアイコンへのマウスオーバー（約 140ms 滞在）または左クリックでタスクバー付近に半透明・すりガラス調のミニランチャー（見出し：`クイック起動`、1 行のタイトル一覧、ホバー時に右上へ設定サマリーを表示、下部に `ランチャーを開く` / `終了`）を開き、クリックで即起動できる（アイコン／ミニランチャーからカーソルが離れて約 280ms、または外クリック・`Esc` で閉じる）。
  - トレイアイコン右クリックで `ランチャーを開く` / `ランチャーを終了` のメニューを表示する。
- 表示切替：ヘッダーのアイコンボタンから **横長カード（既定）／正方形カード／リスト** を即座に切り替えられる。
- 起動：一覧のダブルクリック、右クリックメニュー、または下部バー右端の `起動` ボタンで実行する。

## 表示・DPI 切替と起動フロー

1. 登録ファイル存在確認後、起動前状態（現在の表示モード `DEVMODEW` と監視対象 EXE の既存 PID 一覧）を取得する。
2. `ChangeResolution` または `ChangeRefreshRate` が有効な場合、指定された解像度／リフレッシュレートへ切り替える（両方オフなら表示モードを変更しない）。
3. `IgnoreDpiScaling` が有効な場合、監視対象 EXE パスに対して `HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers` へ `HIGHDPIAWARE` を一時適用する（DPI 互換上書き）。
4. `ShellExecuteExW`（`SEE_MASK_NOCLOSEPROCESS`）で起動ファイルを起動し、新規起動した監視対象プロセスの終了を監視する（前駆プロセス経由の起動にも対応し、前駆プロセス終了後 10 秒の猶予を持つ）。
5. 終了時・エラー時を問わず以下を必ず実行する：
   - DPI 互換上書きの復元（`RestoreGuard` / `Drop` により、元が未設定なら値削除、既存値があれば復元）
   - 表示モード変更時は `RestoreDelayMs` ミリ秒待機後に元の `DEVMODEW` へ復元

## 保存形式（ポータブル運用）

- 保存先：`VisualNovelLauncher.exe` と同じフォルダの `profiles.json` および `settings.json`。
- `profiles.json`：JSON 配列形式で `Profile` を保存する（PascalCase フィールド名、整形出力）。
- フィールド：`Name`, `Path`, `Arguments`, `ChangeResolution`, `ChangeRefreshRate`（既定 `true`）, `IgnoreDpiScaling`, `Width`（既定 `800`）, `Height`（既定 `600`）, `RefreshRate`（既定 `60`）, `RestoreDelayMs`（既定 `500`）, `LastLaunchedAt`（最終起動日時 `YYYY-MM-DD HH:MM:SS` または `null`、起動時に記録）。
- `settings.json`：JSON オブジェクト形式で `AppSettings` を保存する（PascalCase フィールド名、整形出力）。フィールド：`MinimizeToTrayOnClose`（既定 `true`）。
- 既存プロパティ名・型の後方互換性を維持する。

## 現行版の制約

- ゲーム本体、認証機能、DRM には一切介入しない。
- 設定保存にレジストリは使用しない（`IgnoreDpiScaling` 有効時の `AppCompatFlags\Layers` 一時変更のみ終了時に復元）。
- 異常終了や OS の強制終了時は表示モードや DPI 互換上書きを復元できない場合がある。
- マルチモニター環境でデスクトップ解像度を変更すると Windows が他ディスプレイ配置を調整する場合があるため、リフレッシュレートのみ変更を推奨する。
