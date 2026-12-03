use crate::{db::{new_id, now_ms}, infer, models::SubProject, state::AppState};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use tauri::State;

fn has_ignored_field(v: &Value) -> bool {
    v.get("ignored").map(|x| !x.is_null()).unwrap_or(false)
}

const SUB_COLS: &str = "id,project_id,path,name,stack_type,build_config,infer_result,created_at,ignored";

fn row_to_sub(r: &rusqlite::Row<'_>) -> rusqlite::Result<SubProject> {
    let stack_type: String = r.get(4)?;
    let bc: String = r.get(5)?;
    let ir: Option<String> = r.get(6)?;
    Ok(SubProject {
        id: r.get(0)?, project_id: r.get(1)?, path: r.get(2)?, name: r.get(3)?,
        stack_type,
        build_config: serde_json::from_str(&bc).unwrap_or(Value::Object(Default::default())),
        infer_result: ir.and_then(|s| serde_json::from_str(&s).ok()),
        created_at: r.get(7)?,
        ignored: r.get::<_, i64>(8)? != 0,
    })
}

#[tauri::command]
pub fn list_sub_projects(state: State<'_, AppState>, project_id: String) -> Result<Vec<SubProject>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut stmt = db.prepare(&format!("SELECT {SUB_COLS} FROM sub_project WHERE project_id=?1 AND ignored=0 ORDER BY path")).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![project_id], row_to_sub).map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

#[tauri::command]
pub fn save_sub_project(state: State<'_, AppState>, sub: Value) -> Result<SubProject, String> {
    let raw_json = sub.clone();
    let mut s: SubProject = serde_json::from_value(sub).map_err(|e| e.to_string())?;
    if s.id.is_empty() { s.id = new_id("sub"); }
    if s.created_at == 0 { s.created_at = now_ms(); }
    s.path = s.path.trim().trim_matches('/').to_string();
    if s.path.is_empty() { return Err("子项目路径不能为空".into()); }
    if s.name.trim().is_empty() {
        s.name = s.path.split('/').filter(|p| !p.is_empty()).next_back().map(|p| p.to_string()).unwrap_or_else(|| s.path.clone());
    }
    if s.stack_type.is_empty() { s.stack_type = "unknown".into(); }
    let db = state.db.lock().map_err(|e| e.to_string())?;
    // 调用方显式传 ignored 时才更新该标记（同步流程不允许复活用户忽略的子项目）
    let explicit_ignored = has_ignored_field(&raw_json);
    let sql = if explicit_ignored {
        format!("INSERT INTO sub_project({SUB_COLS}) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
         ON CONFLICT(project_id, path) DO UPDATE SET name=excluded.name,stack_type=excluded.stack_type,build_config=excluded.build_config,infer_result=excluded.infer_result,ignored=excluded.ignored")
    } else {
        format!("INSERT INTO sub_project(id,project_id,path,name,stack_type,build_config,infer_result,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
         ON CONFLICT(project_id, path) DO UPDATE SET name=excluded.name,stack_type=excluded.stack_type,build_config=excluded.build_config,infer_result=excluded.infer_result")
    };
    let ignored_i: i64 = if s.ignored { 1 } else { 0 };
    if explicit_ignored {
        db.execute(&sql, params![s.id, s.project_id, s.path, s.name, s.stack_type, serde_json::to_string(&s.build_config).unwrap(), s.infer_result.as_ref().map(|v| serde_json::to_string(v).unwrap()), s.created_at, ignored_i]).map_err(|e| format!("保存子项目失败: {e}"))?;
    } else {
        db.execute(&sql, params![s.id, s.project_id, s.path, s.name, s.stack_type, serde_json::to_string(&s.build_config).unwrap(), s.infer_result.as_ref().map(|v| serde_json::to_string(v).unwrap()), s.created_at]).map_err(|e| format!("保存子项目失败: {e}"))?;
    }
    // 冲突更新后 id 可能仍是旧行的，读回实际行
    let id: String = db.query_row("SELECT id FROM sub_project WHERE project_id=?1 AND path=?2", params![s.project_id, s.path], |r| r.get(0)).map_err(|e| e.to_string())?;
    s.id = id;
    Ok(s)
}

/// 删除子项目（连同其下的目标、版本包文件、运行记录与日志）
#[tauri::command]
pub fn delete_sub_project(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let (project_id, path): (String, String) = db.query_row("SELECT project_id,path FROM sub_project WHERE id=?1", params![id], |r| Ok((r.get(0)?, r.get(1)?))).optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "子项目不存在".to_string())?;
    // 关联目标级联清理
    let target_ids = crate::commands::common::query_id_column(&db, "SELECT id FROM target WHERE sub_project_id=?1", &[&id]);
    crate::commands::common::cascade_delete_targets(&db, &target_ids);
    let _ = db.execute("DELETE FROM sub_project WHERE id=?1", params![id]);
    let _ = project_id; let _ = path;
    Ok(())
}

/// 扫描项目根目录，把候选子目录同步为子项目（存在则更新，不删除手工数据；被移除的候选保留不动）。
/// 单项目布局时清空子项目列表。
#[tauri::command]
pub fn sync_sub_projects(state: State<'_, AppState>, project_id: String) -> Result<Vec<SubProject>, String> {
    let root_path: String = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.query_row("SELECT root_path FROM project WHERE id=?1", params![project_id], |r| r.get(0)).map_err(|e| e.to_string())?
    };
    let collected = collect_sub_candidates(&root_path);
    let collected_paths: Vec<String> = collected.iter()
        .map(|c| c["path"].as_str().unwrap_or("").to_string())
        .collect();

    let ignored_paths: Vec<String> = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let mut stmt = db.prepare("SELECT path FROM sub_project WHERE project_id=?1 AND ignored=1").map_err(|e| e.to_string())?;
        let rows = stmt.query_map(params![project_id], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.flatten().collect();
        drop(stmt);
        rows
    };

    let mut saved = Vec::new();
    for c in collected.iter() {
        let cpath = c["path"].as_str().unwrap_or("");
        if ignored_paths.iter().any(|p| p == cpath) { continue; }
        let sub = json!({
            "projectId": project_id,
            "path": c["path"],
            "name": c["name"],
            "stackType": c["stack"],
            "buildConfig": {
                "installCmd": c["installCmd"],
                "buildCmd": c["buildCmd"],
                "artifactPath": c["artifactPath"],
                "packageManager": c["packageManager"],
                "variants": c.get("variants").cloned().unwrap_or(serde_json::Value::Null),
            },
            "inferResult": c["infer"],
        });
        let s: SubProject = serde_json::from_value(sub).map_err(|e| e.to_string())?;
        saved.push(save_sub_project_inner(&state, s)?);
    }
    // 与磁盘对齐：移除已不在候选列表中的子项目（其名下目标/记录/版本包级联删除）
    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let existing: Vec<(String, String)> = {
            let mut stmt = db.prepare("SELECT id, path FROM sub_project WHERE project_id=?1").map_err(|e| e.to_string())?;
            let rows = stmt.query_map(params![project_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(|e| e.to_string())?.flatten().collect();
            drop(stmt);
            rows
        };
        for (id, path) in existing {
            if ignored_paths.contains(&path) { continue; }
            if !collected_paths.contains(&path) {
                let tids = crate::commands::common::query_id_column(&db, "SELECT id FROM target WHERE sub_project_id=?1", &[&id]);
                crate::commands::common::cascade_delete_targets(&db, &tids);
                let _ = db.execute("DELETE FROM sub_project WHERE id=?1", params![id]);
            }
        }
    }
    // 单项目布局：清空子项目
    if collected.is_empty() {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.execute("DELETE FROM sub_project WHERE project_id=?1", params![project_id]).map_err(|e| e.to_string())?;
    }
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut stmt = db.prepare(&format!("SELECT {SUB_COLS} FROM sub_project WHERE project_id=?1 AND ignored=0 ORDER BY path")).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![project_id], row_to_sub).map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

fn save_sub_project_inner(state: &State<'_, AppState>, s: SubProject) -> Result<SubProject, String> {
    let v = serde_json::to_value(s).map_err(|e| e.to_string())?;
    save_sub_project(state.clone(), v)
}

/// 收集子项目候选：
/// - multi（一目录多项目）：只取第一层；
/// monorepo 根登记为子项目（可用根命令构建）；是否展开由用户手动「展开子包」。
fn collect_sub_candidates(root: &str) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let Ok(inf) = infer::infer_project(root) else { return out };
    let candidates = inf.get("candidates").and_then(|v| v.as_array().cloned()).unwrap_or_default();
    for c in candidates {
        let rel = c["path"].as_str().unwrap_or("").to_string();
        if rel.is_empty() { continue; }
        let dir = format!("{root}/{}", rel.trim_matches('/'));
        let child_inf = match infer::infer_project(&dir) { Ok(i) => i, Err(_) => continue };
        let layout = child_inf.get("layout").and_then(|v| v.as_str()).unwrap_or("single").to_string();
        if layout == "single" {
            if let Some(cj) = candidate_with_infer(root, &rel, &child_inf) { out.push(cj); }
            continue;
        }
        // monorepo 候选：登记自身，并按其 build* 脚本生成「命令+产物」组合（可多组）
        if let Some(mut cj) = candidate_with_infer(root, &rel, &child_inf) {
            cj["isWorkspace"] = json!(true);
            let dir_str = format!("{root}/{}", rel.trim_matches('/'));
            cj["variants"] = json!(monorepo_variants(&dir_str, &pm_of(&child_inf)));
            out.push(cj);
        }
    }
    out.sort_by(|a, b| a["path"].as_str().unwrap_or("").cmp(b["path"].as_str().unwrap_or("")));
    out
}

/// 工具包判定：private 且无 build 脚本 → 跳过（vben 的 internal 插件、lint-configs 等）
fn skip_tooling(dir: &str) -> bool {
    let pkg_path = std::path::Path::new(dir).join("package.json");
    if !pkg_path.is_file() { return false; }
    let Ok(text) = std::fs::read_to_string(&pkg_path) else { return false; };
    let Ok(pkg) = serde_json::from_str::<Value>(&text) else { return false };
    let private = pkg.get("private").and_then(|v| v.as_bool()).unwrap_or(false);
    let has_build = pkg.get("scripts").and_then(|s| s.get("build")).is_some();
    private && !has_build
}

/// 展开一个 monorepo 子项目：用其内部子包（第一层）替换它自己。
#[tauri::command]
pub fn expand_sub_project(state: State<'_, AppState>, id: String, selected: Option<Vec<String>>) -> Result<Vec<SubProject>, String> {
    let (project_id, path): (String, String) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.query_row("SELECT project_id,path FROM sub_project WHERE id=?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional().map_err(|e| e.to_string())?
            .ok_or_else(|| "子项目不存在".to_string())?
    };
    let full = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let root: String = db.query_row("SELECT root_path FROM project WHERE id=?1", params![project_id], |r| r.get(0)).map_err(|e| e.to_string())?;
        format!("{root}/{}", path.trim_matches('/'))
    };
    // 只登记用户勾选的子包（识别可能出错，选择权在用户）
    let selected_set: Option<std::collections::HashSet<String>> = selected
        .map(|v| v.iter().map(|s| s.trim_matches('/').to_string()).collect());
    let all = collect_sub_candidates(&full);
    let children: Vec<Value> = match &selected_set {
        Some(set) => all.into_iter().filter(|c| {
            let p = c["path"].as_str().unwrap_or("").trim_matches('/').to_string();
            set.contains(&p)
        }).collect(),
        None => all,
    };
    if children.is_empty() { return Err("请至少勾选一个要添加的子包".into()); }

    // 该子项目名下的目标先级联清理（提示由前端确认）
    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let tids = crate::commands::common::query_id_column(&db, "SELECT id FROM target WHERE sub_project_id=?1", &[&id]);
        crate::commands::common::cascade_delete_targets(&db, &tids);
        let _ = db.execute("DELETE FROM sub_project WHERE id=?1", params![id]);
    }

    // 登记子包
    for c in children.iter() {
        let rel_child = c["path"].as_str().unwrap_or("").to_string();
        if rel_child.is_empty() { continue; }
        let sub = json!({
            "projectId": project_id,
            "path": format!("{}/{}", path.trim_matches('/'), rel_child.trim_matches('/')),
            "name": c["name"],
            "stackType": c["stack"],
            "buildConfig": {
                "installCmd": c["installCmd"],
                "buildCmd": c["buildCmd"],
                "artifactPath": c["artifactPath"],
                "packageManager": c["packageManager"],
                "variants": c.get("variants").cloned().unwrap_or(serde_json::Value::Null),
            },
            "inferResult": c["infer"],
        });
        let s: SubProject = serde_json::from_value(sub).map_err(|e| e.to_string())?;
        save_sub_project_inner(&state, s)?;
    }

    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut stmt = db.prepare(&format!("SELECT {SUB_COLS} FROM sub_project WHERE project_id=?1 AND ignored=0 ORDER BY path")).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![project_id], row_to_sub).map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

