# Ume — 設計書

超軽量・高速・クロスプラットフォームな Markdown エディター。
無印良品のようにシンプルで上質な UI を目指す。**すべて Rust で実装する。**

## 技術スタック

| 役割 | クレート | 備考 |
|---|---|---|
| GUI | `eframe` (egui) | 純 Rust・即時モード・軽量。日本語 IME 対応 |
| Markdown プレビュー | `egui_commonmark` | pulldown-cmark ベース。eframe と egui バージョンを一致させること |
| ファイルダイアログ | `rfd` | ネイティブダイアログ |
| ログ | `log` + `simplelog` | `./logs/` へファイル出力（動作確認ループ用） |

- バージョンは `cargo add` で最新安定版を解決する。`egui_commonmark` が依存する egui と
  `eframe` の egui のバージョンが一致しない場合は、一致するよう `eframe` 側を調整する。
- **eframe の persistence 機能は使わない**（ホームディレクトリに書き込むため）。
  ファイル出力はすべてプロジェクト（exe のカレントディレクトリ）配下の `./logs/` のみ。

## モジュール構成

```
src/
  main.rs      エントリポイント。ロガー初期化 → NativeOptions → eframe::run_native
  app.rs       UmeApp（eframe::App 実装）。全体レイアウト・ショートカット・D&D・終了確認
  theme.rs     MUJI テーマ（ライト/ダーク）。egui::Style / Visuals の構築
  fonts.rs     システム日本語フォントの読み込み（下記参照）
  editor.rs    エディタペイン。TextEdit + 簡易 Markdown ハイライト（custom layouter）
  preview.rs   プレビューペイン。CommonMarkViewer のラッパー
  file_io.rs   新規/開く/保存/名前を付けて保存、dirty 管理（純ロジック、テスト対象）
  stats.rs     文字数・行数カウント（純ロジック、テスト対象）
  logger.rs    ./logs/ume_YYYYMMDD.log への WriteLogger 初期化
```

GUI に依存しないロジック（`file_io.rs`, `stats.rs`, ハイライトのトークン分割）は
純関数として切り出し、ユニットテストを書く。

## フォント（日本語必須）

システムフォントを実行時に読み込む（バイナリ肥大を避ける）。上から順に試行し、
最初に見つかったものを使う。`.ttc` は epaint `FontData` の index を指定できる。

- Windows: `C:\Windows\Fonts\YuGothM.ttc` → `meiryo.ttc` → `msgothic.ttc`
- macOS: `/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc` → `/System/Library/Fonts/Hiragino Sans GB.ttc`
- Linux: `/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc` ほか Noto CJK の一般的パス

読み込んだフォントは egui の `Proportional` / `Monospace` 両ファミリーの最優先に挿入する
（egui デフォルトフォントはフォールバックとして残す）。
見つからない場合は警告ログを出してデフォルトのまま起動する（クラッシュしない）。

## MUJI テーマ

無印良品らしさ = 生成りの背景、余白、装飾の削ぎ落とし、控えめな深紅のアクセント。

### ライト（デフォルト）
| 用途 | 色 |
|---|---|
| ウィンドウ背景 | `#F6F4EF`（生成り） |
| パネル/エディタ背景 | `#FBFAF7` |
| 本文テキスト | `#35322D`（温かみのある濃灰） |
| 補助テキスト | `#8A857C` |
| 罫線・ボーダー | `#E3DFD7` |
| アクセント（選択・アクティブ・カーソル） | `#7F1F24`（深紅、控えめに使用） |

### ダーク
| 用途 | 色 |
|---|---|
| ウィンドウ背景 | `#26241F` |
| パネル/エディタ背景 | `#2D2B26` |
| 本文テキスト | `#E8E4DC` |
| 補助テキスト | `#8A857C` |
| 罫線・ボーダー | `#3E3B34` |
| アクセント | `#C4646B` |

### スタイル方針
- 角丸は 2〜3px、影なし、ボーダーは 1px 以下。フラット。
- 余白を広く（ペイン内 padding 12px 以上、ツールバーは高さ ~40px）。
- ボタンはテキストのみ（アイコンなし）。hover で背景がわずかに変化する程度。

## 画面レイアウト

```
┌──────────────────────────────────────────────┐
│ Ume   readme.md ●        [編集|分割|プレビュー] [新規][開く][保存] [◐] │ ← TopBottomPanel(top)
├──────────────────────┬───────────────────────┤
│  エディタ            │  プレビュー            │ ← 分割モード時。SidePanel(左,リサイズ可)
│  (TextEdit +         │  (CommonMarkViewer)    │    + CentralPanel
│   簡易ハイライト)    │                        │
├──────────────────────┴───────────────────────┤
│ 1,234 文字 / 56 行                 UTF-8      │ ← TopBottomPanel(bottom) 高さ~24px
└──────────────────────────────────────────────┘
```

