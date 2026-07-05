//! 自動アップデート。
//!
//! 起動時に GitHub Releases の最新版をバックグラウンドで確認し、新版があれば
//! UI から 1 クリックで自己置換更新できるようにする。
//!
//! - バージョン比較・アセット名構築は純関数（テスト対象）。
//! - ネットワークを伴う関数は自動テストの対象外（実 API を叩くテストは書かない）。
//! - 確認の失敗はログのみ（UI には出さない）。更新実行の失敗は呼び出し側が
//!   ダイアログで通知する。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// ダウンロード先の一時ディレクトリ（実行時カレント配下）。
pub const UPDATE_TMP_DIR: &str = "./update_tmp";

/// GitHub API のタイムアウト（更新確認用）。
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);
/// アセットダウンロードのタイムアウト。
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);
/// ダウンロードサイズの上限（安全弁）。
const DOWNLOAD_LIMIT: u64 = 200 * 1024 * 1024;

/// 更新確認・更新実行の状態。UI は毎フレームこれを軽量に参照する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateState {
    /// 何もしていない。
    Idle,
    /// バックグラウンドで確認中。
    Checking,
    /// 最新版を使用中（または対応アセットが無く更新不能）。
    UpToDate,
    /// 新版あり。`asset_url` はこの実行環境向けアセットのダウンロード URL。
    Available { version: String, asset_url: String },
    /// ダウンロード・自己置換の実行中。
    Downloading { version: String },
    /// 自己置換が完了し、再起動待ち。
    Installed { version: String },
    /// 失敗（メッセージは日本語ログ用。UI 表示は呼び出し側の判断）。
    Failed(String),
}

/// スレッド間で共有する更新状態。
pub type SharedUpdateState = Arc<Mutex<UpdateState>>;

/// 共有状態を作る。
pub fn new_shared_state() -> SharedUpdateState {
    Arc::new(Mutex::new(UpdateState::Idle))
}

// ============================================================================
// 純ロジック（テスト対象）
// ============================================================================

/// `"v1.2.3"` / `"1.2.3"` を `(1, 2, 3)` にパースする（純関数）。
///
/// 3 要素ちょうどの数字列のみ受け付け、それ以外（プレリリース表記等）は `None`。
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let s = s.trim();
    let s = s.strip_prefix('v').unwrap_or(s);
    let mut parts = s.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// リモートのバージョンが現行より新しいか（純関数）。
///
/// どちらかがパースできない場合は「新しくない」と判定する（誤更新を防ぐ）。
pub fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_version(remote), parse_version(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

/// 実行環境（OS・アーキテクチャ）に対応するリリースアセット名を構築する（純関数）。
///
/// リリースワークフローのアセット命名規約（`ume-<os>-<arch>[.exe]`）と一致させる。
pub fn asset_name(os: &str, arch: &str) -> Option<String> {
    let (os_part, suffix) = match os {
        "windows" => ("windows", ".exe"),
        "linux" => ("linux", ""),
        "macos" => ("macos", ""),
        _ => return None,
    };
    let arch_part = match arch {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        _ => return None,
    };
    Some(format!("ume-{os_part}-{arch_part}{suffix}"))
}

/// GitHub Releases API のレスポンス JSON から (タグ, この環境向けアセット URL) を
/// 取り出す（純関数）。アセットが見つからなければ URL は `None`。
pub fn extract_release_info(json: &serde_json::Value, wanted_asset: &str) -> Option<(String, Option<String>)> {
    let tag = json.get("tag_name")?.as_str()?.to_string();
    let asset_url = json
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|assets| {
            assets.iter().find_map(|asset| {
                let name = asset.get("name")?.as_str()?;
                if name == wanted_asset {
                    Some(asset.get("browser_download_url")?.as_str()?.to_string())
                } else {
                    None
                }
            })
        });
    Some((tag, asset_url))
}

// ============================================================================
// ネットワーク・自己置換（テスト対象外）
// ============================================================================

/// User-Agent 文字列（GitHub API では必須。無いと 403 になる）。
fn user_agent() -> String {
    format!("ume/{}", crate::VERSION)
}

