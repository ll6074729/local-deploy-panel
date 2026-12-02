use serde::Serialize;
use serde_json::Value;
#[cfg(target_os = "windows")]
use std::os::windows::process::CreationFlagsExt;

/// GitHub Releases 更新检查：不发自己的服务，直接用 GitHub 官方 API。
const RELEASE_API: &str = "https://api.github.com/repos/ll6074729/local-deploy-panel/releases/latest";
const RELEASE_PAGE: &str = "https://github.com/ll6074729/local-deploy-panel/releases/latest";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub has_update: bool,
    pub release_url: String,
    pub notes: Option<String>,
    pub published_at: Option<String>,
    /// 与当前平台匹配的安装包下载地址（mac: dmg / windows: setup.exe）
    pub asset_url: Option<String>,
    pub asset_name: Option<String>,
}

/// 按当前平台挑选安装包资源
fn pick_asset(json: &Value) -> Option<(String, String)> {
    let assets = json.get("assets")?.as_array()?;
    #[cfg(target_os = "macos")]
    let matcher: fn(&str) -> bool = |n: &str| n.contains("aarch64") && n.ends_with(".dmg");
    #[cfg(target_os = "windows")]
    let matcher: fn(&str) -> bool = |n: &str| n.contains("x64-setup") && n.ends_with(".exe");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let matcher: fn(&str) -> bool = |_n: &str| false;
    for a in assets {
        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let url = a.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("");
        if matcher(name) && !url.is_empty() {
            return Some((url.to_string(), name.to_string()));
        }
    }
    None
}

fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let mut it = v.split('.');
    let major = it.next()?.split('-').next()?.trim().parse().ok()?;
    let minor = it.next().unwrap_or("0").split('-').next()?.trim().parse().unwrap_or(0);
    let patch = it.next().unwrap_or("0").split('-').next()?.trim().parse().unwrap_or(0);
    Some((major, minor, patch))
}

fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

