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
    let target = if p.is_file() { p.parent().unwrap_or(p).join(p.file_name().unwrap_or_default()) } else { p.to_path_buf() };
    let status = std::process::Command::new("open")
        .arg("-R")
        .arg(&target)
        .spawn()
        .map_err(|e| format!("无法打开访达: {e}"))?
        .wait()
        .map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err("在访达中显示失败".into()) }
}

/// 用系统默认浏览器打开外部链接（macOS: open）。
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("仅允许打开 http/https 链接".into());
    }
    std::process::Command::new("open")
        .arg(&url)
        .spawn()
        .map_err(|e| format!("无法打开链接: {e}"))?
        .wait()
        .map_err(|e| e.to_string())?;
    Ok(())
}