- タイトル部: ファイル名（未保存変更ありなら `●` 付き、アクセント色）。
- 表示モード: 「編集 / 分割 / プレビュー」の 3 モードをセグメント風トグルで切替。
- `◐` はライト/ダーク切替。
- ウィンドウタイトルも `ファイル名 ● - Ume` の形式で更新する。

## 機能一覧（v0.1）

1. 新規作成（Ctrl+N）— 未保存変更があれば確認ダイアログ（rfd::MessageDialog）
2. 開く（Ctrl+O）— .md/.markdown/.txt フィルタ。同じく未保存確認
3. 保存（Ctrl+S）/ 名前を付けて保存（Ctrl+Shift+S）
4. ドラッグ＆ドロップでファイルを開く（egui の dropped_files。未保存確認あり）
5. 表示モード切替: 編集のみ / 分割 / プレビューのみ
6. エディタの簡易 Markdown ハイライト（custom layouter、行単位で軽量に）:
   - 見出し行（`#`〜）: 太字/大きめ + 記号部分は補助色
   - コードフェンス内・インラインコード: 等幅 + 背景色
   - 引用行(`>`)・リスト記号・リンクは補助色/アクセント色で控えめに強調
   - **1 行ずつの単純パースで高速に。状態はコードフェンス内フラグのみ**
7. ステータスバー: 文字数（char 数）・行数
8. ライト/ダークテーマ切替
9. ウィンドウを閉じる時、未保存変更があれば確認（ViewportCommand::CancelClose を使用）
10. 起動時引数でファイルパスが渡されたら開く

## ログ（動作確認ループ用・必須）

- 出力先: `./logs/ume_YYYYMMDD.log`（`logs` ディレクトリは起動時に自動作成）
- フォーマット: `HH:MM:SS.mmm [LEVEL] メッセージ`（人間が読みやすい日本語メッセージ）
- 必ず記録するイベント:
  - 起動/終了、フォント読み込み結果（どのフォントを使ったか）
  - 全コマンド実行: 新規/開く/保存/名前を付けて保存（パス・バイト数・成否）
  - D&D 受付（パス）、表示モード切替、テーマ切替
  - 確認ダイアログの表示と選択結果
  - すべてのエラー（ファイル IO 失敗など）は `[ERROR]` で詳細に

## 品質基準

- `cargo build --release` が警告なしで通ること（`cargo clippy` も警告ゼロを目標）
- `cargo test` 全パス（file_io / stats / ハイライトのロジックテスト）
- 大きめ（数千行）の Markdown でも編集がもたつかないこと（ハイライトは行単位処理）
- コード内コメント・ログは日本語。識別子は英語。UI 文言は i18n（v0.2 以降）

---

# v0.2 設計 — 自動リリース / 自動アップデート / i18n / 自動ドキュメント

バージョンを `0.2.0` へ上げる。GitHub リポジトリは **`dikmri/Ume`**（この文字列を
リポジトリ定数として 1 箇所で定義し、updater・ドキュメント生成の両方から参照する）。

## クレート構成の変更（lib + bin 化）

ドキュメント生成器がアプリのメタデータを直接参照できるよう、lib + bin 構成にする。

```
src/lib.rs            全モジュールを公開する（rust_i18n::i18n! の初期化もここ）
src/main.rs           GUI エントリポイント（bin "ume"）
examples/gen_docs.rs  README 生成 + ロケール整合チェック（cargo run --example gen_docs）
locales/ja.yml        日本語ロケール
locales/en.yml        英語ロケール
.github/workflows/ci.yml       CI（clippy / test / gen_docs --check）
.github/workflows/release.yml  タグ push で自動リリース
.github/workflows/docs.yml     rustdoc を GitHub Pages へ自動公開
```

- gen_docs を `examples/` に置く理由: `cargo install` の対象にならず、
  serde_yaml 等のドキュメント生成専用依存を **dev-dependencies** に隔離できるため。
- 新規モジュール: `actions.rs`（操作メタデータ）, `i18n.rs`（ロケール検出・切替）,
  `config.rs`（設定ファイル）, `updater.rs`（自動アップデート）。

## 追加依存

| クレート | 用途 | 種別 |
|---|---|---|
| `rust-i18n` | UI 文言の多言語化（YAML をコンパイル時埋め込み） | deps |
| `sys-locale` | OS のロケール検出 | deps |
| `ureq` (rustls) | GitHub Releases API への HTTP アクセス | deps |
| `serde_json` | API レスポンスの JSON パース | deps |
| `self-replace` | 実行中バイナリの自己置換（Windows のリネームトリックを内包） | deps |
| `serde_yaml`（または後継の互換 crate） | gen_docs でのロケール整合チェック | **dev-deps** |

