# Ume — 開発ガイド（プロジェクト共通ルール）

Rust 製 Markdown エディター。設計の詳細は [DESIGN.md](DESIGN.md) を参照。

## ビルド・チェックコマンド

```sh
cargo build --release                    # リリースビルド（警告ゼロを維持）
cargo clippy --all-targets -- -D warnings # 警告ゼロを維持（CI と同条件）
cargo test                               # 全テスト（examples/gen_docs のテストも含む）
cargo run --example gen_docs             # README.md / README.en.md を再生成
cargo run --example gen_docs -- --check  # README 鮮度 + ロケール整合チェック（CI と同条件）
```

## 新機能（操作）を追加するときの手順（必須）

ドキュメントと実装の乖離は以下の 3 点で構造的に防止されている。
新しい操作を追加するときは必ずこの手順に従うこと。

1. **`src/actions.rs` の `ACTIONS` に登録する。**
   ショートカット・ツールバー・README 操作表はすべてここから導出される
   （登録しないと UI に出ない構造になっている）。
2. **i18n キーを `locales/ja.yml` と `locales/en.yml` の両方へ追加する。**
   `action.<id>.label` / `action.<id>.desc` の命名規約に従う。
   片方だけ追加した場合は `gen_docs --check` が CI で fail する。
3. **`cargo run --example gen_docs` を実行して README を再生成する。**
   忘れて README が古いままだと CI が fail する。

## リリース手順

1. `Cargo.toml` の `version` を上げる（semver）。
2. `cargo run --example gen_docs` で README のバージョン表記を更新する。
3. 変更をコミットして main へ push する（CI が通ることを確認）。
4. `git tag vX.Y.Z && git push origin vX.Y.Z` — release.yml が起動し、
   タグと Cargo.toml の version 一致検証 → 4 ターゲットのビルド →
   GitHub Release 公開まで自動で行われる。
5. 公開されると、旧バージョンのアプリが起動時に新版を検知し、
   アプリ内から 1 クリックで自己更新できる。

## プロジェクト固有の制約

- **ファイル出力は実行時カレントディレクトリ配下のみ**（`./logs/`, `./config/`, `./update_tmp/`）。
  ホームディレクトリ・`%APPDATA%` へは一切書き込まない（eframe の persistence も使わない）。
- **UI 文言は `t!()`（rust-i18n）経由**。ログメッセージだけは日本語固定
  （動作確認ループ用の開発者向けチャネルのため）。
- コード内コメント・ログは日本語、識別子は英語。ソースは UTF-8（BOM なし）。
- リポジトリ定数は `src/lib.rs` の `GITHUB_REPO`（`dikmri/Ume`）。updater と
  gen_docs の両方がこれを参照する。ハードコードを増やさないこと。
- リリースアセットの命名規約は `src/updater.rs` の `asset_name` と
  `.github/workflows/release.yml` で一致させること。
- GUI の動作確認はユーザーが行う。エージェントは `cargo run` でアプリを
  起動したままにしないこと。
