//! 操作メタデータ（単一の情報源）。
//!
//! ショートカット・操作一覧の「唯一の定義場所」。アプリの実際のキーバインドも
//! README の操作表も、必ずここ（[`ACTIONS`]）から導出する。
//! 新しい操作を追加するときは必ずこの配列へ登録し、`action.<id>.label` /
//! `action.<id>.desc` の i18n キーを ja/en 両方のロケールへ追加すること
//! （欠けていると `gen_docs --check` が CI で fail する）。

use egui::{Key, Modifiers};

/// 1 つの操作のメタデータ。
pub struct ActionMeta {
    /// 操作 ID（"new" | "open" | "save" | ...）。ディスパッチや検索に使う。
    pub id: &'static str,
    /// キーボードショートカット（実バインドそのもの）。無い操作は `None`。
    pub shortcut: Option<(Modifiers, Key)>,
    /// UI ラベルの i18n キー。
    pub label_key: &'static str,
    /// ドキュメント用説明の i18n キー。
    pub desc_key: &'static str,
}

/// 全操作の定義。README の操作表はこの並び順で生成される。
pub const ACTIONS: &[ActionMeta] = &[
    ActionMeta {
        id: "new",
        shortcut: Some((Modifiers::COMMAND, Key::N)),
        label_key: "action.new.label",
        desc_key: "action.new.desc",
    },
    ActionMeta {
        id: "open",
        shortcut: Some((Modifiers::COMMAND, Key::O)),
        label_key: "action.open.label",
        desc_key: "action.open.desc",
    },
    ActionMeta {
        id: "save",
        shortcut: Some((Modifiers::COMMAND, Key::S)),
        label_key: "action.save.label",
        desc_key: "action.save.desc",
    },
    ActionMeta {
        id: "save_as",
        shortcut: Some((Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S)),
        label_key: "action.save_as.label",
        desc_key: "action.save_as.desc",
    },
    ActionMeta {
        id: "view_edit",
        shortcut: None,
        label_key: "action.view_edit.label",
        desc_key: "action.view_edit.desc",
    },
    ActionMeta {
        id: "view_split",
        shortcut: None,
        label_key: "action.view_split.label",
        desc_key: "action.view_split.desc",
    },
    ActionMeta {
        id: "view_preview",
        shortcut: None,
        label_key: "action.view_preview.label",
        desc_key: "action.view_preview.desc",
    },
    ActionMeta {
        id: "theme_toggle",
        shortcut: None,
        label_key: "action.theme_toggle.label",
        desc_key: "action.theme_toggle.desc",
    },
    ActionMeta {
        id: "language_toggle",
        shortcut: None,
        label_key: "action.language_toggle.label",
        desc_key: "action.language_toggle.desc",
    },
    ActionMeta {
        id: "drag_drop",
        shortcut: None,
        label_key: "action.drag_drop.label",
        desc_key: "action.drag_drop.desc",
    },
    ActionMeta {
        id: "update_check",
        shortcut: None,
        label_key: "action.update_check.label",
        desc_key: "action.update_check.desc",
    },
];

/// ID で操作メタデータを引く。ID は静的に既知なため、見つからない場合は
/// プログラミングエラーとして panic する。
pub fn find(id: &str) -> &'static ActionMeta {
    ACTIONS
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("未定義の操作 ID です: {id}"))
}

/// ショートカットを "Ctrl+Shift+S" 形式の文字列にする（純関数）。
///
/// README 生成でも使うため、OS に依存しない Windows/Linux 風の表記で統一する。
pub fn shortcut_text(shortcut: (Modifiers, Key)) -> String {
    let (modifiers, key) = shortcut;
    let mods = egui::ModifierNames::NAMES.format(&modifiers, false);
    if mods.is_empty() {
        key.name().to_string()
    } else {
        format!("{mods}+{}", key.name())
    }
}

/// ショートカット付きの操作を「修飾キーが多い順」に返す（純関数）。
///
/// egui の `consume_shortcut` は余分な修飾キーを無視してマッチするため、
/// Ctrl+Shift+S を Ctrl+S より先に判定しないと誤発火する。この順序で
/// ディスパッチすることで、定義順に依存せず常に安全になる。
pub fn shortcut_dispatch_order() -> Vec<&'static ActionMeta> {
    let mut list: Vec<&'static ActionMeta> =
        ACTIONS.iter().filter(|a| a.shortcut.is_some()).collect();
    list.sort_by_key(|a| {
        let m = a.shortcut.expect("filter 済み").0;
        std::cmp::Reverse(modifier_count(m))
    });
    list
}

/// 修飾キーの数を数える（純関数）。
fn modifier_count(m: Modifiers) -> usize {
    [m.alt, m.ctrl, m.shift, m.mac_cmd, m.command]
        .iter()
        .filter(|&&b| b)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_text_formats_single_modifier() {
        let text = shortcut_text((Modifiers::COMMAND, Key::S));
        assert_eq!(text, "Ctrl+S");
    }

    #[test]
    fn shortcut_text_formats_multiple_modifiers() {
        let text = shortcut_text((Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S));
        assert_eq!(text, "Ctrl+Shift+S");
    }

    #[test]
    fn shortcut_text_without_modifiers_is_key_name_only() {
        let text = shortcut_text((Modifiers::default(), Key::F1));
        assert_eq!(text, "F1");
    }

    #[test]
    fn action_ids_are_unique() {
        let mut ids: Vec<&str> = ACTIONS.iter().map(|a| a.id).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before, "操作 ID が重複しています");
    }

    #[test]
    fn find_returns_matching_action() {
        assert_eq!(find("save").id, "save");
        assert_eq!(find("save_as").label_key, "action.save_as.label");
    }

    #[test]
    fn key_naming_convention_matches_id() {
        for meta in ACTIONS {
            assert_eq!(meta.label_key, format!("action.{}.label", meta.id));
            assert_eq!(meta.desc_key, format!("action.{}.desc", meta.id));
        }
    }

    #[test]
    fn dispatch_order_puts_save_as_before_save() {
        let order = shortcut_dispatch_order();
        let pos_save_as = order.iter().position(|a| a.id == "save_as").unwrap();
        let pos_save = order.iter().position(|a| a.id == "save").unwrap();
        assert!(
            pos_save_as < pos_save,
            "Ctrl+Shift+S は Ctrl+S より先に判定される必要があります"
        );
    }
}
