//! `UmeApp`（`eframe::App` 実装）。全体レイアウト・ショートカット・D&D・終了確認・
//! 言語切替・自動アップデート UI。
//!
//! ショートカットとツールバーの操作は [`crate::actions::ACTIONS`] から導出する
//! （ハードコードの重複定義を持たない）。

use crate::updater::UpdateState;
use crate::{actions, config, editor, file_io, i18n, preview, stats, theme, updater};
use egui::KeyboardShortcut;
use rust_i18n::t;
use std::path::PathBuf;

/// 画面の表示モード。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Edit,
    Split,
    Preview,
}

impl ViewMode {
    /// 対応する操作 ID（actions.rs の定義と一致させる）。
    fn action_id(self) -> &'static str {
        match self {
            Self::Edit => "view_edit",
            Self::Split => "view_split",
            Self::Preview => "view_preview",
        }
    }

    /// 現在のロケールでの表示ラベル。
    fn label(self) -> String {
        t!(actions::find(self.action_id()).label_key).into_owned()
    }
}

/// Ume アプリ本体。
pub struct UmeApp {
    document: file_io::Document,
    view_mode: ViewMode,
    dark_mode: bool,
    app_config: config::Config,
    commonmark_cache: egui_commonmark::CommonMarkCache,
    highlight_cache: editor::HighlightCache,
    update_state: updater::SharedUpdateState,
    /// 更新ボタン経由の実行中かどうか（起動時確認の失敗と区別してダイアログを出すため）。
    installing: bool,
    /// 終了確認済みフラグ。true になったら次の close_requested は素通りさせる
    /// （CancelClose → ダイアログ表示 → Close 再送、が無限ループしないようにするため）。
    close_confirmed: bool,
    /// 直近に送信したウィンドウタイトル（変化した時だけ再送する）。
    last_title: String,
}

