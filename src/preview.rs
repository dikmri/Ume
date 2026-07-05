//! プレビューペイン。`CommonMarkViewer` の薄いラッパー。

use egui_commonmark::CommonMarkCache;

/// Markdown のプレビューをスクロール可能な領域に描画する。
pub fn show(ui: &mut egui::Ui, cache: &mut CommonMarkCache, text: &str) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.style_mut().url_in_tooltip = true;
        egui_commonmark::CommonMarkViewer::new().show(ui, cache, text);
    });
}
