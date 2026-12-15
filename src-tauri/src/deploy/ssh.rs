use std::fs;
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::process::Command;
use crate::{models::Server, security, deploy::{Ctx, LdpEvent, emit}};

#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct TestResult { pub ok: bool, pub message: String, pub fingerprint: Option<String> }

/// Authentication material for one ssh/scp invocation.
///
/// Temporary files (askpass helper or pasted private key) live in a private
/// 0700 directory and are removed when this value is dropped, i.e. right after
/// the command finishes.
struct AuthContext {
    args: Vec<String>,
    envs: Vec<(String, String)>,
    temp_dir: Option<PathBuf>,
}

impl Drop for AuthContext {
    fn drop(&mut self) {
        if let Some(dir) = &self.temp_dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn make_temp_dir() -> Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("ldp-auth-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(dir)
}

fn write_private(dir: &Path, name: &str, content: &str) -> Result<PathBuf> {
    let path = dir.join(name);
    std::fs::write(&path, content)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(path)
}

fn expand_path(p: &str) -> String {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest).to_string_lossy().to_string();
        }
    }
    p.to_string()
}

fn is_key_content(s: &str) -> bool {
    let t = s.trim_start();
    t.starts_with("-----BEGIN") && t.contains("PRIVATE KEY")
}

/// sshpass replacement built on OpenSSH's own askpass mechanism.
/// macOS ships a modern OpenSSH that honours SSH_ASKPASS_REQUIRE=force, so no
/// third-party binary needs to be installed.
fn askpass(dir: &Path, password: &str) -> Result<PathBuf> {
    let pass_path = write_private(dir, "pass", &format!("{password}\n"))?;
    #[cfg(windows)]
    {
        // Windows OpenSSH 通过 cmd 脚本输出密码文件内容
        let script_path = dir.join("askpass.cmd");
        let pass_path_str = pass_path.to_string_lossy().replace('\\', "/");
        std::fs::write(&script_path, format!("@echo off\r\ntype \"{}\"\r\n", pass_path_str))?;
        Ok(script_path)
    }
    #[cfg(unix)]
    {
        let script_path = dir.join("askpass.sh");
        let escaped = pass_path.to_string_lossy().replace('\'', "'\\''");
        std::fs::write(&script_path, format!("#!/bin/sh\n/bin/cat '{escaped}'\n"))?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o700))?;
        Ok(script_path)
    }
}

impl AuthContext {
    fn for_server(server: &Server, scp: bool) -> Result<Self> {
        let mut args: Vec<String> = Vec::new();
        let mut envs: Vec<(String, String)> = Vec::new();
        let mut temp_dir: Option<PathBuf> = None;

        if server.auth_type == "password" {
            let password = security::get_credential(&server.id)
                .map_err(|e| anyhow!("读取系统钥匙串中的密码失败: {e}"))?
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| anyhow!("未找到该服务器的密码，请重新编辑服务器并填写密码后保存"))?;
            let dir = make_temp_dir()?;
            let script = askpass(&dir, &password)?;
            envs.push(("SSH_ASKPASS".into(), script.to_string_lossy().to_string()));
            envs.push(("SSH_ASKPASS_REQUIRE".into(), "force".into()));
            envs.push(("DISPLAY".into(), ":0".into()));
            args.extend([
                "-o".into(), "BatchMode=no".into(),
                "-o".into(), "PreferredAuthentications=password,keyboard-interactive".into(),
                "-o".into(), "PubkeyAuthentication=no".into(),
                "-o".into(), "NumberOfPasswordPrompts=1".into(),
            ]);
            temp_dir = Some(dir);
        } else {
            args.extend(["-o".into(), "BatchMode=yes".into()]);
            if let Ok(Some(cred)) = security::get_credential(&server.id) {
                let cred = cred.trim();
                if is_key_content(cred) {
                    let dir = make_temp_dir()?;
                    let key_path = write_private(&dir, "id_key", &format!("{cred}\n"))?;
                    args.push("-i".into());
                    args.push(key_path.to_string_lossy().to_string());
                    temp_dir = Some(dir);
                } else if !cred.is_empty() {
                    let expanded = expand_path(cred);
                    if Path::new(&expanded).exists() {
                        args.push("-i".into());
                        args.push(expanded);
                    }
                }
            }
        }

