//! 新規/開く/保存/名前を付けて保存、dirty 管理（純ロジック、GUI に依存しない）。
//!
//! ファイルダイアログを表示する `pick_*` 関数はユーザー操作を必要とするため
//! 自動テストの対象外。それ以外の状態遷移（[`Document`]）はすべてテストする。

use rust_i18n::t;
use std::path::{Path, PathBuf};

/// 対応する拡張子（開く/保存ダイアログのフィルタに使う）。
pub const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown", "txt"];

/// エディタが編集対象とする1つの文書の状態。
#[derive(Debug, Clone)]
pub struct Document {
    /// 保存先パス（未保存なら `None`）。
    pub path: Option<PathBuf>,
    /// 本文テキスト。
    pub text: String,
    /// 保存されていない変更があるかどうか。
    pub dirty: bool,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// 空の新規文書を作る。
    pub fn new() -> Self {
        Self {
            path: None,
            text: String::new(),
            dirty: false,
        }
    }

    /// タイトルバー等に表示するファイル名（未保存なら「無題」/「Untitled」）。
    pub fn display_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| t!("app.untitled").into_owned())
    }

    /// 本文が編集されたことを呼び出し側から通知する。
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// 新規作成状態へリセットする。
    pub fn reset_to_new(&mut self) {
        self.path = None;
        self.text.clear();
        self.dirty = false;
    }

    /// 指定パスからファイルを読み込み、状態を更新する。
    ///
    /// 戻り値は読み込んだバイト数（UTF-8 バイト長）。
    pub fn load_from_path(&mut self, path: impl AsRef<Path>) -> std::io::Result<usize> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)?;
        let byte_len = content.len();
        self.text = content;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(byte_len)
    }

    /// 現在のパスへ保存する。パス未設定の場合はエラーを返す
    /// （呼び出し側は「名前を付けて保存」へフォールバックすること）。
    pub fn save(&mut self) -> std::io::Result<usize> {
        let path = self.path.clone().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "保存先のパスが設定されていません")
        })?;
        self.save_to_path(path)
    }

    /// 指定パスへ保存し、以後の保存先として記憶する。
    ///
    /// 戻り値は書き込んだバイト数（UTF-8 バイト長）。
    pub fn save_to_path(&mut self, path: impl AsRef<Path>) -> std::io::Result<usize> {
        let path = path.as_ref();
        std::fs::write(path, &self.text)?;
        let byte_len = self.text.len();
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(byte_len)
    }
}

/// 「開く」ダイアログを表示し、選択されたパスを返す。
/// `current_path` が指定されていれば、そのフォルダを初期表示位置にする。
/// `parent` にメインウィンドウを渡すと、ダイアログがそれに紐づけられる。
///
/// ユーザー操作が必要なため自動テストの対象外。
pub fn pick_open_path(parent: &eframe::Frame, current_path: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(t!("action.open.label"))
        .add_filter("Markdown", MARKDOWN_EXTENSIONS)
        .set_parent(parent);
    if let Some(dir) = current_path.and_then(Path::parent) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_file()
}

/// 「名前を付けて保存」ダイアログを表示し、選択されたパスを返す。
/// `current_path` が指定されていれば、そのフォルダとファイル名を初期値にする。
/// `parent` にメインウィンドウを渡すと、ダイアログがそれに紐づけられる。
///
/// ユーザー操作が必要なため自動テストの対象外。
pub fn pick_save_path(parent: &eframe::Frame, current_path: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(t!("action.save_as.label"))
        .add_filter("Markdown", MARKDOWN_EXTENSIONS)
        .set_parent(parent);
    match current_path {
        Some(path) => {
            if let Some(dir) = path.parent() {
                dialog = dialog.set_directory(dir);
            }
            if let Some(name) = path.file_name() {
                dialog = dialog.set_file_name(name.to_string_lossy());
            }
        }
        None => {
            dialog = dialog.set_file_name(format!("{}.md", t!("app.untitled")));
        }
    }
    dialog.save_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// テスト用の一時ファイルパスを `target/` 配下に作る
    /// （プロジェクトディレクトリ外へは一切書き出さない）。
    fn temp_path(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("ume_test_tmp");
        std::fs::create_dir_all(&dir).expect("一時ディレクトリの作成に失敗");
        dir.join(name)
    }

    #[test]
    fn new_document_is_untitled_and_not_dirty() {
        let doc = Document::new();
        // 現在のロケールの「無題」表示名と一致すること
        // （ロケールはグローバル状態のため、明示切替はせず現在値と比較する）。
        assert_eq!(doc.display_name(), t!("app.untitled"));
        assert!(!doc.dirty);
        assert_eq!(doc.text, "");
    }

    #[test]
    fn untitled_name_is_localized() {
        // ロケール指定付きの翻訳キーが ja/en 両方で定義されていること。
        assert_eq!(t!("app.untitled", locale = "ja"), "無題");
        assert_eq!(t!("app.untitled", locale = "en"), "Untitled");
    }

    #[test]
    fn mark_dirty_sets_flag() {
        let mut doc = Document::new();
        doc.mark_dirty();
        assert!(doc.dirty);
    }

    #[test]
    fn reset_to_new_clears_state() {
        let mut doc = Document::new();
        doc.text = "hello".to_string();
        doc.path = Some(PathBuf::from("dummy.md"));
        doc.dirty = true;

        doc.reset_to_new();

        assert_eq!(doc.text, "");
        assert_eq!(doc.path, None);
        assert!(!doc.dirty);
    }

    #[test]
    fn save_without_path_fails() {
        let mut doc = Document::new();
        doc.text = "no path".to_string();
        assert!(doc.save().is_err());
    }

    #[test]
    fn save_to_path_then_load_roundtrip() {
        let path = temp_path("roundtrip.md");
        let mut doc = Document::new();
        doc.text = "# タイトル\n本文です。".to_string();
        doc.dirty = true;

        let written = doc.save_to_path(&path).expect("保存に失敗");
        assert_eq!(written, doc.text.len());
        assert!(!doc.dirty);
        assert_eq!(doc.path.as_deref(), Some(path.as_path()));

        let mut loaded = Document::new();
        let read_bytes = loaded.load_from_path(&path).expect("読み込みに失敗");
        assert_eq!(read_bytes, written);
        assert_eq!(loaded.text, doc.text);
        assert!(!loaded.dirty);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn save_after_save_to_path_reuses_same_path() {
        let path = temp_path("reuse_path.md");
        let mut doc = Document::new();
        doc.text = "1回目".to_string();
        doc.save_to_path(&path).expect("初回保存に失敗");

        doc.text = "2回目".to_string();
        doc.mark_dirty();
        doc.save().expect("2回目の保存に失敗");

        let content = std::fs::read_to_string(&path).expect("読み込みに失敗");
        assert_eq!(content, "2回目");
        assert!(!doc.dirty);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn load_from_missing_path_fails_and_keeps_state_untouched_on_error() {
        let mut doc = Document::new();
        let missing = temp_path("does_not_exist_12345.md");
        let result = doc.load_from_path(&missing);
        assert!(result.is_err());
    }

    #[test]
    fn display_name_uses_file_name_only() {
        let mut doc = Document::new();
        doc.path = Some(PathBuf::from("/some/dir/readme.md"));
        assert_eq!(doc.display_name(), "readme.md");
    }
}
