//! Ume — 超軽量・高速な Markdown エディター（GUI エントリポイント）。
//!
//! ロガー初期化 → 設定読み込み → ロケール決定 → eframe::run_native。
//! ロジックはすべて lib 側（`ume` クレート）にある。

use std::path::PathBuf;

fn main() -> eframe::Result {
    ume::logger::init();

    let app_config = ume::config::Config::load();
    ume::i18n::init(app_config.language.as_deref());

    let initial_path = std::env::args().nth(1).map(PathBuf::from);

    let viewport = egui::ViewportBuilder::default()
        .with_title("Ume")
        .with_inner_size([1200.0, 800.0])
        .with_min_inner_size([600.0, 400.0]);

    let native_options = eframe::NativeOptions { viewport, ..Default::default() };

    let result = eframe::run_native(
        "Ume",
        native_options,
        Box::new(move |cc| Ok(Box::new(ume::app::UmeApp::new(cc, initial_path, app_config)))),
    );

    if let Err(e) = &result {
        log::error!("アプリの実行に失敗しました: {e}");
    }

    result
}