        // scp uses -P for the port, ssh uses -p; including -p in scp would be
        // parsed as "preserve times" and the port number as a source file.
        let port_flag = if scp { "-P" } else { "-p" };
        let mut all = vec![
            "-o".to_string(), "StrictHostKeyChecking=accept-new".to_string(),
            "-o".to_string(), "ConnectTimeout=8".to_string(),
            "-o".to_string(), "ServerAliveInterval=15".to_string(),
            "-o".to_string(), "ServerAliveCountMax=3".to_string(),
            port_flag.to_string(), server.port.to_string(),
        ];
        all.extend(args);

        Ok(Self { args: all, envs, temp_dir })
    }
}

fn ssh_target(server: &Server) -> String { format!("{}@{}", server.username, server.host) }

fn friendly_error(err: &str) -> String {
    let low = err.to_lowercase();
    if low.contains("permission denied") {
        "认证失败：用户名、密码或密钥不正确，或该用户没有 SSH 权限".into()
    } else if low.contains("connection refused") {
        "连接被拒绝：请确认 SSH 服务已启动、端口正确".into()
    } else if low.contains("timed out") || low.contains("timeout") {
        "连接超时：请确认主机地址、网络和防火墙".into()
    } else if low.contains("host key verification failed") {
        "主机密钥校验失败：服务器指纹发生变化".into()
    } else if low.contains("no route to host") {
        "无法到达主机：请检查地址与网络".into()
    } else if low.contains("could not resolve hostname") {
        "无法解析主机名：请检查地址拼写".into()
    } else {
        err.lines().last().unwrap_or("unknown").to_string()
    }
}

pub fn test_connection(server: &Server) -> TestResult {
    let auth = match AuthContext::for_server(server, false) {
        Ok(a) => a,
        Err(e) => return TestResult { ok: false, message: e.to_string(), fingerprint: None },
    };
    let mut cmd = std::process::Command::new("ssh");
    for a in &auth.args { cmd.arg(a); }
    for (k, v) in &auth.envs { cmd.env(k, v); }
    cmd.arg(ssh_target(server)).arg("echo __LDP_OK__");
    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    cmd.stdin(std::process::Stdio::null());
    match cmd.output() {
        Ok(o) => {
            let out = String::from_utf8_lossy(&o.stdout).to_string();
            let err = String::from_utf8_lossy(&o.stderr).to_string();
            if o.status.success() && out.contains("__LDP_OK__") {
                TestResult { ok: true, message: "连接成功".into(), fingerprint: successful_fingerprint(server, &err) }
            } else {
                TestResult { ok: false, message: format!("连接失败: {}", friendly_error(&err)), fingerprint: extract_fingerprint(&err) }
            }
        }
        Err(e) => TestResult { ok: false, message: format!("无法执行 ssh: {e}"), fingerprint: None }
    }
}

/// 连接成功时拿指纹：`accept-new` 首次连接不会往 stderr 打印指纹，
/// 所以失败于 stderr 时改为从 known_hosts 读回真实指纹。
fn successful_fingerprint(server: &Server, stderr: &str) -> Option<String> {
    extract_fingerprint(stderr).or_else(|| fingerprint_from_known_hosts(&server.host, server.port))
}

fn extract_fingerprint(s: &str) -> Option<String> {
    s.lines().find(|l| l.contains("SHA256:")).map(|l| l.trim().to_string())
}

/// known_hosts 里的查询键：非 22 端口用 `[host]:port` 形式。
fn known_hosts_target(host: &str, port: i64) -> String {
    if port == 22 { host.to_string() } else { format!("[{host}]:{port}") }
}

/// 从 `ssh-keygen -l -F <host>` 的输出里取出 `SHA256:` 指纹。
fn fingerprint_from_keygen_output(out: &str) -> Option<String> {
    for line in out.lines() {
        if let Some(tok) = line.split_whitespace().find(|t| t.starts_with("SHA256:")) {
            return Some(tok.to_string());
        }
    }
    None
}

