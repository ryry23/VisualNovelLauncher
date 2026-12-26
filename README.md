# Visual Novel Launcher

ビジュアルノベルごとに解像度とリフレッシュレート、DPI スケーリングを切り替えて起動する、Windows 向けポータブルランチャーです（Rust + GPUI ネイティブ実装）。

高リフレッシュレート環境で古いゲームのアニメーション速度が変わる場合や、ゲームごとに表示設定を切り替えたい場合に利用できます。ゲーム終了後は、起動前の表示モードへ自動的に戻します。

## 主な機能

- アプリごとに解像度、リフレッシュレート、DPI スケーリング無視、起動引数を保存
- 表示設定を変更せず、実行ファイル管理専用のランチャーとしても利用可能
- `+ 追加` ボタンまたは `.exe` / `.lnk` のドラッグ＆ドロップで登録
- 実行ファイル（`.lnk` の場合はリンク先）のアイコンと、拡張子を除いたファイル名を自動取得
- 一覧のダブルクリックまたは `起動` ボタンで実行
- タスクトレイ常駐対応：ウィンドウを閉じるとトレイに収納し、マウスオーバーまたはクリックでミニランチャーから素早く起動可能（左上メニューから ON/OFF 可）
- アプリ終了後に元の表示モード・DPI 互換設定へ自動復帰
- ポータブル運用：設定は実行ファイルと同じフォルダの `profiles.json` / `settings.json` へ保存
- 追加ランタイム不要（単一 EXE 配布）

## 動作環境

- Windows 10 / 11 x64（DirectX 11 対応）

## 使い方

1. [Releases](https://github.com/ryry23/VisualNovelLauncher/releases) から最新版 ZIP をダウンロードします。
2. ZIP を任意のフォルダへ展開します。
3. `VisualNovelLauncher.exe` を起動します。
4. `+ 追加` ボタン、または `.exe` / `.lnk` のドラッグ＆ドロップでゲームを登録します。
5. 必要に応じて解像度・リフレッシュレート・DPI スケーリングを設定して保存します。
6. 一覧からゲームを選び、`起動` を押すかダブルクリックします。

マルチモニター環境では「解像度を変更する」をオフにし、リフレッシュレートだけ変更する設定を推奨します。デスクトップ解像度を変更すると、Windows が他のディスプレイの配置を調整する場合があります。

## アップデート方法

登録したアプリと設定は、`VisualNovelLauncher.exe` と同じフォルダの `profiles.json` / `settings.json` に保存されています。

- 新しいバージョンを同じフォルダへ上書き展開する場合、`profiles.json` はそのまま利用できます。
- 新しいバージョンを別のフォルダへ展開する場合、旧フォルダの `profiles.json` を新しいフォルダへコピーしてください。
- 念のため、アップデート前に `profiles.json` をバックアップすることを推奨します。

`profiles.json` にはアプリの絶対パスが保存されるため、ゲーム本体を移動した場合は登録内容の編集が必要です。

## ビルド

ローカル環境（PATH・レジストリ）を汚さず、リポジトリ内の `toolchain/` フォルダだけでビルドできます。

```powershell
# 初回のみポータブルツールチェーンを導入
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\setup-toolchain.ps1

# 検証（フォーマット・clippy・テスト）
powershell -NoProfile -ExecutionPolicy Bypass -File .\verify.ps1 -Scope Code

# リリースビルド（publish/ に EXE と README / LICENSE を出力）
powershell -NoProfile -ExecutionPolicy Bypass -File .\build-release.ps1
```

## 注意事項

- 本ツールはゲーム本体、認証機能、DRM を変更しません。
- 未保存の作業がある状態での使用には注意してください。
- 異常終了や OS の強制終了時には表示モードや DPI 互換設定を復帰できない場合があります。
- 本ソフトウェアは無保証で提供されます。

## ライセンス

[MIT License](LICENSE)
