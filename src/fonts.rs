//! システム日本語フォントの実行時読み込み（バイナリ肥大を避けるため埋め込みはしない）。
//!
//! 候補パスを上から順に試し、最初に見つかったものを egui の `Proportional` /
//! `Monospace` 両ファミリーの最優先フォントとして挿入する。
//! 見つからない場合は警告ログを出し、egui デフォルトフォントのまま起動する
//! （クラッシュしない）。

use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

/// 登録する日本語フォントの内部名。
const FONT_NAME: &str = "ume-jp";

#[cfg(target_os = "windows")]
const CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\YuGothM.ttc",
    r"C:\Windows\Fonts\meiryo.ttc",
    r"C:\Windows\Fonts\msgothic.ttc",
];

#[cfg(target_os = "macos")]
const CANDIDATES: &[&str] = &[
    "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
];

#[cfg(all(unix, not(target_os = "macos")))]
const CANDIDATES: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-VF.ttc",
];

#[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
const CANDIDATES: &[&str] = &[];

/// システムの日本語フォントを読み込み、egui コンテキストへ登録する。
///
/// アプリ起動時に一度だけ呼び出す想定。
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    match load_first_available() {
        Some((path, bytes)) => {
            let data = Arc::new(FontData::from_owned(bytes));
            fonts.font_data.insert(FONT_NAME.to_owned(), data);

            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, FONT_NAME.to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, FONT_NAME.to_owned());

            log::info!("日本語フォントを読み込みました: {path}");
        }
        None => {
            log::warn!("日本語フォントが見つかりませんでした。デフォルトフォントで起動します。");
        }
    }

    ctx.set_fonts(fonts);
}

/// 候補パスを順に試し、最初に読み込めたフォントの (パス, バイト列) を返す。
fn load_first_available() -> Option<(String, Vec<u8>)> {
    for path in CANDIDATES {
        match std::fs::read(path) {
            Ok(bytes) => return Some(((*path).to_string(), bytes)),
            Err(e) => {
                log::debug!("フォント候補を読み込めませんでした: {path} ({e})");
            }
        }
    }
    None
}
