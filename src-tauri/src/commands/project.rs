use crate::{db::{new_id, now_ms}, models::Project, state::AppState, infer};
use rusqlite::{params, OptionalExtension};
use serde_json::Value;
use tauri::State;

fn row_to_project(r: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    let build_config: String = r.get(4)?;
    let tool_paths: String = r.get(6)?;
    let infer_result: Option<String> = r.get(7)?;
    Ok(Project {
        id: r.get(0)?, name: r.get(1)?, root_path: r.get(2)?, stack_type: r.get(3)?,
        build_config: serde_json::from_str(&build_config).unwrap_or(Value::Object(Default::default())),
        backup_location: r.get::<_, Option<String>>(9)?.unwrap_or_else(|| "local".into()),
        dep_strategy: r.get(5)?,
        tool_paths: serde_json::from_str(&tool_paths).unwrap_or(Value::Object(Default::default())),
        infer_result: infer_result.and_then(|s| serde_json::from_str(&s).ok()),
        created_at: r.get(8)?,
    })
}

#[tauri::command]
pub fn list_projects(state: State<'_, AppState>) -> Result<Vec<Project>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut stmt = db.prepare("SELECT id,name,root_path,stack_type,build_config,dep_strategy,tool_paths,infer_result,created_at,backup_location FROM project ORDER BY created_at DESC").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], row_to_project).map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

#[tauri::command]
pub fn get_project(state: State<'_, AppState>, id: String) -> Result<Option<Project>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.query_row("SELECT id,name,root_path,stack_type,build_config,dep_strategy,tool_paths,infer_result,created_at,backup_location FROM project WHERE id=?1", params![id], row_to_project).optional().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_project(state: State<'_, AppState>, project: Value) -> Result<Project, String> {
    let mut p: Project = serde_json::from_value(project).map_err(|e| format!("项目参数解析失败: {e}"))?;
    if p.id.is_empty() { p.id = new_id("prj"); }
    if p.created_at == 0 { p.created_at = now_ms(); }
    p.root_path = p.root_path.trim().to_string();
    if p.root_path.is_empty() { return Err("项目根目录不能为空".into()); }
    if p.name.trim().is_empty() {
        p.name = std::path::Path::new(&p.root_path).file_name().and_then(|s| s.to_str()).unwrap_or("未命名项目").to_string();
    }
    if p.stack_type.is_empty() { p.stack_type = "unknown".into(); }
    if p.dep_strategy.is_empty() { p.dep_strategy = "remote".into(); }
    if p.backup_location.is_empty() { p.backup_location = "local".into(); }
    if !["local", "remote"].contains(&p.backup_location.as_str()) {
        return Err("LDP-0105: 备份位置仅支持 local（本地版本库）或 remote（线上目标目录）".into());
    }
    if !p.build_config.is_object() { p.build_config = Value::Object(Default::default()); }
    if let Some(bc) = p.build_config.as_object_mut() {
        bc.entry("runInstall".to_string()).or_insert(Value::Bool(true));
    }
    if p.infer_result.is_none() {
        if let Ok(inferred) = infer::infer_project(&p.root_path) {
            p.stack_type = inferred.get("stack").and_then(|v| v.as_str()).unwrap_or(&p.stack_type).to_string();
            if let Some(bc) = p.build_config.as_object_mut() {
                if bc.get("installCmd").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
                    if let Some(v) = inferred.get("installCmd").and_then(|v| v.get("value")).and_then(|v| v.as_str()) { bc.insert("installCmd".into(), Value::String(v.into())); }
                }
                if bc.get("buildCmd").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
                    if let Some(v) = inferred.get("buildCmd").and_then(|v| v.get("value")).and_then(|v| v.as_str()) { bc.insert("buildCmd".into(), Value::String(v.into())); }
                }
                if bc.get("artifactPath").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
                    if let Some(v) = inferred.get("artifactPath").and_then(|v| v.get("value")).and_then(|v| v.as_str()) { bc.insert("artifactPath".into(), Value::String(v.into())); }
                }
                if bc.get("packageManager").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
                    if let Some(v) = inferred.get("packageManager").and_then(|v| v.get("value")).and_then(|v| v.as_str()) { bc.insert("packageManager".into(), Value::String(v.into())); }
                }
            }
            p.infer_result = Some(inferred);
        }
    }
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.execute(
        "INSERT INTO project(id,name,root_path,stack_type,build_config,dep_strategy,tool_paths,infer_result,created_at,backup_location)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
         ON CONFLICT(id) DO UPDATE SET name=excluded.name,root_path=excluded.root_path,stack_type=excluded.stack_type,build_config=excluded.build_config,dep_strategy=excluded.dep_strategy,tool_paths=excluded.tool_paths,infer_result=excluded.infer_result,backup_location=excluded.backup_location",
        params![p.id, p.name, p.root_path, p.stack_type, serde_json::to_string(&p.build_config).unwrap(), p.dep_strategy, serde_json::to_string(&p.tool_paths).unwrap(), p.infer_result.as_ref().map(|v| serde_json::to_string(v).unwrap()), p.created_at, p.backup_location],
    ).map_err(|e| format!("保存项目失败: {e}"))?;
    Ok(p)
}