/// タイムアウト付きの HTTP エージェントを作る。
fn http_agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into()
}

/// バックグラウンドで最新リリースを確認し、結果を共有状態へ格納する。
///
/// 失敗はログに warn を出すのみで UI には通知しない（設計どおり）。
pub fn spawn_check(state: SharedUpdateState, egui_ctx: egui::Context) {
    store(&state, UpdateState::Checking);
    log::info!("更新確認を開始します（リポジトリ: {}）", crate::GITHUB_REPO);

    std::thread::spawn(move || {
        let next = match check_latest_release() {
            Ok(Some((version, asset_url))) => {
                log::info!("新しいバージョンが見つかりました: {version}");
                UpdateState::Available { version, asset_url }
            }
            Ok(None) => {
                log::info!("お使いのバージョンは最新です（v{}）", crate::VERSION);
                UpdateState::UpToDate
            }
            Err(e) => {
                log::warn!("更新確認に失敗しました（オフライン等の可能性）: {e}");
                UpdateState::Failed(e)
            }
        };
        store(&state, next);
        egui_ctx.request_repaint();
    });
}

/// 最新リリースを確認する。新版があれば `(バージョン, アセット URL)` を返す。
fn check_latest_release() -> Result<Option<(String, String)>, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", crate::GITHUB_REPO);
    let mut response = http_agent(CHECK_TIMEOUT)
        .get(&url)
        .header("User-Agent", user_agent())
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("API リクエスト失敗: {e}"))?;
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("レスポンス読み取り失敗: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("JSON パース失敗: {e}"))?;

    let wanted = asset_name(std::env::consts::OS, std::env::consts::ARCH)
        .ok_or_else(|| format!("未対応の実行環境です: {}/{}", std::env::consts::OS, std::env::consts::ARCH))?;
    let (tag, asset_url) =
        extract_release_info(&json, &wanted).ok_or_else(|| "API レスポンスに tag_name がありません".to_string())?;

    if !is_newer_version(&tag, crate::VERSION) {
        return Ok(None);
    }
    match asset_url {
        Some(url) => Ok(Some((tag, url))),
        None => {
            // 新版はあるがこの環境向けアセットが無い。更新ボタンを出しても
            // 更新できないため、ログだけ出して「最新扱い」にする。
            log::warn!("新版 {tag} にこの環境向けアセット {wanted} がありません");
            Ok(None)
        }
    }
}

/// バックグラウンドでダウンロード → 自己置換を実行し、結果を共有状態へ格納する。
pub fn spawn_install(state: SharedUpdateState, egui_ctx: egui::Context, version: String, asset_url: String) {
    store(&state, UpdateState::Downloading { version: version.clone() });
    log::info!("更新のダウンロードを開始します: {asset_url}");

    std::thread::spawn(move || {
        let next = match download_and_replace(&asset_url) {
            Ok(()) => {
                log::info!("自己置換が完了しました（新バージョン: {version}）");
                UpdateState::Installed { version }
            }
            Err(e) => {
                log::error!("更新の実行に失敗しました: {e}");
                UpdateState::Failed(e)
            }
        };
        store(&state, next);
        egui_ctx.request_repaint();
    });
}

/// アセットを `./update_tmp/` へダウンロードし、自己置換して後片付けする。
fn download_and_replace(asset_url: &str) -> Result<(), String> {
    std::fs::create_dir_all(UPDATE_TMP_DIR)
        .map_err(|e| format!("一時ディレクトリの作成失敗: {e}"))?;
    let tmp_path = PathBuf::from(UPDATE_TMP_DIR).join("ume-update.bin");

    let mut response = http_agent(DOWNLOAD_TIMEOUT)
        .get(asset_url)
        .header("User-Agent", user_agent())
        .call()
        .map_err(|e| format!("ダウンロード失敗: {e}"))?;
    {
        let mut reader = response.body_mut().with_config().limit(DOWNLOAD_LIMIT).reader();
        let mut file =
            std::fs::File::create(&tmp_path).map_err(|e| format!("一時ファイルの作成失敗: {e}"))?;
        let bytes = std::io::copy(&mut reader, &mut file)
            .map_err(|e| format!("ダウンロード書き込み失敗: {e}"))?;
        log::info!("ダウンロード完了: {} バイト → {}", bytes, tmp_path.display());
    }

    self_replace::self_replace(&tmp_path).map_err(|e| format!("自己置換失敗: {e}"))?;

    // 後片付け（失敗しても致命的ではないのでログのみ）。
    if let Err(e) = std::fs::remove_file(&tmp_path) {
        log::warn!("一時ファイルの削除に失敗しました: {e}");
    }
    if let Err(e) = std::fs::remove_dir(UPDATE_TMP_DIR) {
        log::warn!("一時ディレクトリの削除に失敗しました: {e}");
    }
    Ok(())
}

