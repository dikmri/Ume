# Ume 🌸

[English README](README.en.md)

超軽量・高速・クロスプラットフォームな Markdown エディター。
無印良品のようにシンプルで上質な UI。**100% Rust 製。**

## 特徴

- **純 Rust**: GUI（egui/eframe）からプレビュー（egui_commonmark）まですべて Rust クレートのみ
- **軽量・高速**: 即時モード GUI + 行単位の軽量ハイライトで数千行の文書も快適
- **クロスプラットフォーム**: Windows / macOS / Linux
- **MUJI テーマ**: 生成りの背景・広い余白・控えめな深紅のアクセント（ライト/ダーク対応）
- **日本語対応**: システムの日本語フォントを自動読み込み。IME 入力対応。UI は日本語/英語切替可
- **自動アップデート**: 起動時に新バージョンを確認し、1 クリックで更新

## インストール

<!-- gen-docs:begin:install -->
現在のバージョン: v0.2.0（[GitHub Releases](https://github.com/dikmri/Ume/releases) から取得）

### Windows (PowerShell)

```powershell
Invoke-WebRequest -Uri "https://github.com/dikmri/Ume/releases/latest/download/ume-windows-x86_64.exe" -OutFile "ume.exe"
```

### macOS

```sh
# Apple Silicon
curl -L -o ume "https://github.com/dikmri/Ume/releases/latest/download/ume-macos-aarch64"
# Intel
curl -L -o ume "https://github.com/dikmri/Ume/releases/latest/download/ume-macos-x86_64"
chmod +x ume
xattr -d com.apple.quarantine ume
```

未署名バイナリのため、初回は quarantine 属性の解除が必要です。

### Linux

```sh
curl -L -o ume "https://github.com/dikmri/Ume/releases/latest/download/ume-linux-x86_64"
chmod +x ume
```

### ソースからインストール

```sh
cargo install --git https://github.com/dikmri/Ume
```
<!-- gen-docs:end:install -->

## ビルドと起動

```
cargo build --release
./target/release/ume [ファイルパス]
```

## 使い方

<!-- gen-docs:begin:operations -->
| 操作 | ショートカット | 説明 |
|---|---|---|
| 新規作成 | `Ctrl+N` | 新しい文書を作成する（未保存の変更があれば確認） |
| 開く | `Ctrl+O` | ファイルを開く（.md / .markdown / .txt） |
| 保存 | `Ctrl+S` | 上書き保存する（未保存の新規文書は名前を付けて保存になる） |
| 名前を付けて保存 | `Ctrl+Shift+S` | 保存先を指定して保存する |
| 編集 | — | エディタのみを表示する |
| 分割 | — | エディタとプレビューを左右に並べて表示する |
| プレビュー | — | プレビューのみを表示する |
| テーマ切替 | — | ライト / ダークテーマを切り替える（◐ ボタン） |
| 言語切替 | — | 表示言語を日本語 / 英語で切り替える（あ/A ボタン） |
| ドラッグ＆ドロップ | — | ウィンドウへファイルをドロップして開く |
| 自動アップデート | — | 起動時に新しいバージョンを確認し、あれば ↑ ボタンから更新できる |
<!-- gen-docs:end:operations -->

## 設定

設定は実行時のカレントディレクトリ配下 `./config/ume.conf` に保存される
（`key = value` 形式、`#` でコメント）。

| キー | 値 | 既定値 |
|---|---|---|
| `language` | `ja` / `en` | OS のロケールから自動判定 |
| `check_updates` | `true` / `false` | `true` |

## ログ

動作ログは実行時のカレントディレクトリ配下 `./logs/ume_YYYYMMDD.log` に出力される
（形式: `HH:MM:SS.mmm [LEVEL] メッセージ`）。

## 開発

このセクションの操作表とインストール手順は `cargo run --example gen_docs` で
`src/actions.rs` / `locales/*.yml` から自動生成される（CI が鮮度を検査する）。

## 設計

詳細は [DESIGN.md](DESIGN.md) を参照。
