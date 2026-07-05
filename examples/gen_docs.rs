//! README 自動生成 + ロケール整合チェック。
//!
//! 使い方:
//! - `cargo run --example gen_docs` — README.md / README.en.md のマーカー区間を再生成する。
//! - `cargo run --example gen_docs -- --check` — 再生成結果とディスク上の内容が一致するか、
//!   および全ロケールのキー集合が一致するかを検査し、不一致なら exit 1（CI 用）。
//!
//! マーカー（`<!-- gen-docs:begin:<section> -->` 〜 `<!-- gen-docs:end:<section> -->`）の
//! 外側は手書き領域として一切変更しない。
//!
//! 操作表は [`ume::actions::ACTIONS`]、インストールコマンドは [`ume::GITHUB_REPO`] と
//! [`ume::VERSION`] から導出する（ドキュメントと実装の乖離を構造的に防ぐ）。

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

/// ロケールファイルのディレクトリ。
const LOCALES_DIR: &str = "locales";

/// 生成対象の README と対応ロケール。
const TARGETS: &[(&str, &str)] = &[("README.md", "ja"), ("README.en.md", "en")];

fn main() -> ExitCode {
    let check_mode = std::env::args().any(|a| a == "--check");

    // 1) ロケール整合チェック（全ロケールのキー集合が完全一致すること）。
    let key_sets = match load_locale_key_sets() {
        Ok(sets) => sets,
        Err(e) => {
            eprintln!("ロケールファイルの読み込みに失敗しました: {e}");
            return ExitCode::FAILURE;
        }
    };
    let locale_errors = locale_consistency_errors(&key_sets);
    if !locale_errors.is_empty() {
        eprintln!("ロケールのキー集合が一致していません:");
        for error in &locale_errors {
            eprintln!("  - {error}");
        }
        return ExitCode::FAILURE;
    }
    println!(
        "ロケール整合 OK: {} ロケール / {} キー",
        key_sets.len(),
        key_sets.values().next().map(BTreeSet::len).unwrap_or(0)
    );

    // 2) README のマーカー区間を再生成する。
    let mut stale_files: Vec<&str> = Vec::new();
    for (path, locale) in TARGETS {
        rust_i18n::set_locale(locale);

        let original = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("{path} を読み込めませんでした: {e}");
                return ExitCode::FAILURE;
            }
        };

        let generated = match regenerate(&original) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("{path} の生成に失敗しました: {e}");
                return ExitCode::FAILURE;
            }
        };

        if generated == original {
            println!("変更なし: {path}");
        } else if check_mode {
            stale_files.push(path);
        } else {
            if let Err(e) = std::fs::write(path, &generated) {
                eprintln!("{path} の書き込みに失敗しました: {e}");
                return ExitCode::FAILURE;
            }
            println!("更新しました: {path}");
        }
    }

    if check_mode && !stale_files.is_empty() {
        eprintln!("README が実装と一致していません: {}", stale_files.join(", "));
        eprintln!("`cargo run --example gen_docs` を実行して再生成してください。");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

/// README 全体を受け取り、マーカー区間（operations / install）を再生成して返す。
fn regenerate(content: &str) -> Result<String, String> {
    let content = replace_section(content, "operations", &operations_table())?;
    replace_section(&content, "install", &install_section())
}

// ============================================================================
// マーカー置換（純関数・テスト対象）
// ============================================================================

/// マーカー区間の中身を `body` で置き換える（純関数）。
///
/// マーカー行そのものは保持し、区間外は一切変更しない。
/// マーカーが見つからない場合はエラーを返す。
fn replace_section(content: &str, section: &str, body: &str) -> Result<String, String> {
    let begin_marker = format!("<!-- gen-docs:begin:{section} -->");
    let end_marker = format!("<!-- gen-docs:end:{section} -->");

    let begin_pos = content
        .find(&begin_marker)
        .ok_or_else(|| format!("マーカーが見つかりません: {begin_marker}"))?;
    let after_begin = begin_pos + begin_marker.len();
    let end_rel = content[after_begin..]
        .find(&end_marker)
        .ok_or_else(|| format!("マーカーが見つかりません: {end_marker}"))?;
    let end_pos = after_begin + end_rel;

    let mut out = String::with_capacity(content.len() + body.len());
    out.push_str(&content[..after_begin]);
    out.push('\n');
    out.push_str(body.trim_end());
    out.push('\n');
    out.push_str(&content[end_pos..]);
    Ok(out)
}

// ============================================================================
// セクション生成（ACTIONS / リポジトリ定数から導出）
// ============================================================================

/// 操作表を現在のロケールで生成する。
fn operations_table() -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "| {} | {} | {} |\n",
        ume::tr("app.readme_col_operation"),
        ume::tr("app.readme_col_shortcut"),
        ume::tr("app.readme_col_desc")
    ));
    out.push_str("|---|---|---|\n");
    for meta in ume::actions::ACTIONS {
        let label = ume::tr(meta.label_key);
        let shortcut = meta
            .shortcut
            .map(ume::actions::shortcut_text)
            .map(|s| format!("`{s}`"))
            .unwrap_or_else(|| "—".to_string());
        let desc = ume::tr(meta.desc_key);
        out.push_str(&format!("| {label} | {shortcut} | {desc} |\n"));
    }
    out
}