reqwest/tokio は重いので使わない。バージョン比較は semver crate を使わず手書きの
純関数（`(u64,u64,u64)` タプル比較、`v` プレフィックス許容）+ ユニットテストで行う。

## actions.rs — 操作メタデータ（単一の情報源）

ショートカット・操作一覧の「唯一の定義場所」。アプリの実際のキーバインドも
README の操作表も、必ずここから導出する（ドキュメントと実装の乖離を構造的に防ぐ）。

```rust
pub struct ActionMeta {
    pub id: &'static str,                      // "new" | "open" | "save" | ...
    pub shortcut: Option<(egui::Modifiers, egui::Key)>, // 実バインドそのもの
    pub label_key: &'static str,               // UI ラベルの i18n キー
    pub desc_key: &'static str,                // ドキュメント用説明の i18n キー
}
pub const ACTIONS: &[ActionMeta] = &[ /* new, open, save, save_as,
    view_edit, view_split, view_preview, theme_toggle, language_toggle,
    drag_drop, update_check */ ];
pub fn shortcut_text(shortcut: (egui::Modifiers, egui::Key)) -> String; // "Ctrl+Shift+S" 形式
```

- app.rs のショートカット処理・ツールバーは ACTIONS を参照して構築する
  （id で引く。ハードコードの重複定義を残さない）。
- `shortcut_text` は純関数としてテストする。

## i18n（rust-i18n）

- `src/lib.rs` で `rust_i18n::i18n!("locales", fallback = "en")` を宣言。
- 対応ロケール: `ja` / `en`（追加はファイルを増やすだけの構造にする）。
- UI 文言・ダイアログ文言・README 生成用の説明文はすべて `t!()` 経由にする。
  **ログメッセージだけは従来どおり日本語固定**（動作確認ループ用の開発者向けチャネルのため）。
- 起動時: config に language 設定があればそれ、無ければ `sys-locale` で検出し
  `ja*` なら ja、それ以外は en。決定結果をログに出す。
- ツールバー右側に言語切替ボタン（表示は「あ/A」等シンプルに）。クリックで
  ja ⇔ en をトグルし、config に保存し、ログに出す。
- ロケールキーの命名: `app.*`（共通）, `action.<id>.label` / `action.<id>.desc`,
  `dialog.*`, `status.*`, `update.*`。ja/en で完全に同じキー集合を持つこと
  （gen_docs --check が強制する）。

## config.rs — 設定ファイル（依存なしの手書きパーサ）

- パス: `./config/ume.conf`（実行時カレント配下。ホームディレクトリは使わない）。
- 形式: `key = value` の行形式、`#` でコメント。手書きパーサ（30 行程度）で
  serde/toml 依存を避ける。パーサは純関数としてテスト必須。
- キー: `language`（"ja"/"en"）, `check_updates`（"true"/"false"、既定 true）。
- 保存は上書き書き込みで良い。読み書き失敗はログに warn を出して既定値で継続。

## updater.rs — 自動アップデート

- リポジトリ定数: `pub const GITHUB_REPO: &str = "dikmri/Ume";`（lib のルート付近で定義）。
- 起動時（`check_updates = true` のとき）に `std::thread::spawn` でバックグラウンド確認:
  1. `GET https://api.github.com/repos/{repo}/releases/latest`
     （**User-Agent ヘッダ必須**: `ume/{version}`。タイムアウト 10 秒程度）
  2. `tag_name`（例 `v0.3.0`）と `env!("CARGO_PKG_VERSION")` を手書き semver 比較。
  3. 結果を `Arc<Mutex<UpdateState>>`（Idle/Checking/UpToDate/Available{version, asset_url}/Failed）
     に格納。アプリは毎フレーム軽量に参照。
- 新版がある場合: ツールバー右側にアクセント色の控えめなボタン
  「↑ v0.3.0」（i18n）を表示。クリックで確認ダイアログ → 同意で更新実行:
  1. 実行環境に対応するアセット名を `std::env::consts::{OS, ARCH}` から構築
     （下記アセット命名規約）。`browser_download_url` からダウンロード。
  2. `./update_tmp/` に保存 → `self_replace::self_replace()` で自己置換 →
     一時ファイル削除 → 「更新完了。再起動しますか？」ダイアログ →
     はいなら `std::process::Command::new(current_exe).spawn()` して自分は終了。
