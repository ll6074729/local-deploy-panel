use crate::{db::{new_id, now_ms}, models::Target, security, state::AppState};
use rusqlite::{params, OptionalExtension};
use serde_json::Value;
use tauri::State;

const TARGET_COLS: &str = "id,project_id,server_id,name,remote_dir,deploy_mode,env_tag,post_commands,current_release_id,last_deploy_at,created_at,build_config,backup_location,sub_project_id";

fn row_to_target(r: &rusqlite::Row<'_>) -> rusqlite::Result<Target> {
    let post: String = r.get(7)?;
    let build: String = r.get(11)?;
    Ok(Target {
        id: r.get(0)?, project_id: r.get(1)?, server_id: r.get(2)?, name: r.get(3)?,
        remote_dir: r.get(4)?, deploy_mode: r.get(5)?, env_tag: r.get(6)?,
        post_commands: serde_json::from_str(&post).unwrap_or_default(),
        build_config: serde_json::from_str(&build).unwrap_or(Value::Object(Default::default())),
        backup_location: r.get::<_, Option<String>>(12)?.unwrap_or_default(),
        sub_project_id: r.get::<_, Option<String>>(13)?,
        current_release_id: r.get(8)?, last_deploy_at: r.get(9)?, created_at: r.get(10)?,
    })
}

#[tauri::command]
pub fn list_targets(state: State<'_, AppState>, project_id: Option<String>) -> Result<Vec<Target>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let (sql, p): (String, Vec<String>) = if let Some(pid) = project_id {
        (format!("SELECT {TARGET_COLS} FROM target WHERE project_id=?1 ORDER BY created_at DESC"), vec![pid])
    } else {
        (format!("SELECT {TARGET_COLS} FROM target ORDER BY created_at DESC"), vec![])
    };
    let mut stmt = db.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = if p.is_empty() { stmt.query_map([], row_to_target) } else { stmt.query_map(params![p[0]], row_to_target) }.map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

#[tauri::command]
pub fn save_target(state: State<'_, AppState>, target: Value) -> Result<Target, String> {
    let mut t: Target = serde_json::from_value(target).map_err(|e| e.to_string())?;
    if t.id.is_empty() { t.id = new_id("tgt"); }
    if t.created_at == 0 { t.created_at = now_ms(); }
    if t.deploy_mode.is_empty() { t.deploy_mode = "versioned".into(); }
    t.env_tag = t.env_tag.trim().to_string();
    if t.env_tag.is_empty() { t.env_tag = "test".into(); }
    if t.env_tag.chars().count() > 20 {
        return Err("LDP-0604: 环境标签最长 20 个字符".into());
    }
    if t.backup_location.is_empty() { t.backup_location = String::new(); }
    if !t.backup_location.is_empty() && !["local", "remote"].contains(&t.backup_location.as_str()) {
        return Err("LDP-0605: 备份位置仅支持 local（本地版本库）或 remote（线上目标目录）".into());
    }
    security::validate_remote_dir(&t.remote_dir).map_err(|e| e.to_string())?;
    let db = state.db.lock().map_err(|e| e.to_string())?;
    // server must exist
    let exists: Option<String> = db.query_row("SELECT id FROM server WHERE id=?1", params![t.server_id], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
    if exists.is_none() { return Err("LDP-0603: 所选服务器不存在".into()); }
    db.execute(
        "INSERT INTO target(id,project_id,server_id,name,remote_dir,deploy_mode,env_tag,post_commands,current_release_id,last_deploy_at,created_at,build_config,backup_location,sub_project_id)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
         ON CONFLICT(id) DO UPDATE SET project_id=excluded.project_id,server_id=excluded.server_id,name=excluded.name,remote_dir=excluded.remote_dir,deploy_mode=excluded.deploy_mode,env_tag=excluded.env_tag,post_commands=excluded.post_commands,build_config=excluded.build_config,backup_location=excluded.backup_location,sub_project_id=excluded.sub_project_id",
        params![t.id, t.project_id, t.server_id, t.name, t.remote_dir, t.deploy_mode, t.env_tag, serde_json::to_string(&t.post_commands).unwrap_or("[]".into()), t.current_release_id, t.last_deploy_at, t.created_at, serde_json::to_string(&t.build_config).unwrap_or("{}".into()), t.backup_location, t.sub_project_id],
    ).map_err(|e| e.to_string())?;
    Ok(t)
}

/// 删除目标：级联删除其本地版本包文件、部署日志与运行记录。
#[tauri::command]
pub fn delete_target(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let files: Vec<String> = {
        let mut stmt = db.prepare("SELECT artifact_path FROM release WHERE target_id=?1").map_err(|e| e.to_string())?;
        let f = stmt.query_map(params![id], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.flatten().collect();
        drop(stmt);
        f
    };
    for f in files { let _ = std::fs::remove_file(&f); }
    let logs: Vec<String> = {
        let mut stmt = db.prepare("SELECT log_path FROM deploy_run WHERE target_id=?1").map_err(|e| e.to_string())?;
        let f = stmt.query_map(params![id], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.flatten().collect();
        drop(stmt);
        f
    };
    for f in logs { let _ = std::fs::remove_file(&f); }
    db.execute("DELETE FROM deploy_run WHERE target_id=?1", params![id]).map_err(|e| e.to_string())?;
    db.execute("DELETE FROM release WHERE target_id=?1", params![id]).map_err(|e| e.to_string())?;
    db.execute("DELETE FROM target WHERE id=?1", params![id]).map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct DirCheck { exists: bool, writable: bool, message: String }

#[tauri::command]
pub fn check_target_dir(state: State<'_, AppState>, target_id: String) -> Result<DirCheck, String> {
    // lightweight placeholder; real check done during precheck/deploy
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let remote: String = db.query_row("SELECT remote_dir FROM target WHERE id=?1", params![target_id], |r| r.get(0)).map_err(|e| e.to_string())?;
    security::validate_remote_dir(&remote).map_err(|e| e.to_string())?;
    Ok(DirCheck { exists: false, writable: false, message: "将在部署预检时实际检查远端目录".into() })
}