impl UmeApp {
    /// アプリを初期化する。`initial_path` は起動引数で渡されたファイルパス。
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        initial_path: Option<PathBuf>,
        app_config: config::Config,
    ) -> Self {
        crate::fonts::install(&cc.egui_ctx);

        let dark_mode = false;
        theme::install(&cc.egui_ctx, dark_mode);

        let mut document = file_io::Document::new();
        if let Some(path) = initial_path {
            match document.load_from_path(&path) {
                Ok(bytes) => {
                    log::info!("起動引数のファイルを開きました: パス={}, バイト数={}", path.display(), bytes);
                }
                Err(e) => {
                    log::error!("起動引数のファイルを開けませんでした: パス={}, エラー={}", path.display(), e);
                }
            }
        }

        // 起動時の更新確認（設定で無効化可能）。
        let update_state = updater::new_shared_state();
        if app_config.check_updates {
            updater::spawn_check(update_state.clone(), cc.egui_ctx.clone());
        } else {
            log::info!("設定により更新確認をスキップしました (check_updates = false)");
        }

        log::info!("Ume v{} を起動しました", crate::VERSION);

        Self {
            document,
            view_mode: ViewMode::Split,
            dark_mode,
            app_config,
            commonmark_cache: egui_commonmark::CommonMarkCache::default(),
            highlight_cache: editor::HighlightCache::new(),
            update_state,
            installing: false,
            close_confirmed: false,
            last_title: String::new(),
        }
    }

    fn palette(&self) -> theme::Palette {
        theme::Palette::for_theme(self.dark_mode)
    }

    fn panel_frame(&self) -> egui::Frame {
        egui::Frame::new().fill(self.palette().panel_bg).inner_margin(12)
    }

    fn toolbar_frame(&self) -> egui::Frame {
        let p = self.palette();
        egui::Frame::new()
            .fill(p.window_bg)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .stroke(egui::Stroke::new(1.0, p.border))
    }

    // ------------------------------------------------------------------
    // ファイル操作（未保存確認を伴う）
    // ------------------------------------------------------------------

    /// 破棄してよいか確認する。dirty でなければ常に続行してよい。
    /// `action_label` は現在のロケールでの操作名（ダイアログ本文に埋め込む）。
    fn confirm_discard_if_dirty(&mut self, frame: &eframe::Frame, action_label: &str) -> bool {
        if !self.document.dirty {
            return true;
        }

        log::info!("「{action_label}」のため未保存確認ダイアログを表示します");
        let result = rfd::MessageDialog::new()
            .set_title(t!("dialog.unsaved.title"))
            .set_description(t!("dialog.unsaved.body", action = action_label))
            .set_level(rfd::MessageLevel::Warning)
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .set_parent(frame)
            .show();
        log::info!("未保存確認ダイアログの選択結果: {result}");

        match result {
            rfd::MessageDialogResult::Yes => self.do_save(frame),
            rfd::MessageDialogResult::No => true,
            _ => false,
        }
    }

    /// 操作 ID で処理を実行する（ショートカット・ツールバーの共通ディスパッチ）。
    fn run_action(&mut self, id: &str, frame: &eframe::Frame) {
        match id {
            "new" => self.do_new(frame),
            "open" => self.do_open(frame),
            "save" => {
                self.do_save(frame);
            }
            "save_as" => {
                self.do_save_as(frame);
            }
            _ => log::warn!("ディスパッチ対象外の操作 ID です: {id}"),
        }
    }

    fn do_new(&mut self, frame: &eframe::Frame) {
        if !self.confirm_discard_if_dirty(frame, &t!("action.new.label")) {
            return;
        }
        self.document.reset_to_new();
        log::info!("新規作成しました");
    }

    fn do_open(&mut self, frame: &eframe::Frame) {
        if !self.confirm_discard_if_dirty(frame, &t!("action.open.label")) {
            return;
        }
        log::info!("開くダイアログを表示します");
        match file_io::pick_open_path(frame, self.document.path.as_deref()) {
            Some(path) => self.load_path(path),
            None => log::info!("開くはキャンセルされました"),
        }
    }

    fn load_path(&mut self, path: PathBuf) {
        match self.document.load_from_path(&path) {
            Ok(bytes) => {
                log::info!("開きました: パス={}, バイト数={}", path.display(), bytes);
            }
            Err(e) => {
                log::error!("開くのに失敗しました: パス={}, エラー={}", path.display(), e);
                Self::show_error_dialog(&t!("dialog.error.open_failed", error = e));
            }
        }
    }

    /// 現在のパスへ保存する。パス未設定なら「名前を付けて保存」にフォールバックする。
    /// 戻り値は保存（またはキャンセルではなく完了）できたかどうか。
    fn do_save(&mut self, frame: &eframe::Frame) -> bool {
        if self.document.path.is_some() {
            match self.document.save() {
                Ok(bytes) => {
                    log::info!(
                        "保存しました: パス={}, バイト数={}",
                        self.document.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
                        bytes
                    );
                    true
                }
                Err(e) => {
                    log::error!("保存に失敗しました: エラー={e}");
                    Self::show_error_dialog(&t!("dialog.error.save_failed", error = e));
                    false
                }
            }
        } else {
            self.do_save_as(frame)
        }
    }

    /// 「名前を付けて保存」を実行する。戻り値は保存できたかどうか。
    fn do_save_as(&mut self, frame: &eframe::Frame) -> bool {
        log::info!("名前を付けて保存ダイアログを表示します");
        match file_io::pick_save_path(frame, self.document.path.as_deref()) {
            Some(path) => match self.document.save_to_path(&path) {
                Ok(bytes) => {
                    log::info!("名前を付けて保存しました: パス={}, バイト数={}", path.display(), bytes);
                    true
                }
                Err(e) => {
                    log::error!("名前を付けて保存に失敗しました: パス={}, エラー={}", path.display(), e);
                    Self::show_error_dialog(&t!("dialog.error.save_failed", error = e));
                    false
                }
            },
            None => {
                log::info!("名前を付けて保存はキャンセルされました");
                false
            }
        }
    }

    fn show_error_dialog(description: &str) {
        rfd::MessageDialog::new()
            .set_title(t!("dialog.error.title"))
            .set_description(description)
            .set_level(rfd::MessageLevel::Error)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }

    // ------------------------------------------------------------------
    // 入力ハンドリング
    // ------------------------------------------------------------------

    fn handle_dropped_files(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        if let Some(path) = dropped.into_iter().find_map(|f| f.path) {
            log::info!("D&D でファイルを受け付けました: パス={}", path.display());
            if self.confirm_discard_if_dirty(frame, &t!("action.drag_drop.label")) {
                self.load_path(path);
            }
        }
    }

    /// ACTIONS のショートカット定義をディスパッチする。
    ///
    /// `shortcut_dispatch_order` が修飾キーの多い順（Ctrl+Shift+S → Ctrl+S）を
    /// 保証するため、ここでは順に消費するだけでよい。
    fn handle_shortcuts(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        for meta in actions::shortcut_dispatch_order() {
            let Some((modifiers, key)) = meta.shortcut else {
                continue;
            };
            let shortcut = KeyboardShortcut::new(modifiers, key);
            if ctx.input_mut(|i| i.consume_shortcut(&shortcut)) {
                log::info!(
                    "ショートカットを受け付けました: {} ({})",
                    actions::shortcut_text((modifiers, key)),
                    meta.id
                );
                self.run_action(meta.id, frame);
            }
        }
    }

    fn handle_close_request(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if !close_requested {
            return;
        }
        if self.close_confirmed {
            log::info!("終了確認済みのためウィンドウを閉じます");
            return;
        }

        // 一旦キャンセルしてから確認する（無限ループ防止のため close_confirmed で管理）。
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);

        if !self.document.dirty {
            log::info!("未保存の変更がないため終了します");
            self.close_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        log::info!("終了確認ダイアログを表示します（未保存の変更あり）");
        let result = rfd::MessageDialog::new()
            .set_title(t!("dialog.unsaved.title"))
            .set_description(t!("dialog.unsaved.body_close"))
            .set_level(rfd::MessageLevel::Warning)
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .set_parent(frame)
            .show();
        log::info!("終了確認ダイアログの選択結果: {result}");

        match result {
            rfd::MessageDialogResult::Yes if self.do_save(frame) => {
                self.close_confirmed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            rfd::MessageDialogResult::Yes => {
                // 保存に失敗（またはキャンセル）: 閉じない。
            }
            rfd::MessageDialogResult::No => {
                self.close_confirmed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {
                // キャンセル: 何もせず開いたままにする。
            }
        }
    }

    fn update_window_title(&mut self, ctx: &egui::Context) {
        let dirty_marker = if self.document.dirty { " ●" } else { "" };
        let title = format!("{}{} - Ume", self.document.display_name(), dirty_marker);
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.dark_mode = !self.dark_mode;
        let theme = if self.dark_mode { egui::Theme::Dark } else { egui::Theme::Light };
        ctx.set_theme(theme);
        log::info!("テーマを切り替えました: {}", if self.dark_mode { "ダーク" } else { "ライト" });
    }

    /// 表示言語をトグルし、設定へ保存する。
    fn toggle_language(&mut self) {
        let new_locale = i18n::toggle();
        self.app_config.language = Some(new_locale.to_string());
        self.app_config.save();
    }

    // ------------------------------------------------------------------
    // 自動アップデート
    // ------------------------------------------------------------------

    /// バックグラウンド処理の完了イベント（自己置換完了・失敗）を処理する。
    fn process_update_events(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        match updater::snapshot(&self.update_state) {
            UpdateState::Installed { version } => {
                // 同じイベントを再処理しないよう先に Idle へ戻す。
                updater::store(&self.update_state, UpdateState::Idle);
                self.installing = false;

                log::info!("更新完了ダイアログを表示します（新バージョン: {version}）");
                let result = rfd::MessageDialog::new()
                    .set_title(t!("dialog.update.title"))
                    .set_description(t!("dialog.update.done"))
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .set_parent(frame)
                    .show();
                log::info!("更新完了ダイアログの選択結果: {result}");
                if result == rfd::MessageDialogResult::Yes {
                    self.restart_application(ctx, frame);
                }
            }
            UpdateState::Failed(error) => {
                updater::store(&self.update_state, UpdateState::Idle);
                if self.installing {
                    // 更新ボタン経由の失敗のみエラーダイアログを出す（起動時確認の失敗はログのみ）。
                    self.installing = false;
                    Self::show_error_dialog(&t!("dialog.update.failed", error = error));
                }
            }
            _ => {}
        }
    }

    /// 新しいバイナリで再起動する（未保存の変更があれば先に確認する）。
    fn restart_application(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !self.confirm_discard_if_dirty(frame, &t!("action.update_check.label")) {
            log::info!("再起動をキャンセルしました（次回起動時に新バージョンが有効になります）");
            return;
        }
        match std::env::current_exe() {
            Ok(exe) => match std::process::Command::new(&exe).spawn() {
                Ok(_) => {
                    log::info!("新しいバージョンを起動しました: {}", exe.display());
                    self.close_confirmed = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => {
                    log::error!("再起動に失敗しました: {e}");
                    Self::show_error_dialog(&t!("dialog.update.failed", error = e));
                }
            },
            Err(e) => {
                log::error!("実行ファイルパスの取得に失敗しました: {e}");
                Self::show_error_dialog(&t!("dialog.update.failed", error = e));
            }
        }
    }

    /// ツールバー右側のアップデート表示（新版ボタン / ダウンロード中スピナー）。
    fn show_update_widget(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        match updater::snapshot(&self.update_state) {
            UpdateState::Available { version, asset_url } => {
                let text = egui::RichText::new(
                    t!("update.available_button", version = version).into_owned(),
                )
                .color(palette.accent);
                let response = ui
                    .button(text)
                    .on_hover_text(t!("update.available_tooltip", version = version).into_owned());
                if response.clicked() {
                    log::info!("更新確認ダイアログを表示します（新バージョン: {version}）");
                    let result = rfd::MessageDialog::new()
                        .set_title(t!("dialog.update.title"))
                        .set_description(t!("dialog.update.confirm", version = version))
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show();
                    log::info!("更新確認ダイアログの選択結果: {result}");
                    if result == rfd::MessageDialogResult::Yes {
                        self.installing = true;
                        updater::spawn_install(
                            self.update_state.clone(),
                            ui.ctx().clone(),
                            version,
                            asset_url,
                        );
                    }
                }
            }
            UpdateState::Downloading { .. } => {
                ui.spinner();
                ui.weak(t!("update.downloading").into_owned());
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------
    // 描画
    // ------------------------------------------------------------------

    fn show_top_bar(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let palette = self.palette();
        egui::Panel::top("ume_top_bar").frame(self.toolbar_frame()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Ume");
                ui.add_space(8.0);

                let name = self.document.display_name();
                if self.document.dirty {
                    ui.colored_label(palette.accent, format!("{name} ●"));
                } else {
                    ui.label(name);
                }

                ui.add_space(16.0);
                let old_mode = self.view_mode;
                for mode in [ViewMode::Edit, ViewMode::Split, ViewMode::Preview] {
                    ui.selectable_value(&mut self.view_mode, mode, mode.label());
                }
                if self.view_mode != old_mode {
                    log::info!("表示モードを切り替えました: {}", self.view_mode.action_id());
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button("◐")
                        .on_hover_text(t!(actions::find("theme_toggle").label_key))
                        .clicked()
                    {
                        self.toggle_theme(&ui.ctx().clone());
                    }
                    if ui
                        .button("あ/A")
                        .on_hover_text(t!(actions::find("language_toggle").label_key))
                        .clicked()
                    {
                        self.toggle_language();
                    }
                    self.show_update_widget(ui);
                    // right_to_left レイアウトのため、視覚上は 新規・開く・保存 の順に並ぶ。
                    for id in ["save", "open", "new"] {
                        let meta = actions::find(id);
                        if ui.button(t!(meta.label_key).into_owned()).clicked() {
                            self.run_action(id, frame);
                        }
                    }
                });
            });
        });
    }

    fn show_status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("ume_status_bar").frame(self.toolbar_frame()).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let s = stats::compute_stats(&self.document.text);
                ui.label(
                    t!("status.chars_lines", chars = s.char_count, lines = s.line_count)
                        .into_owned(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(t!("status.encoding").into_owned());
                });
            });
        });
    }

    fn show_editor_pane(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        let response = editor::show(ui, &mut self.document.text, &mut self.highlight_cache, palette);
        if response.changed() {
            self.document.mark_dirty();
        }
    }

    fn show_preview_pane(&mut self, ui: &mut egui::Ui) {
        preview::show(ui, &mut self.commonmark_cache, &self.document.text);
    }
}