/// インストール手順を現在のロケールで生成する。
///
/// コマンドはリポジトリ定数（[`ume::GITHUB_REPO`]）とリリースワークフローの
/// アセット命名規約から導出する。
fn install_section() -> String {
    let repo = ume::GITHUB_REPO;
    let base = format!("https://github.com/{repo}/releases/latest/download");
    let latest_line = rust_i18n::replace_patterns(
        &ume::tr("app.install_latest"),
        &["version", "repo"],
        &[ume::VERSION.to_string(), repo.to_string()],
    );
    let win = ume::tr("app.install_windows");
    let mac = ume::tr("app.install_macos");
    let mac_note = ume::tr("app.install_macos_note");
    let linux = ume::tr("app.install_linux");
    let cargo = ume::tr("app.install_cargo");

    format!(
        r#"{latest_line}

### {win}

```powershell
Invoke-WebRequest -Uri "{base}/ume-windows-x86_64.exe" -OutFile "ume.exe"
```

### {mac}

```sh
# Apple Silicon
curl -L -o ume "{base}/ume-macos-aarch64"
# Intel
curl -L -o ume "{base}/ume-macos-x86_64"
chmod +x ume
xattr -d com.apple.quarantine ume
```

{mac_note}

### {linux}

```sh
curl -L -o ume "{base}/ume-linux-x86_64"
chmod +x ume
```

### {cargo}

```sh
cargo install --git https://github.com/{repo}
```
"#
    )
}

// ============================================================================
// ロケール整合チェック（純関数・テスト対象）
// ============================================================================

/// `locales/*.yml` を読み込み、ロケール名 → キー集合の対応を返す。
fn load_locale_key_sets() -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    let mut sets = BTreeMap::new();
    let entries =
        std::fs::read_dir(LOCALES_DIR).map_err(|e| format!("{LOCALES_DIR} を開けません: {e}"))?;
    for entry in entries {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yml") {
            continue;
        }
        let locale = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .ok_or_else(|| format!("不正なファイル名: {}", path.display()))?;
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("{} の読み込み失敗: {e}", path.display()))?;
        let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(&text)
            .map_err(|e| format!("{} の YAML パース失敗: {e}", path.display()))?;
        sets.insert(locale, keys_from_yaml(&value));
    }
    if sets.is_empty() {
        return Err(format!("{LOCALES_DIR} に .yml ファイルがありません"));
    }
    Ok(sets)
}

/// パース済み YAML からキー集合を取り出す（純関数）。
///
/// ネストしたマップはドット結合で平坦化し、メタキー `_version` は除外する。
fn keys_from_yaml(value: &serde_yaml_ng::Value) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    collect_keys(value, "", &mut keys);
    keys.remove("_version");
    keys
}

fn collect_keys(value: &serde_yaml_ng::Value, prefix: &str, keys: &mut BTreeSet<String>) {
    if let Some(mapping) = value.as_mapping() {
        for (k, v) in mapping {
            let Some(k) = k.as_str() else { continue };
            let full = if prefix.is_empty() { k.to_string() } else { format!("{prefix}.{k}") };
            if v.as_mapping().is_some() {
                collect_keys(v, &full, keys);
            } else {
                keys.insert(full);
            }
        }
    }
}

/// 全ロケールのキー集合を突き合わせ、欠落キーを列挙する（純関数）。
fn locale_consistency_errors(sets: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    let union: BTreeSet<&String> = sets.values().flatten().collect();
    let mut errors = Vec::new();
    for (locale, keys) in sets {
        for &key in &union {
            if !keys.contains(key) {
                errors.push(format!("{locale}.yml に欠落キー: {key}"));
            }
        }
    }
    errors
}

