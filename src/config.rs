//! 設定ファイル（`./config/ume.conf`）。
//!
//! `key = value` の行形式・`#` コメントの手書きパーサで、serde/toml 依存を
//! 避ける。パース・シリアライズは純関数（テスト対象）。
//! パスは実行時カレントディレクトリ配下のみを使い、ホームディレクトリには
//! 一切書き込まない。

use std::path::Path;

/// 設定ファイルのディレクトリ。
pub const CONFIG_DIR: &str = "./config";
/// 設定ファイルのパス。
pub const CONFIG_PATH: &str = "./config/ume.conf";

/// アプリ設定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// 表示言語（"ja" / "en"）。`None` なら OS ロケールから自動判定。
    pub language: Option<String>,
    /// 起動時に更新確認を行うか（既定 true）。
    pub check_updates: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { language: None, check_updates: true }
    }
}

/// `key = value` 形式のテキストから設定を読み取る（純関数）。
///
/// - `#` 以降と空行は無視する。
/// - 不明なキー・不正な値は黙って無視し、既定値のままにする
///   （呼び出し側の `load` がファイル全体の失敗のみ warn ログを出す）。
pub fn parse(text: &str) -> Config {
    let mut config = Config::default();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "language" if crate::i18n::SUPPORTED_LOCALES.contains(&value) => {
                config.language = Some(value.to_string());
            }
            "check_updates" => match value {
                "true" => config.check_updates = true,
                "false" => config.check_updates = false,
                _ => {}
            },
            _ => {}
        }
    }
    config
}

/// 設定を `key = value` 形式のテキストにする（純関数）。
pub fn serialize(config: &Config) -> String {
    let mut out = String::from("# Ume 設定ファイル\n");
    if let Some(lang) = &config.language {
        out.push_str(&format!("language = {lang}\n"));
    }
    out.push_str(&format!("check_updates = {}\n", config.check_updates));
    out
}

impl Config {
    /// `./config/ume.conf` から設定を読み込む。
    ///
    /// ファイルが無い・読めない場合は warn ログを出して既定値で継続する。
    pub fn load() -> Self {
        let path = Path::new(CONFIG_PATH);
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let config = parse(&text);
                log::info!("設定を読み込みました: {CONFIG_PATH} ({config:?})");
                config
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                log::info!("設定ファイルが無いため既定値で起動します: {CONFIG_PATH}");
                Self::default()
            }
            Err(e) => {
                log::warn!("設定の読み込みに失敗したため既定値で継続します: {CONFIG_PATH} ({e})");
                Self::default()
            }
        }
    }

    /// `./config/ume.conf` へ設定を保存する（上書き）。
    ///
    /// 失敗しても warn ログを出して継続する（アプリは止めない）。
    pub fn save(&self) {
        if let Err(e) = std::fs::create_dir_all(CONFIG_DIR) {
            log::warn!("設定ディレクトリの作成に失敗しました: {CONFIG_DIR} ({e})");
            return;
        }
        match std::fs::write(CONFIG_PATH, serialize(self)) {
            Ok(()) => log::info!("設定を保存しました: {CONFIG_PATH} ({self:?})"),
            Err(e) => log::warn!("設定の保存に失敗しました: {CONFIG_PATH} ({e})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_gives_defaults() {
        let config = parse("");
        assert_eq!(config, Config::default());
        assert!(config.check_updates);
        assert_eq!(config.language, None);
    }

    #[test]
    fn parses_language_and_check_updates() {
        let config = parse("language = ja\ncheck_updates = false\n");
        assert_eq!(config.language.as_deref(), Some("ja"));
        assert!(!config.check_updates);
    }

    #[test]
    fn ignores_comments_and_blank_lines() {
        let text = "# コメント行\n\nlanguage = en # 行末コメント\n   \n";
        let config = parse(text);
        assert_eq!(config.language.as_deref(), Some("en"));
    }

    #[test]
    fn ignores_unknown_keys_and_invalid_values() {
        let text = "unknown_key = 42\nlanguage = fr\ncheck_updates = maybe\n";
        let config = parse(text);
        // fr は未対応ロケールなので無視、check_updates も不正値なので既定値のまま。
        assert_eq!(config.language, None);
        assert!(config.check_updates);
    }

    #[test]
    fn tolerates_whitespace_around_equals() {
        let config = parse("  language=ja\ncheck_updates   =   false");
        assert_eq!(config.language.as_deref(), Some("ja"));
        assert!(!config.check_updates);
    }

    #[test]
    fn serialize_then_parse_roundtrip() {
        let original = Config { language: Some("ja".to_string()), check_updates: false };
        let text = serialize(&original);
        assert_eq!(parse(&text), original);

        let default_config = Config::default();
        assert_eq!(parse(&serialize(&default_config)), default_config);
    }

    #[test]
    fn line_without_equals_is_ignored() {
        let config = parse("language ja\ncheck_updates = false");
        assert_eq!(config.language, None);
        assert!(!config.check_updates);
    }
}