#[tauri::command]
pub fn delete_project(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    // 该项目所有目标
    let target_ids: Vec<String> = {
        let mut stmt = db.prepare("SELECT id FROM target WHERE project_id=?1").map_err(|e| e.to_string())?;
        let ids = stmt.query_map(params![id], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.flatten().collect();
        drop(stmt);
        ids
    };
    for tid in &target_ids {
        // 删除该目标关联的本地版本包文件
        let release_files: Vec<String> = {
            let mut stmt = db.prepare("SELECT artifact_path FROM release WHERE target_id=?1").map_err(|e| e.to_string())?;
            let files = stmt.query_map(params![tid], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.flatten().collect();
            drop(stmt);
            files
        };
        for f in release_files { let _ = std::fs::remove_file(&f); }
        // 删除该目标的部署日志文件与记录
        let log_files: Vec<String> = {
            let mut stmt = db.prepare("SELECT log_path FROM deploy_run WHERE target_id=?1").map_err(|e| e.to_string())?;
            let files = stmt.query_map(params![tid], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.flatten().collect();
            drop(stmt);
            files
        };
        for f in log_files { let _ = std::fs::remove_file(&f); }
        let _ = db.execute("DELETE FROM deploy_run WHERE target_id=?1", params![tid]);
        let _ = db.execute("DELETE FROM release WHERE target_id=?1", params![tid]);
    }
    // 目标目录本身也可能整个为空了，顺带清理该项目的版本目录
    let _ = std::fs::remove_dir_all(state.releases_dir().join(&id));
    db.execute("DELETE FROM target WHERE project_id=?1", params![id]).map_err(|e| e.to_string())?;
    db.execute("DELETE FROM project WHERE id=?1", params![id]).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn infer_project(root_path: String) -> Result<Value, String> {
    infer::infer_project(&root_path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn preview_commands(project: Value, sub: Option<Value>, target: Option<Value>) -> Result<Vec<String>, String> {
    let p: Project = serde_json::from_value(project).map_err(|e| e.to_string())?;
    let s: Option<crate::models::SubProject> = sub
        .map(|v| serde_json::from_value(v))
        .transpose()
        .map_err(|e| e.to_string())?;
    let t: Option<crate::models::Target> = target
        .map(|v| serde_json::from_value(v))
        .transpose()
        .map_err(|e| e.to_string())?;
    Ok(infer::preview_commands(&p, s.as_ref(), t.as_ref()))
}

#[tauri::command]
pub fn list_build_commands(root_path: String) -> Result<Vec<crate::models::BuildOption>, String> {
    infer::list_build_commands(&root_path).map_err(|e| e.to_string())
}
