use anyhow::{anyhow, Result};

pub const SERVICE: &str = "com.liuli.local-deploy-panel";

pub fn save_credential(server_id: &str, secret: &str) -> Result<()> {
    let entry = keyring::Entry::new(SERVICE, server_id).map_err(|e| anyhow!(e.to_string()))?;
    entry.set_password(secret).map_err(|e| anyhow!(e.to_string()))?;
    Ok(())
}

pub fn get_credential(server_id: &str) -> Result<Option<String>> {
    let entry = keyring::Entry::new(SERVICE, server_id).map_err(|e| anyhow!(e.to_string()))?;
    match entry.get_password() {
        Ok(s) => Ok(Some(s)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(anyhow!(e.to_string())),
    }
}

pub fn delete_credential(server_id: &str) -> Result<()> {
    let entry = keyring::Entry::new(SERVICE, server_id).map_err(|e| anyhow!(e.to_string()))?;
    match entry.delete_credential() {
        Ok(_) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(anyhow!(e.to_string())),
    }
}

#[allow(dead_code)] // 保留：用于后续日志脱敏
pub fn redact(text: &str) -> String {
    let mut out = text.to_string();
    for pat in ["password", "token", "secret", "PRIVATE KEY"] {
        let re = regex::Regex::new(&format!(r"(?i)({pat}[^
=:]*[:=]\s*)([^\s
]+)")).ok();
        if let Some(re) = re { out = re.replace_all(&out, "$1***").to_string(); }
    }
    out
}

pub fn validate_remote_dir(dir: &str) -> Result<()> {
    let d = dir.trim();
    if !d.starts_with('/') { return Err(anyhow!("LDP-0403: 远端目录必须以 / 开头")); }
    let forbidden = ["/", "/etc", "/usr", "/bin", "/sbin", "/var", "/System", "/Library", "/boot", "/dev", "/proc"];
    if forbidden.iter().any(|f| d == *f) { return Err(anyhow!("LDP-0403: 禁止部署到系统目录")); }
    if d.contains("..") { return Err(anyhow!("LDP-0403: 目录不允许包含 ..")); }
    if !d.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-')) {
        return Err(anyhow!("LDP-0403: 远端目录仅支持字母、数字和 / . _ -"));
    }
    Ok(())
}
