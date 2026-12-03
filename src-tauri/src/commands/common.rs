use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn pick_directory(app: AppHandle) -> Result<Option<String>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.dialog().file().pick_folder(move |p| {
        let path = p.and_then(|fp| fp.into_path().ok()).map(|p| p.to_string_lossy().to_string());
        let _ = tx.send(path);
    });
    rx.recv().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reveal_path(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(format!("文件不存在或已被清理: {path}"));
    }
    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("open")
            .arg("-R")
            .arg(p)
            .spawn()
            .map_err(|e| format!("无法打开访达: {e}"))?
            .wait()
            .map_err(|e| e.to_string())?;
        if status.success() { Ok(()) } else { Err("在访达中显示失败".into()) }
    }
    #[cfg(target_os = "windows")]
    {
        let full = p.canonicalize().map(|c| c.to_string_lossy().to_string()).unwrap_or_else(|_| path.clone());
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{full}"))
            .spawn();
        // explorer 即使成功也可能返回非零码，这里不按退出码判定
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let dir = if p.is_dir() { p.to_path_buf() } else { p.parent().unwrap_or(p).to_path_buf() };
        let status = std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("无法打开文件管理器: {e}"))?
            .wait()
            .map_err(|e| e.to_string())?;
        if status.success() { Ok(()) } else { Err("打开文件管理器失败".into()) }
    }
}

/// 用系统默认浏览器打开外部链接（macOS: open）。
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("仅允许打开 http/https 链接".into());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("无法打开链接: {e}"))?
            .wait()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .map_err(|e| format!("无法打开链接: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("无法打开链接: {e}"))?;
    }
    Ok(())
}

use rusqlite::Connection;

/// 查询一列字符串 id（级联删除等场景反复出现的模式）
pub fn query_id_column(db: &Connection, sql: &str, params: &[&dyn rusqlite::ToSql]) -> Vec<String> {
    let Ok(mut stmt) = db.prepare(sql) else { return vec![] };
    let Ok(rows) = stmt.query_map(rusqlite::params_from_iter(params.iter()), |r| r.get::<_, String>(0)) else { return vec![] };
    rows.flatten().collect()
}

/// 级联删除目标：清理其本地版本包文件、部署日志、运行记录与 release 行。
/// 这是 delete_target / delete_sub_project / delete_project / sync 对齐的唯一实现。
pub fn cascade_delete_targets(db: &Connection, target_ids: &[String]) {
    for tid in target_ids {
        let files = query_id_column(db, "SELECT artifact_path FROM release WHERE target_id=?1", &[tid]);
        for f in files { let _ = std::fs::remove_file(&f); }
        let logs = query_id_column(db, "SELECT log_path FROM deploy_run WHERE target_id=?1", &[tid]);
        for f in logs { let _ = std::fs::remove_file(&f); }
        let _ = db.execute("DELETE FROM deploy_run WHERE target_id=?1", rusqlite::params![tid]);
        let _ = db.execute("DELETE FROM release WHERE target_id=?1", rusqlite::params![tid]);
        let _ = db.execute("DELETE FROM target WHERE id=?1", rusqlite::params![tid]);
    }
}

/// 浏览目录结构（供产物路径选择器）：返回子目录与文件，node_modules/.git 等忽略。
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub kind: String, // dir | file
}

#[tauri::command]
pub fn list_dirs(path: String) -> Result<Vec<DirEntry>, String> {
    use std::path::Path;
    let p = Path::new(&path);
    if !p.is_dir() {
        return Err(format!("目录不存在: {path}"));
    }
    let ignore = |n: &str| {
        n.starts_with('.')
            || ["node_modules", "vendor", "__pycache__", ".ldp_backup", ".ldp_tmp"].contains(&n)
    };
    let mut dirs: Vec<DirEntry> = Vec::new();
    let mut files: Vec<DirEntry> = Vec::new();
    let rd = std::fs::read_dir(p).map_err(|e| format!("读取目录失败: {e}"))?;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if ignore(&name) { continue; }
        let full = e.path();
        let kind = if full.is_dir() { "dir" } else { "file" };
        let entry = DirEntry { name: name.clone(), path: full.to_string_lossy().to_string(), kind: kind.into() };
        if kind == "dir" { dirs.push(entry); } else { files.push(entry); }
    }
    dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    dirs.extend(files);
    Ok(dirs)
}
