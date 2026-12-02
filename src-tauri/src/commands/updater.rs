use serde::Serialize;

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
        });
    }

    let tag = json["tag_name"].as_str().unwrap_or("");
    let latest_version = tag.trim_start_matches(['v', 'V']).to_string();
    let has_update = is_newer(tag, &current_version);
    let notes = json["body"].as_str().map(|s| s.chars().take(800).collect::<String>());
    Ok(UpdateInfo {
        current_version,
        latest_version: Some(latest_version),
        has_update,
        release_url: RELEASE_PAGE.into(),
        notes,
        published_at: json["published_at"].as_str().map(|s| s.to_string()),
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
