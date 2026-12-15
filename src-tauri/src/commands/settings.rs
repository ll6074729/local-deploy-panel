use crate::{models::Settings, security, state::AppState};
use rusqlite::params;
use serde::Serialize;
use tauri::State;

fn read_settings(state: &State<'_, AppState>) -> Result<Settings, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut s = Settings::default();
    let mut stmt = db.prepare("SELECT key, value FROM setting").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(|e| e.to_string())?;
    for row in rows.flatten() {
        match row.0.as_str() {
            "keep_releases" => s.keep_releases = row.1.parse().unwrap_or(s.keep_releases),
            "log_keep_days" => s.log_keep_days = row.1.parse().unwrap_or(s.log_keep_days),
            "disk_threshold_gb" => s.disk_threshold_gb = row.1.parse().unwrap_or(s.disk_threshold_gb),
            "release_dir" => s.release_dir = row.1,
            "auto_cleanup" => s.auto_cleanup = row.1 == "true",
            _ => {}
        }
    }
    if s.release_dir.is_empty() { s.release_dir = state.releases_dir().to_string_lossy().to_string(); }
    Ok(s)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> { read_settings(&state) }

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, mut settings: Settings) -> Result<Settings, String> {
    if settings.keep_releases < 1 { settings.keep_releases = 1; }
    if settings.keep_releases > 50 { settings.keep_releases = 50; }
    if settings.log_keep_days < 1 { settings.log_keep_days = 1; }
    if settings.disk_threshold_gb < 1 { settings.disk_threshold_gb = 1; }
    if settings.release_dir.trim().is_empty() { settings.release_dir = state.releases_dir().to_string_lossy().to_string(); }
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let pairs = vec![
        ("keep_releases", settings.keep_releases.to_string()),
        ("log_keep_days", settings.log_keep_days.to_string()),
        ("disk_threshold_gb", settings.disk_threshold_gb.to_string()),
        ("release_dir", settings.release_dir.clone()),
        ("auto_cleanup", settings.auto_cleanup.to_string()),
    ];
    for (k, v) in pairs {
        db.execute("INSERT INTO setting(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![k, v]).map_err(|e| e.to_string())?;
    }
    drop(db);
    read_settings(&state)
}

#[tauri::command]
pub fn get_diagnostics(state: State<'_, AppState>) -> Result<String, String> {
    let settings = read_settings(&state)?;
    let ver = env!("CARGO_PKG_VERSION");
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let mut out = format!("LDP v{ver}\nOS: {os} {arch}\nApp dir: {}\nDB: {}\nReleases: {}\nLogs: {}\nKeep releases: {}\nLog keep days: {}\nDisk threshold: {} GB\nAuto cleanup: {}\n",
        state.app_dir.display(), state.db_path().display(), settings.release_dir, state.logs_dir().display(), settings.keep_releases, settings.log_keep_days, settings.disk_threshold_gb, settings.auto_cleanup);
    for tool in ["node", "npm", "pnpm", "java", "mvn", "php", "composer", "ssh", "scp", "tar"] {
        let v = std::process::Command::new(tool).arg("--version").output().ok()
            .and_then(|o| String::from_utf8(o.stdout).ok().or_else(|| String::from_utf8(o.stderr).ok()))
            .map(|s| s.lines().next().unwrap_or("").trim().to_string())
            .unwrap_or_else(|| "not found".into());
        out.push_str(&format!("{tool}: {v}\n"));
    }
    Ok(out)
}

/// 数据占用统计（数据目录 + 版本库 + 日志 + 缓存）
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataInfo {
    app_dir: String,
    db_bytes: u64,
    releases_bytes: u64,
    logs_bytes: u64,
    caches_bytes: u64,
}

fn dir_size(path: &std::path::Path) -> u64 {
    let mut total = 0u64;
    if let Ok(rd) = std::fs::read_dir(path) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() { total += dir_size(&p); }
            else if let Ok(m) = e.metadata() { total += m.len(); }
        }
    }
    total
}

#[tauri::command]
pub fn get_data_info(state: State<'_, AppState>) -> Result<DataInfo, String> {
    let db_bytes = std::fs::metadata(state.db_path()).map(|m| m.len()).unwrap_or(0);
    Ok(DataInfo {
        app_dir: state.app_dir.to_string_lossy().to_string(),
        db_bytes,
        releases_bytes: dir_size(&state.releases_dir()),
        logs_bytes: dir_size(&state.logs_dir()),
        caches_bytes: dir_size(&state.caches_dir()),
    })
}

/// 清除全部本机数据（仅用户在设置页明确点击后调用）：
/// 清空数据库、本地版本库、运行日志、缓存与钥匙串凭据；数据目录本身保留。
#[tauri::command]
pub fn clear_all_data(state: State<'_, AppState>) -> Result<(), String> {
    // 1. 钥匙串里的所有服务器凭据
    let server_ids: Vec<String> = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let mut stmt = db.prepare("SELECT id FROM server").map_err(|e| e.to_string())?;
        let ids = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.flatten().collect();
        drop(stmt);
        ids
    };
    for id in server_ids { let _ = security::delete_credential(&id); }

    // 2. 数据库内容（含子项目表，否则清完仍残留子项目与目标关联）
    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        for table in ["deploy_run", "release", "target", "sub_project", "project", "server", "setting"] {
            db.execute(&format!("DELETE FROM {table}"), []).map_err(|e| e.to_string())?;
        }
        let _ = db.execute("VACUUM", []);
    }

    // 3. 版本库 / 日志 / 缓存文件（保留目录本身）
    for dir in [state.releases_dir(), state.logs_dir(), state.caches_dir()] {
        clear_dir_contents(&dir);
    }
    Ok(())
}

/// 清空目录内容但保留目录本身。日志是文件、版本库是子目录，
/// 统一按类型删除（`remove_dir_all` 对文件会报 NotADirectory，导致日志残留）。
fn clear_dir_contents(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let path = e.path();
        let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
    }
}

/// 平台信息：界面上的系统 / 架构 / 数据目录全部来自这里，不再写死 macOS 路径。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    /// std 常量：macos / windows / linux
    os: String,
    /// 架构：aarch64 / x86_64 ...
    arch: String,
    app_dir: String,
}

#[tauri::command]
pub fn get_platform_info(state: State<'_, AppState>) -> Result<PlatformInfo, String> {
    Ok(PlatformInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        app_dir: state.app_dir.to_string_lossy().to_string(),
    })
}