#[tauri::command]
pub async fn check_update() -> Result<UpdateInfo, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let out = tokio::process::Command::new("curl")
        .args([
            "-sL",
            "--max-time", "10",
            "-H", "Accept: application/vnd.github+json",
            "-H", "User-Agent: local-deploy-panel",
            RELEASE_API,
        ])
        .output()
        .await
        .map_err(|e| format!("网络请求失败: {e}"))?;
    let body = String::from_utf8_lossy(&out.stdout).to_string();
    let json: serde_json::Value =
        serde_json::from_str(&body).map_err(|_| "GitHub 返回内容无法解析".to_string())?;

    // 404（还没有发布过版本）等情况：返回"暂无版本信息"
    if json.get("tag_name").is_none() {
        let msg = json.get("message").and_then(|v| v.as_str()).unwrap_or("暂无发布版本");
        return Ok(UpdateInfo {
            current_version,
            latest_version: None,
            has_update: false,
            release_url: RELEASE_PAGE.into(),
            notes: Some(msg.into()),
            published_at: None,
            asset_url: None,
            asset_name: None,
        });
    }

    let tag = json["tag_name"].as_str().unwrap_or("");
    let latest_version = tag.trim_start_matches(['v', 'V']).to_string();
    let has_update = is_newer(tag, &current_version);
    let notes = json["body"].as_str().map(|s| s.chars().take(800).collect::<String>());
    let asset = pick_asset(&json);
    Ok(UpdateInfo {
        current_version,
        latest_version: Some(latest_version),
        has_update,
        release_url: RELEASE_PAGE.into(),
        notes,
        published_at: json["published_at"].as_str().map(|s| s.to_string()),
        asset_url: asset.as_ref().map(|a| a.0.clone()),
        asset_name: asset.as_ref().map(|a| a.1.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("0.1.1", "v0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(is_newer("1.0.0-beta", "0.9.9"));
    }
}

/// 应用内自更新：下载安装包并完成替换。
///
/// - macOS：挂载 DMG → 用新 .app 替换当前安装的 .app → 清除隔离 → detach（前端随后重启应用）
/// - Windows：下载 setup.exe → 解除 Zone 拦截 → 静默安装（/S）→ 退出应用让安装器接管
#[tauri::command]
#[cfg_attr(target_os = "macos", allow(unused_variables))]
pub async fn install_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::state::AppState>,
    asset_url: String,
    asset_name: String,
) -> Result<String, String> {
    if !asset_url.starts_with("https://") {
        return Err("非法的下载地址".into());
    }
    let dir = state.caches_dir().join("update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file_path = dir.join(&asset_name);

    // 1. 下载
    let out = tokio::process::Command::new("curl")
        .args(["-sL", "--max-time", "600", "--fail", "-o"])
        .arg(file_path.to_string_lossy().to_string())
        .arg(&asset_url)
        .output()
        .await
        .map_err(|e| format!("下载失败: {e}"))?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&file_path);
        return Err(format!("下载失败: {}", String::from_utf8_lossy(&out.stderr)));
    }

    #[cfg(target_os = "macos")]
    {
        // 当前安装的 .app 位置（从运行中的可执行文件推断）
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // …/Local Deploy Panel.app/Contents/MacOS/local-deploy-panel
        let bundle = exe
            .ancestors()
            .nth(2)
            .filter(|p| p.extension().map(|e| e == "app").unwrap_or(false))
            .ok_or_else(|| "仅支持已安装的 App（开发模式请手动更新）".to_string())?
            .to_path_buf();

        // 2. 挂载 DMG
        let mount = tokio::process::Command::new("hdiutil")
            .args(["attach", "-nobrowse", "-readonly", "-quiet"])
            .arg(file_path.to_string_lossy().to_string())
            .output()
            .await
            .map_err(|e| format!("挂载安装包失败: {e}"))?;
        if !mount.status.success() {
            return Err(format!("挂载安装包失败: {}", String::from_utf8_lossy(&mount.stderr)));
        }

        // 3. 找到挂载点里的 .app（取 /Volumes/ 下含 .app 的目录）
        let mut result: Result<String, String> = Ok("已更新，准备重启".into());
        let mut detached = false;
        let volumes = std::fs::read_dir("/Volumes").map_err(|e| e.to_string())?;
        for v in volumes.flatten() {
            let vol = v.path();
            if !vol.to_string_lossy().starts_with("/Volumes/") || vol.file_name().map(|n| n == "Macintosh HD").unwrap_or(false) {
                continue;
            }
            // 找 .app（只找新挂载卷的顶层）
            if let Ok(rd) = std::fs::read_dir(&vol) {
                let mut found: Option<std::path::PathBuf> = None;
                for e in rd.flatten() {
                    if e.path().extension().map(|x| x == "app").unwrap_or(false) { found = Some(e.path()); break; }
                }
                if let Some(new_app) = found {
                    // 4. 替换
                    let replace = tokio::process::Command::new("sh")
                        .arg("-c")
                        .arg(format!(
                            "rm -rf '{}' && cp -R '{}' '{}' && xattr -cr '{}'",
                            bundle.to_string_lossy(),
                            new_app.to_string_lossy(),
                            bundle.to_string_lossy(),
                            bundle.to_string_lossy(),
                        ))
                        .output()
                        .await;
                    match replace {
                        Ok(r) if r.status.success() => {}
                        Ok(r) => { result = Err(format!("替换失败: {}", String::from_utf8_lossy(&r.stderr))); }
                        Err(e) => { result = Err(format!("替换失败: {e}")); }
                    }
                    detached = true;
                    break;
                }
            }
            // 无论是否找到都卸载这个卷
            let _ = tokio::process::Command::new("hdiutil")
                .args(["detach", "-quiet"])
                .arg(vol.to_string_lossy().to_string())
                .output()
                .await;
        }
        if !detached {
            let _ = tokio::process::Command::new("hdiutil")
                .args(["detach", "-quiet"])
                .arg(file_path.with_extension("").to_string_lossy().to_string())
                .output()
                .await;
            let _ = tokio::process::Command::new("hdiutil")
                .args(["detach", "-quiet"])
                .arg(format!("/Volumes/{}", asset_name.trim_end_matches(".dmg")))
                .output()
                .await;
        }
        let _ = std::fs::remove_file(&file_path);
        if let Err(e) = result { return Err(e); }
        Ok("已更新完成".into())
    }

    #[cfg(target_os = "windows")]
    {
        // 解除 Zone.Identifier 拦截
        let _ = tokio::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", "Unblock-File", "-Path"])
            .arg(file_path.to_string_lossy().to_string())
            .creation_flags(0x08000000)
            .output()
            .await;
        // 静默安装并退出应用
        tokio::process::Command::new("cmd")
            .args(["/C", "start", "", "/D"])
            .arg(file_path.parent().unwrap().to_string_lossy().to_string())
            .arg(file_path.file_name().unwrap().to_string_lossy().to_string())
            .arg("/S")
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|e| format!("启动安装器失败: {e}"))?;
        // 退出应用，让安装器替换文件
        app.exit(0);
        Ok("已启动安装".into())
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err("该平台暂不支持应用内更新".into())
    }
}

/// 下载完成后重启应用（macOS 用）
#[tauri::command]
pub fn restart_app(app: tauri::AppHandle) {
    app.restart();
}