/// 共有状態を更新する（ロック毒化時はログを出して無視）。
pub fn store(state: &SharedUpdateState, next: UpdateState) {
    match state.lock() {
        Ok(mut guard) => *guard = next,
        Err(e) => log::error!("更新状態のロックに失敗しました: {e}"),
    }
}

/// 現在の状態のスナップショットを取る。
pub fn snapshot(state: &SharedUpdateState) -> UpdateState {
    state.lock().map(|g| g.clone()).unwrap_or(UpdateState::Idle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_version_accepts_plain_and_v_prefixed() {
        assert_eq!(parse_version("1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("v0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_version(" v10.20.30 "), Some((10, 20, 30)));
    }

    #[test]
    fn parse_version_rejects_invalid_forms() {
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("1.2"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert_eq!(parse_version("1.2.x"), None);
        assert_eq!(parse_version("v1.2.3-beta"), None);
    }

    #[test]
    fn is_newer_version_compares_numerically() {
        assert!(is_newer_version("v0.3.0", "0.2.0"));
        assert!(is_newer_version("1.0.0", "0.99.99"));
        assert!(is_newer_version("0.2.10", "0.2.9"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("v0.1.9", "0.2.0"));
    }

    #[test]
    fn is_newer_version_is_false_when_unparsable() {
        assert!(!is_newer_version("garbage", "0.2.0"));
        assert!(!is_newer_version("v0.3.0", "garbage"));
    }

    #[test]
    fn asset_name_matches_release_naming_convention() {
        assert_eq!(asset_name("windows", "x86_64").as_deref(), Some("ume-windows-x86_64.exe"));
        assert_eq!(asset_name("linux", "x86_64").as_deref(), Some("ume-linux-x86_64"));
        assert_eq!(asset_name("macos", "aarch64").as_deref(), Some("ume-macos-aarch64"));
        assert_eq!(asset_name("macos", "x86_64").as_deref(), Some("ume-macos-x86_64"));
    }

    #[test]
    fn asset_name_rejects_unknown_platforms() {
        assert_eq!(asset_name("freebsd", "x86_64"), None);
        assert_eq!(asset_name("windows", "riscv64"), None);
    }

    #[test]
    fn extract_release_info_finds_matching_asset() {
        let json: serde_json::Value = serde_json::json!({
            "tag_name": "v0.3.0",
            "assets": [
                { "name": "ume-linux-x86_64", "browser_download_url": "https://example.com/linux" },
                { "name": "ume-windows-x86_64.exe", "browser_download_url": "https://example.com/win" }
            ]
        });
        let (tag, url) = extract_release_info(&json, "ume-windows-x86_64.exe").unwrap();
        assert_eq!(tag, "v0.3.0");
        assert_eq!(url.as_deref(), Some("https://example.com/win"));
    }

    #[test]
    fn extract_release_info_returns_none_url_when_asset_missing() {
        let json: serde_json::Value = serde_json::json!({
            "tag_name": "v0.3.0",
            "assets": []
        });
        let (tag, url) = extract_release_info(&json, "ume-macos-aarch64").unwrap();
        assert_eq!(tag, "v0.3.0");
        assert_eq!(url, None);
    }

    #[test]
    fn extract_release_info_without_tag_is_none() {
        let json: serde_json::Value = serde_json::json!({ "assets": [] });
        assert_eq!(extract_release_info(&json, "x"), None);
    }
}