/// 读取本机 known_hosts 中该主机的真实指纹（首次连接 accept-new 写入后即可取到）。
fn fingerprint_from_known_hosts(host: &str, port: i64) -> Option<String> {
    let known_hosts = dirs::home_dir()?.join(".ssh").join("known_hosts");
    if !known_hosts.exists() { return None; }
    let out = std::process::Command::new("ssh-keygen")
        .arg("-l")
        .arg("-F")
        .arg(known_hosts_target(host, port))
        .arg("-f")
        .arg(&known_hosts)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() { return None; }
    fingerprint_from_keygen_output(&String::from_utf8_lossy(&out.stdout))
}

async fn ssh_run(server: &Server, remote_cmd: &str) -> Result<(bool, String)> {
    let auth = AuthContext::for_server(server, false)?;
    let mut cmd = Command::new("ssh");
    for a in &auth.args { cmd.arg(a); }
    for (k, v) in &auth.envs { cmd.env(k, v); }
    cmd.arg(ssh_target(server)).arg(remote_cmd);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let out = cmd.output().await?;
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    if !err.trim().is_empty() { text.push_str("\n"); text.push_str(&err); }
    Ok((out.status.success(), text))
}

pub async fn precheck(ctx: &Ctx) -> Result<()> {
    let (ok, out) = ssh_run(&ctx.server, "echo __LDP_OK__ && uname -a").await?;
    if !ok || !out.contains("__LDP_OK__") { return Err(anyhow!("LDP-0301: SSH 连接失败: {}", friendly_error(&out))); }
    let dir = &ctx.target.remote_dir;
    let check = format!("test -d '{dir}' && test -w '{dir}' && echo __DIR_OK__ || echo __DIR_NO__");
    let (_ok2, out2) = ssh_run(&ctx.server, &check).await?;
    if out2.contains("__DIR_NO__") {
        // try create
        let mk = format!("mkdir -p '{dir}' && test -w '{dir}' && echo __DIR_OK__");
        let (_, out3) = ssh_run(&ctx.server, &mk).await?;
        if !out3.contains("__DIR_OK__") { return Err(anyhow!("LDP-0402: 远端目录不存在或不可写: {dir}")); }
        emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some(format!("已创建远端目录 {dir}")), ..Default::default() });
    }
    Ok(())
}

pub async fn upload_artifact(ctx: &Ctx, artifact: &Path) -> Result<String> {
    let dir = &ctx.target.remote_dir;
    let file_name = artifact.file_name().and_then(|s| s.to_str()).unwrap_or("artifact.tar.gz");
    // 直接上传到目标目录本身，不创建临时/版本子目录
    let remote_path = format!("{dir}/{file_name}");

    let auth = AuthContext::for_server(&ctx.server, true)?;
    let mut cmd = Command::new("scp");
    for a in &auth.args { cmd.arg(a); }
    for (k, v) in &auth.envs { cmd.env(k, v); }
    cmd.arg(artifact.to_string_lossy().to_string());
    cmd.arg(format!("{}:{}", ssh_target(&ctx.server), remote_path));
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let out = cmd.output().await?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("LDP-0303: 上传失败: {}", friendly_error(&err)));
    }
    emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some(format!("上传完成 -> {remote_path}")), ..Default::default() });
    Ok(remote_path)
}

/// 从远端下载版本包到本地临时目录（用于回滚线上备份的版本）。
pub async fn download_artifact(ctx: &Ctx, remote_path: &str, file_name: &str) -> Result<PathBuf> {
    let auth = AuthContext::for_server(&ctx.server, true)?;
    let local_dir = ctx.caches_dir.clone();
    fs::create_dir_all(&local_dir)?;
    let local_path = local_dir.join(file_name);
    let mut cmd = Command::new("scp");
    for a in &auth.args { cmd.arg(a); }
    for (k, v) in &auth.envs { cmd.env(k, v); }
    cmd.arg(format!("{}:{}", ssh_target(&ctx.server), remote_path));
    cmd.arg(local_path.to_string_lossy().to_string());
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let out = cmd.output().await?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let _ = fs::remove_file(&local_path);
        return Err(anyhow!("LDP-0304: 下载版本包失败: {}", friendly_error(&err)));
    }
    Ok(local_path)
}

