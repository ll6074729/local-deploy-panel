use crate::{db::{new_id, now_ms}, models::Server, security, state::AppState};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use tauri::State;

fn row_to_server(r: &rusqlite::Row<'_>) -> rusqlite::Result<Server> {
    Ok(Server {
        id: r.get(0)?, name: r.get(1)?, host: r.get(2)?, port: r.get(3)?, username: r.get(4)?,
        auth_type: r.get(5)?, credential_ref: r.get(6)?, host_key_fp: r.get(7)?,
        last_test_at: r.get(8)?, last_test_ok: r.get::<_, Option<i64>>(9)?.map(|v| v != 0),
        created_at: r.get(10)?,
    })
}

#[tauri::command]
pub fn list_servers(state: State<'_, AppState>) -> Result<Vec<Server>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut stmt = db.prepare("SELECT id,name,host,port,username,auth_type,credential_ref,host_key_fp,last_test_at,last_test_ok,created_at FROM server ORDER BY created_at DESC").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], row_to_server).map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

#[tauri::command]
pub fn save_server(state: State<'_, AppState>, server: Value, credential: Option<String>) -> Result<Server, String> {
    let mut s: Server = serde_json::from_value(server).map_err(|e| e.to_string())?;
    if s.id.is_empty() { s.id = new_id("srv"); }
    if s.created_at == 0 { s.created_at = now_ms(); }
    if s.port == 0 { s.port = 22; }
    if s.credential_ref.is_empty() { s.credential_ref = format!("keyring:{}", s.id); }
    if let Some(secret) = credential.as_ref().map(|c| c.trim()).filter(|c| !c.is_empty()) {
        security::save_credential(&s.id, secret).map_err(|e| format!("凭据保存到系统钥匙串失败: {e}"))?;
    }
    let db = state.db.lock().map_err(|e| e.to_string())?;
    // FR-52 duplicate connection
    let dup: Option<String> = db.query_row("SELECT id FROM server WHERE host=?1 AND port=?2 AND username=?3 AND id<>?4", params![s.host, s.port, s.username, s.id], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
    if let Some(existing) = dup { return Err(format!("LDP-0601: 已存在相同连接（{}@{}:{}），请直接选用现有服务器 {existing}", s.username, s.host, s.port)); }
    db.execute(
        "INSERT INTO server(id,name,host,port,username,auth_type,credential_ref,host_key_fp,last_test_at,last_test_ok,created_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
         ON CONFLICT(id) DO UPDATE SET name=excluded.name,host=excluded.host,port=excluded.port,username=excluded.username,auth_type=excluded.auth_type,credential_ref=excluded.credential_ref,host_key_fp=excluded.host_key_fp",
        params![s.id, s.name, s.host, s.port, s.username, s.auth_type, s.credential_ref, s.host_key_fp, s.last_test_at, s.last_test_ok.map(|b| if b {1} else {0}), s.created_at],
    ).map_err(|e| {
        let msg = e.to_string();
        if msg.contains("UNIQUE constraint failed: server.name") { "服务器名称已存在，请换一个名称".to_string() }
        else if msg.contains("UNIQUE constraint failed: server.host, server.port, server.username") { format!("LDP-0601: 已存在相同连接（{}@{}:{}）", s.username, s.host, s.port) }
        else { msg }
    })?;
    Ok(s)
}

#[derive(Serialize)]
pub struct ServerRef { #[serde(rename="projectName")] project_name: String, #[serde(rename="targetName")] target_name: String }

#[tauri::command]
pub fn get_server_refs(state: State<'_, AppState>, id: String) -> Result<Vec<ServerRef>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut stmt = db.prepare("SELECT p.name, t.name FROM target t JOIN project p ON p.id=t.project_id WHERE t.server_id=?1").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![id], |r| Ok(ServerRef { project_name: r.get(0)?, target_name: r.get(1)? })).map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

#[tauri::command]
pub fn delete_server(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let refs_count: i64 = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.query_row("SELECT COUNT(*) FROM target WHERE server_id=?1", params![id], |r| r.get(0)).map_err(|e| e.to_string())?
    };
    if refs_count > 0 {
        return Err(format!("LDP-0602: 该服务器被 {} 个目标引用，请先移除引用。", refs_count));
    }
    security::delete_credential(&id).map_err(|e| e.to_string())?;
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.execute("DELETE FROM server WHERE id=?1", params![id]).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn test_server(state: State<'_, AppState>, id: String) -> Result<crate::deploy::ssh::TestResult, String> {
    let s: Server = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.query_row("SELECT id,name,host,port,username,auth_type,credential_ref,host_key_fp,last_test_at,last_test_ok,created_at FROM server WHERE id=?1", params![id], row_to_server).map_err(|e| e.to_string())?
    };
    // ssh can take up to the 8s connect timeout; keep it off the main thread.
    let res = tokio::task::spawn_blocking(move || crate::deploy::ssh::test_connection(&s))
        .await
        .map_err(|e| format!("测试连接任务失败: {e}"))?;
    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let now = now_ms();
        db.execute("UPDATE server SET last_test_at=?1, last_test_ok=?2, host_key_fp=COALESCE(?3, host_key_fp) WHERE id=?4",
            params![now, if res.ok {1} else {0}, res.fingerprint, id]).map_err(|e| e.to_string())?;
    }
    Ok(res)
}