fn candidate_with_infer(root: &str, prefix: &str, inf: &Value) -> Option<Value> {
    if prefix.is_empty() { return None; }
    let dir = format!("{root}/{}", prefix.trim_matches('/'));
    let name = prefix.split('/').filter(|p| !p.is_empty()).next_back()?.to_string();
    let pkg = std::fs::read_to_string(format!("{dir}/package.json")).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok());
    let pkg = pkg.unwrap_or(Value::Object(Default::default()));
    let scripts = pkg.get("scripts").and_then(|s| s.as_object()).cloned().unwrap_or_default();
    // 优先精确的 build；没有则挑第一个 build* 脚本（build:h5 / build:ele 等），
    // 保证每个子项目都能生成初始配置
    let build_script = scripts
        .keys()
        .find(|k| k.as_str() == "build")
        .or_else(|| scripts.keys().find(|k| k.as_str().starts_with("build")))
        .cloned();
    let pm = inf.get("packageManager").and_then(|v| v.get("value")).and_then(|v| v.as_str()).unwrap_or("npm").to_string();
    let install = inf.get("installCmd").and_then(|v| v.get("value")).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let build = build_script.map(|k| format!("{pm} run {k}")).unwrap_or_default();
    let artifact = inf.get("artifactPath").and_then(|v| v.get("value")).and_then(|v| v.as_str()).unwrap_or("").to_string();
    Some(json!({
        "path": prefix.trim_matches('/'),
        "name": name,
        "stack": inf.get("stack").and_then(|v| v.as_str()).unwrap_or("unknown"),
        "installCmd": install,
        "buildCmd": build,
        "artifactPath": artifact,
        "packageManager": pm,
        "infer": inf,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin1_like_structure() {
        let dir = std::env::temp_dir().join("ldp-test-admin1");
        let _ = std::fs::remove_dir_all(&dir);
        // backend-admin：monorepo（pnpm workspace）
        std::fs::create_dir_all(dir.join("backend-admin/packages/web-ele")).unwrap();
        std::fs::create_dir_all(dir.join("backend-admin/internal/lint-configs")).unwrap();
        std::fs::write(dir.join("backend-admin/pnpm-workspace.yaml"), "packages:\n  - 'internal/*'\n  - 'packages/*'\n").unwrap();
        std::fs::write(dir.join("backend-admin/package.json"), r#"{"name":"vben-admin-monorepo","scripts":{"build":"turbo run build","build:ele":"pnpm build web-ele"}}"#).unwrap();
        std::fs::write(dir.join("backend-admin/pnpm-lock.yaml"), "").unwrap();
        std::fs::write(dir.join("backend-admin/packages/web-ele/package.json"), r#"{"dependencies":{"vue":"^3"},"scripts":{"build":"vite build"}}"#).unwrap();
        std::fs::write(dir.join("backend-admin/packages/web-ele/vite.config.ts"), "export default {}").unwrap();
        std::fs::write(dir.join("backend-admin/internal/lint-configs/package.json"), r#"{"private":true}"#).unwrap();
        // 两个独立后端
        for n in ["backend-admin-api", "backend-xcx-api"] {
            std::fs::create_dir_all(dir.join(n)).unwrap();
            std::fs::write(dir.join(format!("{n}/package.json")), r#"{"scripts":{"build":"nest build"}}"#).unwrap();
        }
        // 小程序
        std::fs::create_dir_all(dir.join("love-xcx")).unwrap();
        std::fs::write(dir.join("love-xcx/package.json"), r#"{"scripts":{"build:h5":"uni build"}}"#).unwrap();

        let subs = collect_sub_candidates(dir.to_str().unwrap());
        let paths: Vec<String> = subs.iter().map(|s| s["path"].as_str().unwrap_or("").to_string()).collect();
        // 与新建页一致：只识别第一层 4 个（3 独立项目 + monorepo 根），不自动展开
        assert_eq!(paths.len(), 4, "{paths:?}");
        assert!(paths.contains(&"backend-admin-api".to_string()), "{paths:?}");
        assert!(paths.contains(&"backend-xcx-api".to_string()), "{paths:?}");
        assert!(paths.contains(&"love-xcx".to_string()), "{paths:?}");
        assert!(paths.contains(&"backend-admin".to_string()), "{paths:?}");
        assert!(!paths.contains(&"backend-admin/packages/web-ele".to_string()), "{paths:?}");
        assert!(!paths.contains(&"backend-admin/internal/lint-configs".to_string()), "{paths:?}");
        // monorepo 根可部署（有 build 脚本），且标记为工作区（可手动展开）
        let root = subs.iter().find(|s| s["path"] == "backend-admin").unwrap();
        assert_eq!(root["buildCmd"], "pnpm run build");
        assert_eq!(root["isWorkspace"], true);
        // 每个子项目都生成自己的配置：love-xcx 无 build 脚本时挑第一个 build*
        let xcx = subs.iter().find(|s| s["path"] == "love-xcx").unwrap();
        assert_eq!(xcx["buildCmd"], "npm run build:h5");
        let api = subs.iter().find(|s| s["path"] == "backend-admin-api").unwrap();
        assert_eq!(api["buildCmd"], "npm run build");
    }
}

/// 恢复被忽略的子项目（重新出现在列表中）
#[tauri::command]
pub fn restore_ignored(state: State<'_, AppState>, project_id: String) -> Result<Vec<SubProject>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.execute("UPDATE sub_project SET ignored=0 WHERE project_id=?1 AND ignored=1", params![project_id]).map_err(|e| e.to_string())?;
    let mut stmt = db.prepare(&format!("SELECT {SUB_COLS} FROM sub_project WHERE project_id=?1 AND ignored=0 ORDER BY path")).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![project_id], row_to_sub).map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

fn pm_of(inf: &Value) -> String {
    inf.get("packageManager").and_then(|v| v.get("value")).and_then(|v| v.as_str()).unwrap_or("npm").to_string()
}

/// monorepo 的 build* 脚本 → 多组「命令 + 产物路径」组合
fn monorepo_variants(dir: &str, pm: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let pkg_path = std::path::Path::new(dir).join("package.json");
    let Ok(text) = std::fs::read_to_string(&pkg_path) else { return out };
    let Ok(pkg) = serde_json::from_str::<Value>(&text) else { return out };
    let Some(scripts) = pkg.get("scripts").and_then(|s| s.as_object()) else { return out };
    for (k, v) in scripts {
        if !k.starts_with("build") { continue; }
        out.push(json!({
            "name": k,
            "cmd": format!("{pm} run {k}"),
            "artifactPath": "",
        }));
    }
    out
}

/// 展开预览：列出某 monorepo 子项目内部第一层候选（不落库），供用户勾选哪些是项目。
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InnerCandidate {
    pub path: String,
    pub name: String,
    pub stack: String,
    pub manifest: String,
    pub build_cmd: String,
    pub artifact_path: String,
    pub default_checked: bool,
}

#[tauri::command]
pub fn list_inner_candidates(state: State<'_, AppState>, id: String) -> Result<Vec<InnerCandidate>, String> {
    let (project_id, path): (String, String) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.query_row("SELECT project_id,path FROM sub_project WHERE id=?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional().map_err(|e| e.to_string())?
            .ok_or_else(|| "子项目不存在".to_string())?
    };
    let root: String = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.query_row("SELECT root_path FROM project WHERE id=?1", params![project_id], |r| r.get(0)).map_err(|e| e.to_string())?
    };
    let full = format!("{root}/{}", path.trim_matches('/'));
    let inf = infer::infer_project(&full).map_err(|e| e.to_string())?;
    let candidates = inf.get("candidates").and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let mut out: Vec<InnerCandidate> = Vec::new();
    for c in candidates {
        let rel = c["path"].as_str().unwrap_or("").to_string();
        if rel.is_empty() { continue; }
        let dir = format!("{full}/{}", rel.trim_matches('/'));
        let Ok(child_inf) = infer::infer_project(&dir) else { continue };
        let Some(cj) = candidate_with_infer(&full, &rel, &child_inf) else { continue };
        let build_cmd = cj["buildCmd"].as_str().unwrap_or("").to_string();
        out.push(InnerCandidate {
            path: rel,
            name: cj["name"].as_str().unwrap_or("").to_string(),
            stack: cj["stack"].as_str().unwrap_or("unknown").to_string(),
            manifest: cj["manifest"].as_str().unwrap_or("").to_string(),
            default_checked: !build_cmd.is_empty(),
            build_cmd,
            artifact_path: cj["artifactPath"].as_str().unwrap_or("").to_string(),
        });
    }
    Ok(out)
}
