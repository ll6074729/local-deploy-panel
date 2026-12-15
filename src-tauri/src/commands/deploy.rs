use crate::{deploy, models::DeployRun, state::AppState};
use rusqlite::{params, OptionalExtension};
use tauri::{AppHandle, State};

fn row_to_run(r: &rusqlite::Row<'_>) -> rusqlite::Result<DeployRun> {
    let steps: String = r.get("steps")?;
    Ok(DeployRun {
        id: r.get(0)?, project_id: r.get(1)?, target_id: r.get(2)?, run_type: r.get(3)?,
        from_release_id: r.get(4)?, to_release_id: r.get(5)?, release_id: r.get(6)?,
        status: r.get(7)?, current_step: r.get(8)?, error_code: r.get(9)?, error_message: r.get(10)?,
        started_at: r.get(11)?, finished_at: r.get(12)?, log_path: r.get(13)?,
        steps: serde_json::from_str(&steps).unwrap_or(serde_json::json!({})),
    })
}

#[tauri::command]
pub async fn start_deploy(app: AppHandle, state: State<'_, AppState>, project_id: String, target_id: String, opts: Option<serde_json::Value>) -> Result<DeployRun, String> {
    deploy::start_deploy(app, state.inner(), project_id, target_id, opts.unwrap_or(serde_json::json!({}))).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn check_build_commands(state: State<'_, AppState>, project_id: String, target_ids: Vec<String>) -> Result<Vec<deploy::BuildWarning>, String> {
    deploy::check_target_build_cmds(state.inner(), &project_id, &target_ids).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_shared_install(state: State<'_, AppState>, project_id: String) -> Result<String, String> {
    deploy::run_install_once(state.inner(), &project_id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_rollback(app: AppHandle, state: State<'_, AppState>, release_id: String, target_id: String) -> Result<DeployRun, String> {
    deploy::start_rollback(app, state.inner(), release_id, target_id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn abort_deploy(state: State<'_, AppState>, run_id: String) -> Result<(), String> {
    let runs = state.runs.lock().await;
    if let Some(h) = runs.get(&run_id) { let _ = h.abort.send(true); }
    Ok(())
}

#[tauri::command]
pub fn get_run(state: State<'_, AppState>, run_id: String) -> Result<Option<DeployRun>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.query_row("SELECT id,project_id,target_id,type,from_release_id,to_release_id,release_id,status,current_step,error_code,error_message,started_at,finished_at,log_path,steps FROM deploy_run WHERE id=?1", params![run_id], row_to_run).optional().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_run_log(state: State<'_, AppState>, run_id: String) -> Result<Vec<crate::models::LdpEvent>, String> {
    let path: Option<String> = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.query_row("SELECT log_path FROM deploy_run WHERE id=?1", params![run_id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?
    };
    let Some(path) = path else { return Ok(vec![]) };
    let Ok(text) = std::fs::read_to_string(path) else { return Ok(vec![]) };
    Ok(text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect())
}

#[tauri::command]
pub fn list_runs(state: State<'_, AppState>, limit: Option<i64>) -> Result<Vec<DeployRun>, String> {
    let lim = limit.unwrap_or(50);
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut stmt = db.prepare("SELECT id,project_id,target_id,type,from_release_id,to_release_id,release_id,status,current_step,error_code,error_message,started_at,finished_at,log_path,steps FROM deploy_run ORDER BY started_at DESC LIMIT ?1").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![lim], row_to_run).map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_db;

    #[test]
    fn run_row_reads_steps_column() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        conn.execute(
            "INSERT INTO deploy_run(id,project_id,target_id,type,status,started_at,log_path,steps)
             VALUES('run1','p1','t1','deploy','SUCCESS',1,'/tmp/x.log','{\"precheck\":{\"status\":\"success\"}}')",
            [],
        ).unwrap();
        let mut stmt = conn.prepare(
            "SELECT id,project_id,target_id,type,from_release_id,to_release_id,release_id,status,current_step,error_code,error_message,started_at,finished_at,log_path,steps FROM deploy_run WHERE id=?1"
        ).unwrap();
        let run: DeployRun = stmt.query_row(params!["run1"], row_to_run).unwrap();
        assert_eq!(run.id, "run1");
        assert_eq!(run.steps["precheck"]["status"], "success");
    }
}

/// 删除某次运行的部署日志文件（保留运行记录本身）。
#[tauri::command]
pub fn delete_run_log(state: State<'_, AppState>, run_id: String) -> Result<(), String> {
    let path: Option<String> = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.query_row("SELECT log_path FROM deploy_run WHERE id=?1", params![run_id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?
    };
    if let Some(p) = path { let _ = std::fs::remove_file(&p); }
    Ok(())
}

/// 删除运行记录（连同日志文件）。
#[tauri::command]
pub fn delete_run(state: State<'_, AppState>, run_id: String) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let log_path: Option<String> = db.query_row("SELECT log_path FROM deploy_run WHERE id=?1", params![run_id], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
    if let Some(p) = log_path { let _ = std::fs::remove_file(&p); }
    db.execute("DELETE FROM deploy_run WHERE id=?1", params![run_id]).map_err(|e| e.to_string())?;
    Ok(())
}
