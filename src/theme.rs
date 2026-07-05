//! MUJI テーマ（ライト/ダーク）。`egui::Style` / `Visuals` の構築。
//!
//! 無印良品らしさ = 生成りの背景、余白、装飾の削ぎ落とし、控えめな深紅のアクセント。
//! 角丸は 2px、影なし、ボーダーは 1px。

use egui::{Color32, CornerRadius, Stroke, Visuals};

/// テーマの配色パレット。
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// ウィンドウ背景。
    pub window_bg: Color32,
    /// パネル/エディタ背景。
    pub panel_bg: Color32,
    /// 本文テキスト。
    pub text: Color32,
    /// 補助テキスト。
    pub text_muted: Color32,
    /// 罫線・ボーダー。
    pub border: Color32,
    /// アクセント（選択・アクティブ・カーソル）。
    pub accent: Color32,
    /// インラインコード/コードフェンスの背景。
    pub code_bg: Color32,
}

/// ライト（デフォルト）パレット。
pub const LIGHT: Palette = Palette {
    window_bg: Color32::from_rgb(0xF6, 0xF4, 0xEF),
    panel_bg: Color32::from_rgb(0xFB, 0xFA, 0xF7),
    text: Color32::from_rgb(0x35, 0x32, 0x2D),
    text_muted: Color32::from_rgb(0x8A, 0x85, 0x7C),
    border: Color32::from_rgb(0xE3, 0xDF, 0xD7),
    accent: Color32::from_rgb(0x7F, 0x1F, 0x24),
    code_bg: Color32::from_rgb(0xEE, 0xEB, 0xE3),
};

/// ダークパレット。
pub const DARK: Palette = Palette {
    window_bg: Color32::from_rgb(0x26, 0x24, 0x1F),
    panel_bg: Color32::from_rgb(0x2D, 0x2B, 0x26),
    text: Color32::from_rgb(0xE8, 0xE4, 0xDC),
    text_muted: Color32::from_rgb(0x8A, 0x85, 0x7C),
    border: Color32::from_rgb(0x3E, 0x3B, 0x34),
    accent: Color32::from_rgb(0xC4, 0x64, 0x6B),
    code_bg: Color32::from_rgb(0x35, 0x32, 0x2C),
};

impl Palette {
    /// `dark` に応じたパレットを返す。
    pub fn for_theme(dark: bool) -> Self {
        if dark { DARK } else { LIGHT }
    }
}

/// パレットから `egui::Visuals` を構築する。
fn build_visuals(palette: Palette, dark: bool) -> Visuals {
    let mut visuals = if dark { Visuals::dark() } else { Visuals::light() };

    visuals.dark_mode = dark;
    visuals.window_fill = palette.window_bg;
    visuals.panel_fill = palette.panel_bg;
    visuals.override_text_color = Some(palette.text);
    visuals.weak_text_color = Some(palette.text_muted);
    visuals.hyperlink_color = palette.accent;
    visuals.extreme_bg_color = palette.panel_bg;
    visuals.faint_bg_color = palette.border;
    visuals.window_stroke = Stroke::new(1.0, palette.border);

    visuals.selection.bg_fill = palette.accent.linear_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);

    // フラット・角丸控えめ・ボーダー1px の共通スタイル。
    let corner = CornerRadius::same(2);
    visuals.widgets.noninteractive.corner_radius = corner;
    visuals.widgets.inactive.corner_radius = corner;
    visuals.widgets.hovered.corner_radius = corner;
    visuals.widgets.active.corner_radius = corner;
    visuals.widgets.open.corner_radius = corner;

    visuals.widgets.noninteractive.bg_fill = palette.panel_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);

    visuals.widgets.inactive.bg_fill = palette.panel_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text);

    // hover 時にわずかに背景が変化する程度に留める。
    visuals.widgets.hovered.bg_fill = palette.border;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text);

    visuals.widgets.active.bg_fill = palette.accent.linear_multiply(0.2);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.accent);

    visuals.widgets.open.bg_fill = palette.panel_bg;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, palette.text);

    visuals
}

/// egui コンテキストへライト/ダーク両方の Visuals を登録し、初期テーマを適用する。
///
/// 以後のテーマ切替は `ctx.set_theme(...)` だけで済む。
pub fn install(ctx: &egui::Context, dark_mode: bool) {
    ctx.set_visuals_of(egui::Theme::Light, build_visuals(LIGHT, false));
    ctx.set_visuals_of(egui::Theme::Dark, build_visuals(DARK, true));
    ctx.set_theme(if dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });

    // 余白を広く、ボタンはテキストのみで装飾を抑える。
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.window_margin = egui::Margin::same(12);
        style.spacing.menu_margin = egui::Margin::same(8);
    });
}