- ダウンロード中は UI にスピナー/進行表示（簡素で良い）。
- 失敗（オフライン等）はすべてログに warn/error を出し、UI には出さない
  （更新ボタン経由の失敗のみエラーダイアログ）。
- バージョン比較・アセット名構築は純関数としてテスト必須。
- ネットワークを伴う部分はテスト対象外で良い（実 API を叩くテストを書かない）。

## GitHub Actions

### release.yml（タグ push `v*` で自動リリース）
3 段構成で堅牢に:
1. **create-release**: タグと `Cargo.toml` の version が一致するか検証（不一致なら fail）
   → `gh release create "$TAG" --draft --generate-notes`
2. **build**（matrix）: 以下 4 ターゲットをビルドし `gh release upload` でアセット追加:
   | ランナー | ターゲット | アセット名 |
   |---|---|---|
   | windows-latest | x86_64-pc-windows-msvc | `ume-windows-x86_64.exe` + `.zip` |
   | ubuntu-latest | x86_64-unknown-linux-gnu | `ume-linux-x86_64` + `.tar.gz` |
   | macos-latest | aarch64-apple-darwin | `ume-macos-aarch64` + `.tar.gz` |
   | macos-latest | x86_64-apple-darwin（target 追加でクロスビルド） | `ume-macos-x86_64` + `.tar.gz` |
   - 生バイナリ（無圧縮）はアプリ内 updater 用、zip/tar.gz は手動ダウンロード用。
   - Linux は apt で eframe/rfd のビルド依存を導入
     （libgtk-3-dev, libxkbcommon-dev, libxcb 系など）。
3. **publish**: 全 build 成功後に `gh release edit "$TAG" --draft=false`
- 権限は `permissions: contents: write`、トークンは `GITHUB_TOKEN` を使用。
  サードパーティ action は `actions/checkout` 以外使わない（rustup はランナー標準）。

### ci.yml（push / PR）
ubuntu で: apt 依存導入 → `cargo clippy --all-targets -- -D warnings` →
`cargo test` → `cargo run --example gen_docs -- --check`（README 鮮度 + ロケール整合）。

### docs.yml（main への push で rustdoc を GitHub Pages へ）
`cargo doc --no-deps` → `actions/upload-pages-artifact` + `actions/deploy-pages`。
ルートへのリダイレクト index.html（`ume/` へ）を生成して含める。
`permissions: pages: write, id-token: write`。

## gen_docs（自動ドキュメント / README 自動更新）

`cargo run --example gen_docs` で README.md（日本語）と README.en.md（英語）の
マーカー区間を再生成する。`-- --check` で「再生成結果とディスク上の内容が一致するか」
を検査し、不一致なら差分ファイル名を表示して exit 1（CI で強制）。

- マーカー: `<!-- gen-docs:begin:<section> -->` 〜 `<!-- gen-docs:end:<section> -->`。
  マーカー外は手書き領域として一切変更しない。
- 生成セクション:
  - `operations`: ACTIONS から操作表（操作名 / ショートカット / 説明）を生成。
    ラベル・説明は `rust_i18n::set_locale` を README の言語に合わせて `t!()` で取得。
  - `install`: リポジトリ定数と現行バージョンからインストールコマンドを生成:
    - Windows: `Invoke-WebRequest` で `releases/latest/download/ume-windows-x86_64.exe` を取得
    - macOS: `curl -L` + `chmod +x` + `xattr -d com.apple.quarantine`（未署名バイナリ注意書き付き）
    - Linux: `curl -L` + `chmod +x`
    - ソースから: `cargo install --git https://github.com/dikmri/Ume`
- ロケール整合チェック: locales/*.yml をパースし、全ロケールのキー集合が完全一致
  しなければ欠落キーを列挙して exit 1。
- README.md / README.en.md は相互リンク（「English README」/「日本語 README」）を持つ。

## 今後の機能追加への追従（仕組みで担保）

新機能を追加するときの手順は次の 3 点で強制・自動化される（CLAUDE.md にも明記する）:
1. 操作を追加したら `actions.rs` の ACTIONS に登録（しないと UI に出ない構造）。
2. i18n キーを ja/en 両方に追加（片方だけだと gen_docs --check が CI で fail）。
3. `cargo run --example gen_docs` を実行（忘れて README が古いままだと CI が fail）。

## v0.2 品質基準

- v0.1 の基準に加え: `cargo run --example gen_docs -- --check` がクリーンに通ること。
- 新規純ロジック（semver 比較、アセット名構築、config パーサ、shortcut_text、
  マーカー置換、ロケール整合）はすべてユニットテスト必須。
- `.gitignore` に `/target`, `/logs`, `/config`, `/update_tmp` を含める。
