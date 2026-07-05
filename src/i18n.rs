//! ロケール検出・切替。
//!
//! 対応ロケールは `ja` / `en`。追加するときは `locales/<code>.yml` を増やし、
//! [`SUPPORTED_LOCALES`] へ追記するだけでよい構造にしている。
//! ロケールの決定ロジックは純関数（テスト対象）として分離する。

/// 対応ロケール一覧。
pub const SUPPORTED_LOCALES: &[&str] = &["ja", "en"];

/// 既定ロケール（フォールバック先と同じ）。
pub const DEFAULT_LOCALE: &str = "en";

/// OS のロケール文字列（例 "ja-JP", "en-US"）から対応ロケールを決める（純関数）。
///
/// `ja*` なら ja、それ以外（不明含む）は en。
pub fn locale_for_system(sys_locale: Option<&str>) -> &'static str {
    match sys_locale {
        Some(s) if s.to_ascii_lowercase().starts_with("ja") => "ja",
        _ => DEFAULT_LOCALE,
    }
}

/// 設定値と OS ロケールから起動時ロケールを決める（純関数）。
///
/// config に対応ロケールの設定があればそれを優先し、無ければ OS から検出する。
pub fn resolve_locale(config_language: Option<&str>, sys_locale: Option<&str>) -> &'static str {
    if let Some(lang) = config_language
        && let Some(found) = SUPPORTED_LOCALES.iter().find(|&&l| l == lang)
    {
        return found;
    }
    locale_for_system(sys_locale)
}

/// 起動時のロケール初期化。決定結果をログに出し、適用したロケールを返す。
pub fn init(config_language: Option<&str>) -> &'static str {
    let sys = sys_locale::get_locale();
    let locale = resolve_locale(config_language, sys.as_deref());
    rust_i18n::set_locale(locale);
    log::info!(
        "表示言語を決定しました: {locale} (設定={}, OS={})",
        config_language.unwrap_or("未設定"),
        sys.as_deref().unwrap_or("不明")
    );
    locale
}

/// 現在のロケールを返す。
pub fn current() -> String {
    rust_i18n::locale().to_string()
}

/// ja ⇔ en をトグルし、適用後のロケールを返す。
pub fn toggle() -> &'static str {
    let next = if current() == "ja" { "en" } else { "ja" };
    rust_i18n::set_locale(next);
    log::info!("表示言語を切り替えました: {next}");
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_ja_variants_map_to_ja() {
        assert_eq!(locale_for_system(Some("ja")), "ja");
        assert_eq!(locale_for_system(Some("ja-JP")), "ja");
        assert_eq!(locale_for_system(Some("JA-JP")), "ja");
    }

    #[test]
    fn system_non_ja_maps_to_en() {
        assert_eq!(locale_for_system(Some("en-US")), "en");
        assert_eq!(locale_for_system(Some("de-DE")), "en");
        assert_eq!(locale_for_system(None), "en");
    }

    #[test]
    fn config_language_takes_precedence() {
        assert_eq!(resolve_locale(Some("en"), Some("ja-JP")), "en");
        assert_eq!(resolve_locale(Some("ja"), Some("en-US")), "ja");
    }

    #[test]
    fn unsupported_config_language_falls_back_to_system() {
        assert_eq!(resolve_locale(Some("fr"), Some("ja-JP")), "ja");
        assert_eq!(resolve_locale(Some("fr"), Some("en-US")), "en");
        assert_eq!(resolve_locale(None, Some("ja-JP")), "ja");
    }
}