/// 直接把产物解压到目标目录本身；线上备份模式保留版本包文件，否则删除。
/// 只清理本工具自己用过的临时目录，不动用户目录里任何业务子目录（如 releases/）。
pub async fn switch_remote(ctx: &Ctx, remote_archive: &str, _version: &str, keep_archive: bool) -> Result<()> {
    let dir = &ctx.target.remote_dir;
    let rm_archive: String = if keep_archive { String::new() } else { format!("rm -f '{remote_archive}'; ") };
    let cmd = format!(
        "set -e; tar -xzf '{remote_archive}' -C '{dir}'; {rm_archive}rm -rf '{dir}/.ldp_tmp' '{dir}/.ldp_backup'; echo __OK__"
    );
    let (ok, out) = ssh_run(&ctx.server, &cmd).await?;
    if !ok || !out.contains("__OK__") { return Err(anyhow!("LDP-0404: 切换失败: {out}")); }
    emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some(format!("已解压覆盖到 {dir}")), ..Default::default() });
    Ok(())
}

/// 线上备份模式：按保留数量清理线上目录中的旧版本包（YYYYMMDD-HHMMSS.tar.gz）。
pub async fn cleanup_remote_archives(ctx: &Ctx) -> Result<()> {
    let dir = &ctx.target.remote_dir;
    let keep = ctx.settings.keep_releases.max(1);
    let cmd = format!(
        "cd '{dir}' && ls -t *.tar.gz 2>/dev/null | tail -n +{} | while IFS= read -r f; do rm -f -- \"$f\"; done; echo __OK__",
        keep + 1
    );
    let (ok, _out) = ssh_run(&ctx.server, &cmd).await?;
    if !ok { return Err(anyhow!("LDP-0406: 清理线上旧版本包失败")); }
    Ok(())
}

pub async fn run_post_commands(ctx: &Ctx) -> Result<()> {
    for pc in &ctx.target.post_commands {
        if pc.cmd.trim().is_empty() { continue; }
        emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some(format!("$ {}", pc.cmd)), ..Default::default() });
        let (ok, out) = ssh_run(&ctx.server, &format!("cd '{}' && {}", ctx.target.remote_dir, pc.cmd)).await?;
        if !out.trim().is_empty() { emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some(out.lines().last().unwrap_or("").to_string()), ..Default::default() }); }
        if !ok && !pc.ignore_error { return Err(anyhow!("LDP-0405: 后置命令失败: {}", pc.cmd)); }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn askpass_is_private_and_prints_password() {
        let dir = make_temp_dir().unwrap();
        let p = askpass(&dir, "p@ss word").unwrap();
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        let out = std::process::Command::new("sh").arg(&p).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "p@ss word");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn key_content_detection() {
        assert!(is_key_content("-----BEGIN OPENSSH PRIVATE KEY-----\nabc"));
        assert!(!is_key_content("~/.ssh/id_ed25519"));
    }

    #[test]
    fn expand_home() {
        let home = dirs::home_dir().unwrap().to_string_lossy().to_string();
        assert!(expand_path("~/.ssh/id_ed25519").starts_with(&home));
    }

    #[test]
    fn known_hosts_lookup_key() {
        assert_eq!(known_hosts_target("10.0.0.8", 22), "10.0.0.8");
        assert_eq!(known_hosts_target("example.com", 2222), "[example.com]:2222");
    }

    #[test]
    fn fingerprint_parsed_from_keygen_output() {
        // ssh-keygen -l -F 的真实输出形状：位长 指纹 主机 (类型)
        let out = "# Host 10.0.0.8 found: line 3\n\
                   10.0.0.8 ED25519 SHA256:AAAABBBBCCCC1111DDDD2222\n";
        assert_eq!(fingerprint_from_keygen_output(out).as_deref(), Some("SHA256:AAAABBBBCCCC1111DDDD2222"));
        assert_eq!(fingerprint_from_keygen_output(""), None);
    }
}
