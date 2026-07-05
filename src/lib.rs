//! # Ume — 超軽量・高速な Markdown エディター
//!
//! 無印良品のようにシンプルで上質な UI を目指す、100% Rust 製の
//! クロスプラットフォーム Markdown エディター。
//!
//! この lib クレートは GUI アプリ本体（bin `ume`）と、README 自動生成器
//! （`examples/gen_docs.rs`）の両方から利用される。操作メタデータ
//! （[`actions::ACTIONS`]）とリポジトリ定数（[`GITHUB_REPO`]）を単一の
//! 情報源とし、ドキュメントと実装の乖離を構造的に防ぐ。

// UI 文言の多言語化（locales/*.yml をコンパイル時に埋め込む）。
rust_i18n::i18n!("locales", fallback = "en");

pub mod actions;
pub mod app;
pub mod config;
pub mod editor;
pub mod file_io;
pub mod fonts;
pub mod i18n;
pub mod logger;
pub mod preview;
pub mod stats;
pub mod theme;
pub mod updater;

/// GitHub リポジトリ（`owner/name`）。updater とドキュメント生成の両方が参照する
/// 単一の情報源。
pub const GITHUB_REPO: &str = "dikmri/Ume";

/// 現在のバージョン（Cargo.toml の version）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 動的キーで翻訳を取得するヘルパー。
///
/// `t!` マクロは `i18n!` を宣言したクレート内でしか使えないため、
/// examples（gen_docs）など lib の外から翻訳を引くときはこの関数を使う。
pub fn tr(key: &str) -> String {
    rust_i18n::t!(key).into_owned()
}
