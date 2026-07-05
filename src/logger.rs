//! `./logs/ume_YYYYMMDD.log` への `WriteLogger` 初期化。
//!
//! フォーマット: `HH:MM:SS.mmm [LEVEL] メッセージ`（ローカル時刻・日本語メッセージ）。
//! ホームディレクトリや %APPDATA% には一切書き込まない
//! （出力先は実行時カレントディレクトリ配下の `./logs/` のみ）。

use simplelog::{ConfigBuilder, LevelFilter, LevelPadding, WriteLogger};
use std::fs::OpenOptions;
use std::path::PathBuf;

/// ロガーを初期化する。
///
/// 失敗してもアプリの起動は継続する（ログは動作確認用の補助機能のため、
/// ログ初期化の失敗自体でアプリを落とすべきではない）。
pub fn init() {
    if let Err(e) = try_init() {
        eprintln!("ログ初期化に失敗しました: {e}");
    }
}

fn try_init() -> Result<(), Box<dyn std::error::Error>> {
    let log_dir = PathBuf::from("./logs");
    std::fs::create_dir_all(&log_dir)?;

    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let date_format = time::macros::format_description!("[year][month][day]");
    let date_str = now.format(&date_format)?;
    let log_path = log_dir.join(format!("ume_{date_str}.log"));

    let time_format = time::macros::format_description!("[hour]:[minute]:[second].[subsecond digits:3]");
    let mut builder = ConfigBuilder::new();
    builder.set_time_format_custom(time_format);
    let local_offset_ok = builder.set_time_offset_to_local().is_ok();
    builder
        .set_target_level(LevelFilter::Off)
        .set_thread_level(LevelFilter::Off)
        .set_location_level(LevelFilter::Off)
        .set_level_padding(LevelPadding::Off)
        // eframe/wgpu/winit 等サードパーティ crate の大量のデバッグログを除外し、
        // 動作確認に必要な自アプリ（ume）のログだけを残す。
        .add_filter_allow_str("ume");
    let config = builder.build();

    let file = OpenOptions::new().create(true).append(true).open(&log_path)?;
    WriteLogger::init(LevelFilter::Debug, config, file)?;

    log::info!("ログファイルを開始しました: {}", log_path.display());
    if !local_offset_ok {
        log::warn!("ローカル時刻の取得に失敗したため、ログの時刻は UTC で記録されます");
    }

    Ok(())
}
