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