// ============================================================================
// テスト（Cargo.toml の `[[example]] test = true` により `cargo test` で実行される）
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ---- replace_section ----

    #[test]
    fn replace_section_swaps_only_marked_region() {
        let content = "前文\n<!-- gen-docs:begin:x -->\n古い内容\n<!-- gen-docs:end:x -->\n後文\n";
        let result = replace_section(content, "x", "新しい内容").unwrap();
        assert_eq!(
            result,
            "前文\n<!-- gen-docs:begin:x -->\n新しい内容\n<!-- gen-docs:end:x -->\n後文\n"
        );
    }

    #[test]
    fn replace_section_is_idempotent() {
        let content = "<!-- gen-docs:begin:x -->\n古い\n<!-- gen-docs:end:x -->";
        let once = replace_section(content, "x", "本文").unwrap();
        let twice = replace_section(&once, "x", "本文").unwrap();
        assert_eq!(once, twice);
    }

    #[test]
    fn replace_section_fails_when_begin_marker_missing() {
        let content = "マーカーなし\n<!-- gen-docs:end:x -->";
        assert!(replace_section(content, "x", "本文").is_err());
    }

    #[test]
    fn replace_section_fails_when_end_marker_missing() {
        let content = "<!-- gen-docs:begin:x -->\n本文";
        assert!(replace_section(content, "x", "本文").is_err());
    }

    #[test]
    fn replace_section_does_not_touch_other_sections() {
        let content = "<!-- gen-docs:begin:a -->\nA\n<!-- gen-docs:end:a -->\n<!-- gen-docs:begin:b -->\nB\n<!-- gen-docs:end:b -->";
        let result = replace_section(content, "a", "A2").unwrap();
        assert!(result.contains("A2"));
        assert!(result.contains("\nB\n"));
    }

    // ---- keys_from_yaml / locale_consistency_errors ----

    #[test]
    fn keys_from_yaml_flattens_nested_maps_and_skips_version() {
        let value: serde_yaml_ng::Value =
            serde_yaml_ng::from_str("_version: 1\nflat.key: v\nnested:\n  inner: v\n").unwrap();
        let keys = keys_from_yaml(&value);
        assert!(keys.contains("flat.key"));
        assert!(keys.contains("nested.inner"));
        assert!(!keys.contains("_version"));
        assert_eq!(keys.len(), 2);
    }

    #[test]
    fn identical_key_sets_have_no_errors() {
        let mut sets = BTreeMap::new();
        sets.insert("ja".to_string(), BTreeSet::from(["a".to_string(), "b".to_string()]));
        sets.insert("en".to_string(), BTreeSet::from(["a".to_string(), "b".to_string()]));
        assert!(locale_consistency_errors(&sets).is_empty());
    }

    #[test]
    fn missing_key_is_reported_with_locale_name() {
        let mut sets = BTreeMap::new();
        sets.insert("ja".to_string(), BTreeSet::from(["a".to_string(), "b".to_string()]));
        sets.insert("en".to_string(), BTreeSet::from(["a".to_string()]));
        let errors = locale_consistency_errors(&sets);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("en.yml"));
        assert!(errors[0].contains('b'));
    }

    // ---- 実ファイル・実 ACTIONS との整合（回帰テスト） ----

    #[test]
    fn actual_locale_files_are_consistent() {
        let sets = load_locale_key_sets().expect("locales/*.yml の読み込みに失敗");
        assert!(sets.contains_key("ja"), "locales/ja.yml が必要です");
        assert!(sets.contains_key("en"), "locales/en.yml が必要です");
        let errors = locale_consistency_errors(&sets);
        assert!(errors.is_empty(), "ロケール不整合: {errors:?}");
    }

    #[test]
    fn operations_table_has_one_row_per_action() {
        rust_i18n::set_locale("ja");
        let table = operations_table();
        let rows = table.lines().count();
        // ヘッダ 2 行 + 操作数
        assert_eq!(rows, ume::actions::ACTIONS.len() + 2);
        assert!(table.contains("Ctrl+Shift+S"));
    }

    #[test]
    fn install_section_derives_from_repo_constant() {
        rust_i18n::set_locale("en");
        let section = install_section();
        assert!(section.contains(ume::GITHUB_REPO));
        assert!(section.contains("ume-windows-x86_64.exe"));
        assert!(section.contains("ume-linux-x86_64"));
        assert!(section.contains("ume-macos-aarch64"));
        assert!(section.contains("ume-macos-x86_64"));
        assert!(section.contains(ume::VERSION));
    }
}
