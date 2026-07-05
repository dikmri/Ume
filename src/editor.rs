//! エディタペイン。`TextEdit` + 簡易 Markdown ハイライト（custom layouter）。
//!
//! ハイライトのトークン分割ロジック（行 → スタイル区間のリスト）は
//! egui に依存しない純関数として実装し、ユニットテストで検証する。
//! 1 行ずつの単純パースのみで、状態はコードフェンス内フラグのみを持ち回る。

use crate::theme::Palette;
use egui::text::{LayoutJob, TextFormat};
use egui::{FontId, TextBuffer};

// ============================================================================
// 純ロジック（GUI に依存しない）: トークン分割
// ============================================================================

/// 行内のスタイル種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// 通常のテキスト。
    Plain,
    /// 見出しの `#` 記号部分（レベル 1〜6）。
    HeadingMarker(u8),
    /// 見出しの本文部分（レベル 1〜6）。
    HeadingText(u8),
    /// コードフェンス（` ``` `）の行そのもの。
    CodeFenceMarker,
    /// コードフェンス内の本文行。
    CodeFenceBody,
    /// インラインコード（バッククォート含む）。
    InlineCode,
    /// 引用行（`>`）。
    BlockQuote,
    /// リスト記号部分。
    ListMarker,
    /// リンク（`[text](url)`）。
    Link,
}

/// 行内の1スタイル区間（バイトオフセットは行内相対）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
}

/// 1行分のハイライト結果。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LineHighlight {
    pub spans: Vec<Span>,
    /// この行を処理した後、コードフェンスの中にいるかどうか。
    pub in_code_fence_after: bool,
}

/// 1行をトークン分割する。
///
/// `in_code_fence_before` は直前の行までの時点でコードフェンスの中に
/// いたかどうか。戻り値の `in_code_fence_after` を次の行の入力として渡す。
pub fn highlight_line(line: &str, in_code_fence_before: bool) -> LineHighlight {
    let is_fence_line = line.trim_start().starts_with("```");

    if in_code_fence_before {
        return if is_fence_line {
            LineHighlight {
                spans: vec![Span { start: 0, end: line.len(), kind: TokenKind::CodeFenceMarker }],
                in_code_fence_after: false,
            }
        } else {
            LineHighlight {
                spans: whole_line_span(line, TokenKind::CodeFenceBody),
                in_code_fence_after: true,
            }
        };
    }

    if is_fence_line {
        return LineHighlight {
            spans: vec![Span { start: 0, end: line.len(), kind: TokenKind::CodeFenceMarker }],
            in_code_fence_after: true,
        };
    }

    if let Some(level) = heading_marker_level(line) {
        let marker_end = level as usize;
        let mut spans = vec![Span { start: 0, end: marker_end, kind: TokenKind::HeadingMarker(level) }];
        scan_inline(line, marker_end, TokenKind::HeadingText(level), &mut spans);
        return LineHighlight { spans, in_code_fence_after: false };
    }

    if is_blockquote_line(line) {
        return LineHighlight {
            spans: whole_line_span(line, TokenKind::BlockQuote),
            in_code_fence_after: false,
        };
    }

    if let Some(marker_end) = list_marker_end(line) {
        let mut spans = vec![Span { start: 0, end: marker_end, kind: TokenKind::ListMarker }];
        scan_inline(line, marker_end, TokenKind::Plain, &mut spans);
        return LineHighlight { spans, in_code_fence_after: false };
    }

    let mut spans = Vec::new();
    scan_inline(line, 0, TokenKind::Plain, &mut spans);
    LineHighlight { spans, in_code_fence_after: false }
}

/// 空行以外なら行全体を1つの Span にする（空行なら Span 無し）。
fn whole_line_span(line: &str, kind: TokenKind) -> Vec<Span> {
    if line.is_empty() {
        Vec::new()
    } else {
        vec![Span { start: 0, end: line.len(), kind }]
    }
}