impl eframe::App for UmeApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        self.handle_dropped_files(&ctx, frame);
        self.handle_shortcuts(&ctx, frame);
        self.process_update_events(&ctx, frame);
        self.handle_close_request(&ctx, frame);

        self.show_top_bar(ui, frame);
        self.show_status_bar(ui);

        match self.view_mode {
            ViewMode::Edit => {
                egui::CentralPanel::default().frame(self.panel_frame()).show(ui, |ui| {
                    self.show_editor_pane(ui);
                });
            }
            ViewMode::Preview => {
                egui::CentralPanel::default().frame(self.panel_frame()).show(ui, |ui| {
                    self.show_preview_pane(ui);
                });
            }
            ViewMode::Split => {
                let default_width = ui.available_width() * 0.5;
                egui::Panel::left("ume_editor_panel")
                    .resizable(true)
                    .default_size(default_width)
                    .min_size(240.0)
                    .frame(self.panel_frame())
                    .show(ui, |ui| {
                        self.show_editor_pane(ui);
                    });
                egui::CentralPanel::default().frame(self.panel_frame()).show(ui, |ui| {
                    self.show_preview_pane(ui);
                });
            }
        }

        self.update_window_title(&ctx);
    }

    fn on_exit(&mut self) {
        log::info!("Ume を終了します");
    }
}
