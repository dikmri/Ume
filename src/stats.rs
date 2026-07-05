//! 文字数・行数カウント（純ロジック、GUI に依存しない）。
//!
//! 文字数は `chars().count()` で数える（コードポイント単位）。

/// テキストの統計情報。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextStats {
    /// 文字数（`chars().count()`）。
    pub char_count: usize,
    /// 行数（改行 `\n` の数 + 1）。
    pub line_count: usize,
}

/// テキストから文字数・行数を計算する。
pub fn compute_stats(text: &str) -> TextStats {
    TextStats {
        char_count: text.chars().count(),
        line_count: text.split('\n').count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_has_one_line_and_zero_chars() {
        let stats = compute_stats("");
        assert_eq!(stats.char_count, 0);
        assert_eq!(stats.line_count, 1);
    }

    #[test]
    fn single_line_counts_chars() {
        let stats = compute_stats("hello");
        assert_eq!(stats.char_count, 5);
        assert_eq!(stats.line_count, 1);
    }

    #[test]
    fn multi_line_counts_lines() {
        let stats = compute_stats("a\nb\nc");
        assert_eq!(stats.char_count, 5);
        assert_eq!(stats.line_count, 3);
    }

    #[test]
    fn trailing_newline_adds_empty_final_line() {
        let stats = compute_stats("a\n");
        assert_eq!(stats.char_count, 2);
        assert_eq!(stats.line_count, 2);
    }

    #[test]
    fn multibyte_japanese_characters_count_as_one_char_each() {
        let stats = compute_stats("あいう\nえお");
        assert_eq!(stats.char_count, 6); // あ,い,う,\n,え,お
        assert_eq!(stats.line_count, 2);
    }
}