/// ATX 見出し（`#`〜`######` + 半角スペース or 行末）のレベルを判定する。
fn heading_marker_level(line: &str) -> Option<u8> {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && i < 6 && bytes[i] == b'#' {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    if i == bytes.len() || bytes[i] == b' ' {
        Some(i as u8)
    } else {
        None
    }
}

/// 引用行（先頭 3 文字以内の半角スペースの後に `>`）かどうか判定する。
fn is_blockquote_line(line: &str) -> bool {
    let stripped = line.trim_start_matches(' ');
    let indent = line.len() - stripped.len();
    indent <= 3 && stripped.as_bytes().first() == Some(&b'>')
}

/// リスト記号（`- `, `* `, `+ ` または `1. ` / `1) `）の終端バイト位置を返す。
fn list_marker_end(line: &str) -> Option<usize> {
    let stripped = line.trim_start_matches(' ');
    let indent = line.len() - stripped.len();
    if indent > 8 {
        return None;
    }
    let bytes = stripped.as_bytes();
    if bytes.is_empty() {
        return None;
    }

    if matches!(bytes[0], b'-' | b'*' | b'+') && bytes.len() > 1 && bytes[1] == b' ' {
        return Some(indent + 2);
    }

    let mut j = 0usize;
    while j < bytes.len() && bytes[j].is_ascii_digit() {
        j += 1;
    }
    if j > 0 && j < bytes.len() && matches!(bytes[j], b'.' | b')') && j + 1 < bytes.len() && bytes[j + 1] == b' ' {
        return Some(indent + j + 2);
    }

    None
}

/// `start` 以降を走査し、インラインコード・リンクを検出しながら
/// `default_kind` で残りを埋める形で `spans` に追記する。
fn scan_inline(line: &str, start: usize, default_kind: TokenKind, spans: &mut Vec<Span>) {
    let bytes = line.as_bytes();
    let mut i = start;
    let mut plain_start = start;

    while i < line.len() {
        match bytes[i] {
            b'`' => {
                if let Some(rel_end) = line[i + 1..].find('`') {
                    let end = i + 1 + rel_end + 1;
                    if plain_start < i {
                        spans.push(Span { start: plain_start, end: i, kind: default_kind });
                    }
                    spans.push(Span { start: i, end, kind: TokenKind::InlineCode });
                    i = end;
                    plain_start = end;
                    continue;
                }
            }
            b'[' => {
                if let Some(end) = try_parse_link(line, i) {
                    if plain_start < i {
                        spans.push(Span { start: plain_start, end: i, kind: default_kind });
                    }
                    spans.push(Span { start: i, end, kind: TokenKind::Link });
                    i = end;
                    plain_start = end;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }

    if plain_start < line.len() {
        spans.push(Span { start: plain_start, end: line.len(), kind: default_kind });
    }
}

/// `line[start]` が `[` であることを前提に `[text](url)` 形式を解析し、
/// マッチすれば終端（`)` の次のバイト位置）を返す。
fn try_parse_link(line: &str, start: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    debug_assert_eq!(bytes[start], b'[');

    let close_bracket = line[start + 1..].find(']')? + start + 1;
    if close_bracket + 1 >= line.len() || bytes[close_bracket + 1] != b'(' {
        return None;
    }
    let paren_body_start = close_bracket + 2;
    let close_paren_rel = line[paren_body_start..].find(')')?;
    Some(paren_body_start + close_paren_rel + 1)
}

/// テキスト全体をトークン分割する。コードフェンス内フラグを行間で持ち回る。
pub fn highlight_text(text: &str) -> Vec<LineHighlight> {
    let mut in_fence = false;
    let mut result = Vec::new();
    for line in text.split('\n') {
        let lh = highlight_line(line, in_fence);
        in_fence = lh.in_code_fence_after;
        result.push(lh);
    }
    result
}

// ============================================================================
// egui 依存部分: LayoutJob 生成とキャッシュ
// ============================================================================

/// 本文の基準フォントサイズ（pt）。
const BODY_SIZE: f32 = 15.0;
/// コード表示の等幅フォントサイズ（pt）。
const CODE_SIZE: f32 = 14.0;

/// テキストが変わった時だけトークン分割をやり直すキャッシュ。
///
/// `TextEdit` の custom layouter は毎フレーム呼ばれるため、行のトークン分割
/// （このモジュール上部の純関数群）を毎回やり直すと大きな文書で重くなる。
/// 前回パースしたテキストと同一であれば、パース結果を再利用する
/// （設計書の「単純に前回テキストとの比較でキャッシュ」方式）。
pub struct HighlightCache {
    last_text: String,
    last_lines: Vec<LineHighlight>,
}

impl Default for HighlightCache {
    fn default() -> Self {
        Self::new()
    }
}

impl HighlightCache {
    pub fn new() -> Self {
        Self { last_text: String::new(), last_lines: Vec::new() }
    }

    /// テキストが前回と異なる場合のみトークン分割をやり直す。
    fn ensure_parsed(&mut self, text: &str) {
        if self.last_text != text {
            self.last_lines = highlight_text(text);
            self.last_text = text.to_owned();
        }
    }

    /// 現在のテキスト・パレット・折り返し幅から `LayoutJob` を構築する。
    ///
    /// トークン分割結果はキャッシュされるが、`LayoutJob` 自体の組み立て
    /// （色・フォントの割り当て）は軽量なため毎回行う。
    pub fn layout_job(&mut self, text: &str, palette: Palette, wrap_width: f32) -> LayoutJob {
        self.ensure_parsed(text);
        build_layout_job(text, &self.last_lines, palette, wrap_width)
    }
}

/// トークン分割結果からエディタ表示用の `LayoutJob` を組み立てる。
fn build_layout_job(text: &str, lines: &[LineHighlight], palette: Palette, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;

    let raw_lines: Vec<&str> = text.split('\n').collect();
    let line_count = raw_lines.len();

    for (i, (line, lh)) in raw_lines.iter().zip(lines.iter()).enumerate() {
        for span in &lh.spans {
            let piece = &line[span.start..span.end];
            job.append(piece, 0.0, format_for(span.kind, palette));
        }
        if i + 1 < line_count {
            job.append("\n", 0.0, format_for(TokenKind::Plain, palette));
        }
    }

    job
}

/// トークン種別から `TextFormat`（色・フォント）を決める。
fn format_for(kind: TokenKind, palette: Palette) -> TextFormat {
    match kind {
        TokenKind::Plain => TextFormat {
            font_id: FontId::proportional(BODY_SIZE),
            color: palette.text,
            ..Default::default()
        },
        TokenKind::HeadingMarker(_) => TextFormat {
            font_id: FontId::proportional(BODY_SIZE),
            color: palette.text_muted,
            ..Default::default()
        },
        TokenKind::HeadingText(level) => {
            let size = BODY_SIZE + (7.0 - level as f32).max(1.0) * 1.5;
            TextFormat { font_id: FontId::proportional(size), color: palette.text, ..Default::default() }
        }
        TokenKind::CodeFenceMarker => TextFormat {
            font_id: FontId::monospace(CODE_SIZE),
            color: palette.text_muted,
            background: palette.code_bg,
            ..Default::default()
        },
        TokenKind::CodeFenceBody => TextFormat {
            font_id: FontId::monospace(CODE_SIZE),
            color: palette.text,
            background: palette.code_bg,
            ..Default::default()
        },
        TokenKind::InlineCode => TextFormat {
            font_id: FontId::monospace(CODE_SIZE),
            color: palette.text,
            background: palette.code_bg,
            ..Default::default()
        },
        TokenKind::BlockQuote => TextFormat {
            font_id: FontId::proportional(BODY_SIZE),
            color: palette.text_muted,
            italics: true,
            ..Default::default()
        },
        TokenKind::ListMarker => TextFormat {
            font_id: FontId::proportional(BODY_SIZE),
            color: palette.accent,
            ..Default::default()
        },
        TokenKind::Link => TextFormat {
            font_id: FontId::proportional(BODY_SIZE),
            color: palette.accent,
            underline: egui::Stroke::new(1.0, palette.accent),
            ..Default::default()
        },
    }
}

/// エディタ用の custom layouter を備えた `TextEdit` を表示する。
///
/// `text` の変更検知（dirty 化）は呼び出し側が `Response::changed()` で行う。
pub fn show(
    ui: &mut egui::Ui,
    text: &mut dyn TextBuffer,
    cache: &mut HighlightCache,
    palette: Palette,
) -> egui::Response {
    let mut layouter = |ui: &egui::Ui, buf: &dyn TextBuffer, wrap_width: f32| {
        let job = cache.layout_job(buf.as_str(), palette, wrap_width);
        ui.ctx().fonts_mut(|f| f.layout_job(job))
    };

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::TextEdit::multiline(text)
                .desired_width(f32::INFINITY)
                .frame(egui::Frame::NONE)
                .layouter(&mut layouter)
                .show(ui)
                .response
                .response
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    /// スパン列が行のバイト範囲全体を隙間・重複なく覆っているかを検証する。
    fn assert_covers_line(line: &str, spans: &[Span]) {
        let mut expected_start = 0usize;
        for span in spans {
            assert_eq!(span.start, expected_start, "隙間または重複: {spans:?} for {line:?}");
            assert!(span.start <= span.end);
            expected_start = span.end;
        }
        assert_eq!(expected_start, line.len(), "行全体を覆っていない: {spans:?} for {line:?}");
    }

    #[test]
    fn plain_line_is_single_plain_span() {
        let lh = highlight_line("hello world", false);
        assert_covers_line("hello world", &lh.spans);
        assert_eq!(lh.spans, vec![Span { start: 0, end: 11, kind: TokenKind::Plain }]);
        assert!(!lh.in_code_fence_after);
    }

    #[test]
    fn empty_line_has_no_spans() {
        let lh = highlight_line("", false);
        assert!(lh.spans.is_empty());
        assert!(!lh.in_code_fence_after);
    }

    #[test]
    fn heading_level_one_splits_marker_and_text() {
        let lh = highlight_line("# Title", false);
        assert_covers_line("# Title", &lh.spans);
        assert_eq!(lh.spans[0], Span { start: 0, end: 1, kind: TokenKind::HeadingMarker(1) });
        assert_eq!(lh.spans[1], Span { start: 1, end: 7, kind: TokenKind::HeadingText(1) });
    }

    #[test]
    fn heading_level_six_is_recognized() {
        let lh = highlight_line("###### small", false);
        assert_eq!(lh.spans[0].kind, TokenKind::HeadingMarker(6));
        assert_eq!(lh.spans[0].end, 6);
    }

    #[test]
    fn seven_hashes_is_not_a_heading() {
        let lh = highlight_line("####### not heading", false);
        assert_covers_line("####### not heading", &lh.spans);
        assert_eq!(lh.spans.len(), 1);
        assert_eq!(lh.spans[0].kind, TokenKind::Plain);
    }

    #[test]
    fn hash_without_space_is_not_a_heading() {
        let lh = highlight_line("#NoSpace", false);
        assert_eq!(lh.spans, vec![Span { start: 0, end: 8, kind: TokenKind::Plain }]);
    }

    #[test]
    fn empty_heading_marker_only() {
        let lh = highlight_line("###", false);
        assert_covers_line("###", &lh.spans);
        assert_eq!(lh.spans, vec![Span { start: 0, end: 3, kind: TokenKind::HeadingMarker(3) }]);
    }

    #[test]
    fn blockquote_line_is_whole_line_span() {
        let lh = highlight_line("> quoted text", false);
        assert_covers_line("> quoted text", &lh.spans);
        assert_eq!(lh.spans, vec![Span { start: 0, end: 13, kind: TokenKind::BlockQuote }]);
    }

    #[test]
    fn unordered_list_marker_splits_marker_and_text() {
        let lh = highlight_line("- item", false);
        assert_covers_line("- item", &lh.spans);
        assert_eq!(lh.spans[0], Span { start: 0, end: 2, kind: TokenKind::ListMarker });
        assert_eq!(lh.spans[1], Span { start: 2, end: 6, kind: TokenKind::Plain });
    }

    #[test]
    fn ordered_list_marker_splits_marker_and_text() {
        let lh = highlight_line("12. item", false);
        assert_covers_line("12. item", &lh.spans);
        assert_eq!(lh.spans[0], Span { start: 0, end: 4, kind: TokenKind::ListMarker });
        assert_eq!(lh.spans[1], Span { start: 4, end: 8, kind: TokenKind::Plain });
    }

    #[test]
    fn triple_dash_is_not_a_list_marker() {
        let lh = highlight_line("---", false);
        assert_covers_line("---", &lh.spans);
        assert_eq!(lh.spans.len(), 1);
        assert_eq!(lh.spans[0].kind, TokenKind::Plain);
    }

    #[test]
    fn inline_code_is_detected_within_plain_text() {
        let line = "use `foo()` here";
        let lh = highlight_line(line, false);
        assert_covers_line(line, &lh.spans);
        assert_eq!(lh.spans.len(), 3);
        assert_eq!(lh.spans[0].kind, TokenKind::Plain);
        assert_eq!(&line[lh.spans[1].start..lh.spans[1].end], "`foo()`");
        assert_eq!(lh.spans[1].kind, TokenKind::InlineCode);
        assert_eq!(lh.spans[2].kind, TokenKind::Plain);
    }

    #[test]
    fn unterminated_backtick_stays_plain() {
        let line = "no closing `backtick here";
        let lh = highlight_line(line, false);
        assert_covers_line(line, &lh.spans);
        assert_eq!(lh.spans, vec![Span { start: 0, end: line.len(), kind: TokenKind::Plain }]);
    }

    #[test]
    fn link_is_detected() {
        let line = "[text](url) end";
        let lh = highlight_line(line, false);
        assert_covers_line(line, &lh.spans);
        assert_eq!(lh.spans[0].kind, TokenKind::Link);
        assert_eq!(&line[lh.spans[0].start..lh.spans[0].end], "[text](url)");
        assert_eq!(lh.spans[1].kind, TokenKind::Plain);
    }

    #[test]
    fn malformed_link_stays_plain() {
        let line = "[not a link( missing bits";
        let lh = highlight_line(line, false);
        assert_covers_line(line, &lh.spans);
        assert_eq!(lh.spans.len(), 1);
        assert_eq!(lh.spans[0].kind, TokenKind::Plain);
    }

    #[test]
    fn code_fence_lifecycle_across_lines() {
        let open = highlight_line("```rust", false);
        assert_eq!(open.spans, vec![Span { start: 0, end: 7, kind: TokenKind::CodeFenceMarker }]);
        assert!(open.in_code_fence_after);

        let body_line = "let x = 1; # not a heading";
        let body = highlight_line(body_line, true);
        assert_eq!(
            body.spans,
            vec![Span { start: 0, end: body_line.len(), kind: TokenKind::CodeFenceBody }]
        );
        assert!(body.in_code_fence_after);

        let close = highlight_line("```", true);
        assert_eq!(close.spans, vec![Span { start: 0, end: 3, kind: TokenKind::CodeFenceMarker }]);
        assert!(!close.in_code_fence_after);

        let after = highlight_line("# heading again", false);
        assert_eq!(after.spans[0].kind, TokenKind::HeadingMarker(1));
    }

    #[test]
    fn highlight_text_threads_fence_flag_across_lines() {
        let text = "# Title\n```\ncode here\n```\nafter";
        let lines = highlight_text(text);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0].spans[0].kind, TokenKind::HeadingMarker(1));
        assert_eq!(lines[1].spans[0].kind, TokenKind::CodeFenceMarker);
        assert!(lines[1].in_code_fence_after);
        assert_eq!(lines[2].spans[0].kind, TokenKind::CodeFenceBody);
        assert!(lines[2].in_code_fence_after);
        assert_eq!(lines[3].spans[0].kind, TokenKind::CodeFenceMarker);
        assert!(!lines[3].in_code_fence_after);
        assert_eq!(lines[4].spans[0].kind, TokenKind::Plain);
    }

    #[test]
    fn japanese_text_byte_ranges_are_valid() {
        let line = "# 見出し";
        let lh = highlight_line(line, false);
        assert_covers_line(line, &lh.spans);
        assert_eq!(lh.spans[0], Span { start: 0, end: 1, kind: TokenKind::HeadingMarker(1) });
        // 残りは "見出し" の前に半角スペースを含む部分。
        assert_eq!(&line[lh.spans[1].start..lh.spans[1].end], " 見出し");
    }

    #[test]
    fn highlight_cache_reuses_result_when_text_unchanged() {
        let mut cache = HighlightCache::new();
        let text = "# a\nb";
        let _ = cache.layout_job(text, Palette::for_theme(false), 100.0);
        let cached_lines_ptr_len_before = cache.last_lines.len();
        let _ = cache.layout_job(text, Palette::for_theme(false), 200.0);
        assert_eq!(cache.last_lines.len(), cached_lines_ptr_len_before);
        assert_eq!(cache.last_text, text);
    }
}
