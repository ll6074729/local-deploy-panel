use crate::{models::Release, state::AppState};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::Value;
use tauri::State;

fn row_to_release(r: &rusqlite::Row<'_>) -> rusqlite::Result<Release> {
    Ok(Release {
        id: r.get(0)?, project_id: r.get(1)?, target_id: r.get(2)?, version: r.get(3)?,
        artifact_path: r.get(4)?, size_bytes: r.get(5)?, status: r.get(6)?,
        location: r.get::<_, Option<String>>(9)?.unwrap_or_else(|| "local".into()),
        created_at: r.get(7)?,
        deploy_run_id: r.get(8)?,
    })
}

#[derive(Deserialize, Default)]
#[serde(rename_all="camelCase")]
pub struct ReleaseFilter { pub project_id: Option<String>, pub target_id: Option<String> }

#[tauri::command]
pub fn list_releases(state: State<'_, AppState>, filter: Option<ReleaseFilter>) -> Result<Vec<Release>, String> {
    let f = filter.unwrap_or_default();
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut sql = "SELECT id,project_id,target_id,version,artifact_path,size_bytes,status,created_at,deploy_run_id,location FROM release WHERE 1=1".to_string();
    let mut ps: Vec<Value> = vec![];
    if let Some(p) = f.project_id { sql.push_str(" AND project_id=?"); ps.push(Value::String(p)); }
    if let Some(t) = f.target_id { sql.push_str(" AND target_id=?"); ps.push(Value::String(t)); }
    sql.push_str(" ORDER BY created_at DESC LIMIT 500");
    let mut stmt = db.prepare(&sql).map_err(|e| e.to_string())?;
    let mut rows_q = stmt.query(rusqlite::params_from_iter(ps.iter().map(|v| v.as_str().unwrap_or("")))).map_err(|e| e.to_string())?;
    let mut out = vec![];
    while let Some(r) = rows_q.next().map_err(|e| e.to_string())? { out.push(row_to_release(r).map_err(|e| e.to_string())?); }
    Ok(out)
}

#[tauri::command]
pub fn delete_releases(state: State<'_, AppState>, ids: Vec<String>) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    for id in ids {
        let path: Option<String> = db.query_row("SELECT artifact_path FROM release WHERE id=?1", params![id], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        if let Some(p) = path { let _ = std::fs::remove_file(p); }
        db.execute("UPDATE release SET status='DELETED' WHERE id=?1", params![id]).map_err(|e| e.to_string())?;
    }
    Ok(())
}
