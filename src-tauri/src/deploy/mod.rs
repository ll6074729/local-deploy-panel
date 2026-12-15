pub mod ssh;

use anyhow::{anyhow, Context, Result};
use rusqlite::params;
use serde_json::{json, Value};
use std::{fs, io::Write, path::{Path, PathBuf}, process::Stdio, time::Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::{io::{AsyncBufReadExt, BufReader}, process::Command, sync::watch};

use crate::{db::{new_id, now_ms}, models::{effective_build, DeployRun, LdpEvent, Project, Release, Server, Settings, SubProject, Target}, state::{AppState, RunHandle}};

#[derive(Clone)]
pub(crate) struct Ctx {
    app: AppHandle,
    app_dir: PathBuf,
    run: DeployRun,
    project: Project,
    server: Server,
    target: Target,
    sub: Option<SubProject>,
    settings: Settings,
    abort_rx: watch::Receiver<bool>,
    log_file: PathBuf,
    caches_dir: PathBuf,
    /// 一键部署选择“仓库共享安装”时，各目标只构建、不再重复安装
    skip_install: bool,
}

fn emit(ctx: &Ctx, mut ev: LdpEvent) {
    ev.ts = now_ms();
    ev.run_id = ctx.run.id.clone();
    let _ = append_log(&ctx.log_file, &ev);
    let _ = ctx.app.emit("ldp://run-event", &ev);
    // persist key status transitions; avoid blocking if caller holds DB lock
    if ev.event_type == "step" || ev.event_type == "result" || ev.event_type == "error" {
        if let Ok(db) = ctx.app.state::<AppState>().db.try_lock() {
            let finished = if ev.event_type == "result" || ev.event_type == "error" { Some(now_ms()) } else { None::<i64> };
            let _ = db.execute(
                "UPDATE deploy_run SET status=COALESCE(?1,status), current_step=COALESCE(?2,current_step), error_code=COALESCE(?3,error_code), error_message=COALESCE(?4,error_message), finished_at=COALESCE(?5,finished_at) WHERE id=?6",
                params![ev.status.clone(), ev.step.clone(), ev.error_code.clone(), ev.message.clone(), finished, ctx.run.id],
            );
        }
    }
}


fn append_log(path: &Path, ev: &LdpEvent) -> Result<()> {
    if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
    let mut f = fs::OpenOptions::new().create(true).append(true).open(path)?;
    let line = serde_json::to_string(ev)?;
    writeln!(f, "{line}")?;
    Ok(())
}

fn read_settings(db: &rusqlite::Connection, app_dir: &Path) -> Settings {
    let mut s = Settings::default();
    if let Ok(mut stmt) = db.prepare("SELECT key,value FROM setting") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?))) {
            for row in rows.flatten() {
                match row.0.as_str() {
                    "keep_releases" => s.keep_releases = row.1.parse().unwrap_or(s.keep_releases),
                    "log_keep_days" => s.log_keep_days = row.1.parse().unwrap_or(s.log_keep_days),
                    "disk_threshold_gb" => s.disk_threshold_gb = row.1.parse().unwrap_or(s.disk_threshold_gb),
                    "release_dir" => s.release_dir = row.1,
                    "auto_cleanup" => s.auto_cleanup = row.1 == "true",
                    _ => {}
                }
            }
        }
    }
    if s.release_dir.is_empty() { s.release_dir = app_dir.join("releases").to_string_lossy().to_string(); }
    s
}

fn load_project(db: &rusqlite::Connection, id: &str) -> Result<Project> {
    db.query_row("SELECT id,name,root_path,stack_type,build_config,dep_strategy,tool_paths,infer_result,created_at,backup_location FROM project WHERE id=?1", params![id], |r| {
        let bc: String = r.get(4)?; let tp: String = r.get(6)?; let ir: Option<String> = r.get(7)?;
        Ok(Project { id:r.get(0)?, name:r.get(1)?, root_path:r.get(2)?, stack_type:r.get(3)?,
            build_config: serde_json::from_str(&bc).unwrap_or(json!({})), backup_location: r.get::<_,Option<String>>(9)?.unwrap_or_else(|| "local".into()), dep_strategy:r.get(5)?,
            tool_paths: serde_json::from_str(&tp).unwrap_or(json!({})), infer_result: ir.and_then(|s| serde_json::from_str(&s).ok()), created_at:r.get(8)? })
    }).context("project not found")
}
fn load_server(db: &rusqlite::Connection, id: &str) -> Result<Server> {
    db.query_row("SELECT id,name,host,port,username,auth_type,credential_ref,host_key_fp,last_test_at,last_test_ok,created_at FROM server WHERE id=?1", params![id], |r| {
        Ok(Server { id:r.get(0)?, name:r.get(1)?, host:r.get(2)?, port:r.get(3)?, username:r.get(4)?, auth_type:r.get(5)?, credential_ref:r.get(6)?, host_key_fp:r.get(7)?, last_test_at:r.get(8)?, last_test_ok:r.get::<_,Option<i64>>(9)?.map(|v|v!=0), created_at:r.get(10)? })
    }).context("server not found")
}
fn load_target(db: &rusqlite::Connection, id: &str) -> Result<Target> {
    db.query_row("SELECT id,project_id,server_id,name,remote_dir,deploy_mode,env_tag,post_commands,current_release_id,last_deploy_at,created_at,build_config,backup_location,sub_project_id FROM target WHERE id=?1", params![id], |r| {
        let pc: String = r.get(7)?;
        let bc: String = r.get(11)?;
        Ok(Target { id:r.get(0)?, project_id:r.get(1)?, server_id:r.get(2)?, name:r.get(3)?, remote_dir:r.get(4)?, deploy_mode:r.get(5)?, env_tag:r.get(6)?, post_commands: serde_json::from_str(&pc).unwrap_or_default(), build_config: serde_json::from_str(&bc).unwrap_or(json!({})), backup_location: r.get::<_,Option<String>>(12)?.unwrap_or_default(), sub_project_id: r.get::<_,Option<String>>(13)?, current_release_id:r.get(8)?, last_deploy_at:r.get(9)?, created_at:r.get(10)? })
    }).context("target not found")
}

fn init_steps() -> Value {
    json!({
        "precheck": {"status":"pending"}, "build":{"status":"pending"}, "pack":{"status":"pending"},
        "backup":{"status":"pending"}, "upload":{"status":"pending"}, "switch":{"status":"pending"},
        "postAction":{"status":"pending"}, "done":{"status":"pending"}
    })
}


fn step_order_current(steps: &Value) -> Option<String> {
    for k in ["precheck","build","pack","backup","upload","switch","postAction","done"] {
        if steps.get(k).and_then(|v| v.get("status")).and_then(|s| s.as_str()) == Some("running") {
            return Some(k.to_string());
        }
    }
    None
}
fn update_run_steps(app: &AppHandle, run_id: &str, steps: &Value, status: &str, current: Option<&str>, err_code: Option<&str>, err_msg: Option<&str>, finished: bool) {
    if let Ok(db) = app.state::<AppState>().db.lock() {
        let _ = db.execute("UPDATE deploy_run SET steps=?1,status=?2,current_step=?3,error_code=COALESCE(?4,error_code),error_message=COALESCE(?5,error_message),finished_at=CASE WHEN ?6 THEN ?7 ELSE finished_at END WHERE id=?8",
            params![serde_json::to_string(steps).unwrap_or("{}".into()), status, current, err_code, err_msg, finished, now_ms(), run_id]);
    }
}

fn mark_step(ctx: &Ctx, steps: &mut Value, key: &str, status: &str, message: &str, elapsed: Option<i64>) {
    steps[key] = json!({"status": status, "elapsedMs": elapsed, "message": message});
    let run_status = if status == "failed" { "FAILED" } else { "RUNNING" };
    update_run_steps(&ctx.app, &ctx.run.id, steps, run_status, Some(key), None, None, false);
    emit(ctx, LdpEvent { event_type: "step".into(), step: Some(key.into()), status: Some(status.into()), message: Some(message.into()), elapsed_ms: elapsed, mode: Some(ctx.run.run_type.clone()), ..Default::default() });
}

fn is_aborted(ctx: &Ctx) -> bool { *ctx.abort_rx.borrow() }

/// 从错误信息里抽出真实错误码（如 `LDP-0202`）；没有错误码时返回 None。
/// 拦截「LDP-9999 兜底」只用于用户完全看不到错误码的场景。
fn error_code_of(msg: &str) -> Option<String> {
    let idx = msg.find("LDP-")?;
    let digits: String = msg[idx + 4..].chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() == 4 { Some(format!("LDP-{digits}")) } else { None }
}

/// 流水线外的兜底落库：只在运行还没有终态（finished_at IS NULL）时写入，
/// 避免把 execute 已写好的 ABORTED 覆盖成 FAILED，也避免前端收到两次提示。
fn record_pipeline_failure(app: &AppHandle, run_id: &str, msg: &str) {
    let aborted = msg.contains("ABORTED");
    let status = if aborted { "ABORTED" } else { "FAILED" };
    let code = if aborted { None } else { Some(error_code_of(msg).unwrap_or_else(|| "LDP-9999".into())) };
    let updated = match app.state::<AppState>().db.lock() {
        Ok(db) => db.execute(
            "UPDATE deploy_run SET status=?1,error_code=COALESCE(?2,error_code),error_message=?3,finished_at=?4 WHERE id=?5 AND finished_at IS NULL",
            params![status, code, msg, now_ms(), run_id],
        ).unwrap_or(0),
        Err(_) => 0,
    };
    if updated > 0 {
        let _ = app.emit("ldp://run-event", LdpEvent { event_type:"error".into(), run_id: run_id.to_string(), status: Some(status.into()), message: Some(msg.to_string()), error_code: code, ..Default::default() });
    }
}

pub async fn start_deploy(app: AppHandle, state: &AppState, project_id: String, target_id: String, opts: Value) -> Result<DeployRun> {
    let skip_build = opts.get("skipBuild").and_then(|v| v.as_bool()).unwrap_or(false);
    let skip_install = opts.get("skipInstall").and_then(|v| v.as_bool()).unwrap_or(false);
    let run = create_run(state, &project_id, &target_id, "deploy", None, None)?;
    let app2 = app.clone();
    let run_id = run.id.clone();
    tokio::spawn(async move {
        let state = app2.state::<AppState>();
        let res = execute(app2.clone(), state.inner(), run_id.clone(), false, None, skip_build, skip_install).await;
        if let Err(e) = res {
            // execute 内部已经写过失败状态与错误事件；这里只为“进入流水线前”就失败的情况兜底，
            // 避免同一次失败在前端弹两次提示。
            record_pipeline_failure(&app2, &run_id, &e.to_string());
        }
    });
    Ok(run)
}

pub async fn start_rollback(app: AppHandle, state: &AppState, release_id: String, target_id: String) -> Result<DeployRun> {
    let (from, project_id) = {
        let db = state.db.lock().map_err(|e| anyhow!(e.to_string()))?;
        let t: Target = load_target(&db, &target_id)?;
        let r: Release = db.query_row("SELECT id,project_id,target_id,version,artifact_path,size_bytes,status,created_at,deploy_run_id,location FROM release WHERE id=?1", params![release_id], |r| {
            Ok(Release { id:r.get(0)?, project_id:r.get(1)?, target_id:r.get(2)?, version:r.get(3)?, artifact_path:r.get(4)?, size_bytes:r.get(5)?, status:r.get(6)?, location:r.get::<_,Option<String>>(9)?.unwrap_or_else(|| "local".into()), created_at:r.get(7)?, deploy_run_id:r.get(8)? })
        }).context("release not found")?;
        if t.current_release_id.as_deref() == Some(&release_id) { return Err(anyhow!("LDP-0503: 该版本已是当前线上版本，无需回滚")); }
        if r.status != "AVAILABLE" { return Err(anyhow!("LDP-0501: 该版本已不可用，无法回滚")); }
        (t.current_release_id.clone(), r.project_id)
    };
    let run = create_run(state, &project_id, &target_id, "rollback", from, Some(release_id.clone()))?;
    let app2 = app.clone();
    let run_id = run.id.clone();
    tokio::spawn(async move {
        let state = app2.state::<AppState>();
        let res = execute(app2.clone(), state.inner(), run_id.clone(), true, Some(release_id), false, true).await;
        if let Err(e) = res {
            record_pipeline_failure(&app2, &run_id, &e.to_string());
        }
    });
    Ok(run)
}

/// 共享安装：在项目根目录只执行一次安装命令（一键部署勾选“仓库共享安装”时使用），
/// 之后各目标带 `skipInstall` 发起，避免重复安装。
pub async fn run_install_once(state: &AppState, project_id: &str) -> Result<String> {
    let project = {
        let db = state.db.lock().map_err(|e| anyhow!(e.to_string()))?;
        load_project(&db, project_id)?
    };
    let eff = effective_build(&project, None, None);
    let cmd = eff.install_cmd.trim().to_string();
    if cmd.is_empty() {
        return Ok(String::new());
    }
    let mut c = shell_command(&cmd, &project.root_path)?;
    let out = c.output().await.context("spawn install shell")?;
    if !out.status.success() {
        return Err(anyhow!("LDP-0202: 共享安装失败: {cmd}{}", tail_lines(&out, 20)));
    }
    Ok(cmd)
}

fn tail_lines(out: &std::process::Output, n: usize) -> String {
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return String::new();
    }
    let start = lines.len().saturating_sub(n);
    format!("\n{}", lines[start..].join("\n"))
}

fn create_run(state: &AppState, project_id: &str, target_id: &str, run_type: &str, from: Option<String>, to: Option<String>) -> Result<DeployRun> {
    let db = state.db.lock().map_err(|e| anyhow!(e.to_string()))?;
    let _project: Project = load_project(&db, project_id)?;
    let _target: Target = load_target(&db, target_id)?;
    let run_id = new_id("run");
    let log_path = state.logs_dir().join(format!("{run_id}.ndjson")).to_string_lossy().to_string();
    let steps = init_steps();
    let run = DeployRun { id: run_id.clone(), project_id: project_id.into(), target_id: target_id.into(), run_type: run_type.into(), from_release_id: from, to_release_id: to, release_id: None, status: "CREATED".into(), current_step: None, error_code: None, error_message: None, started_at: now_ms(), finished_at: None, log_path: log_path.clone(), steps: steps.clone() };
    db.execute("INSERT INTO deploy_run(id,project_id,target_id,type,from_release_id,to_release_id,release_id,status,current_step,error_code,error_message,started_at,finished_at,log_path,steps) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
        params![run.id, run.project_id, run.target_id, run.run_type, run.from_release_id, run.to_release_id, run.release_id, run.status, run.current_step, run.error_code, run.error_message, run.started_at, run.finished_at, run.log_path, serde_json::to_string(&steps)?])?;
    Ok(run)
}

async fn execute(app: AppHandle, state: &AppState, run_id: String, is_rollback: bool, rollback_release_id: Option<String>, skip_build: bool, skip_install: bool) -> Result<()> {
    let (project, server, target, settings, run) = {
        let db = state.db.lock().map_err(|e| anyhow!(e.to_string()))?;
        let run: DeployRun = db.query_row("SELECT id,project_id,target_id,type,from_release_id,to_release_id,release_id,status,current_step,error_code,error_message,started_at,finished_at,log_path,steps FROM deploy_run WHERE id=?1", params![run_id], |r| {
            let steps: String = r.get("steps")?; Ok(DeployRun { id:r.get(0)?, project_id:r.get(1)?, target_id:r.get(2)?, run_type:r.get(3)?, from_release_id:r.get(4)?, to_release_id:r.get(5)?, release_id:r.get(6)?, status:r.get(7)?, current_step:r.get(8)?, error_code:r.get(9)?, error_message:r.get(10)?, started_at:r.get(11)?, finished_at:r.get(12)?, log_path:r.get(13)?, steps: serde_json::from_str(&steps).unwrap_or(json!({})) })
        })?;
        let project = load_project(&db, &run.project_id)?;
        let target = load_target(&db, &run.target_id)?;
        let server = load_server(&db, &target.server_id)?;
        let settings = read_settings(&db, &state.app_dir);
        (project, server, target, settings, run)
    };
    let log_file = PathBuf::from(&run.log_path);
    let (abort_tx, abort_rx) = watch::channel(false);
    {
        let mut runs = state.runs.lock().await;
        runs.insert(run_id.clone(), RunHandle { abort: abort_tx });
    }
        let sub: Option<SubProject> = match &target.sub_project_id {
        Some(sid) => {
            let db = state.db.lock().map_err(|e| anyhow!(e.to_string()))?;
            db.query_row("SELECT id,project_id,path,name,stack_type,build_config,infer_result,created_at FROM sub_project WHERE id=?1", params![sid], |r| {
                let stack_type: String = r.get(4)?; let bc: String = r.get(5)?; let ir: Option<String> = r.get(6)?;
                Ok(SubProject { id:r.get(0)?, project_id:r.get(1)?, path:r.get(2)?, name:r.get(3)?, stack_type,
                    build_config: serde_json::from_str(&bc).unwrap_or(json!({})),
                    infer_result: ir.and_then(|s| serde_json::from_str(&s).ok()), created_at:r.get(7)?, ignored:false })
            }).ok()
        }
        None => None,
    };
    let ctx = Ctx { app: app.clone(), app_dir: state.app_dir.clone(), run: run.clone(), project, server, target, sub, settings, abort_rx, log_file, caches_dir: state.caches_dir(), skip_install };
    let mut steps = init_steps();

    let result = run_pipeline(&ctx, &mut steps, is_rollback, rollback_release_id, skip_build).await;
    {
        let mut runs = state.runs.lock().await;
        runs.remove(&run_id);
    }
    match result {
        Ok(release_id) => {
            steps["done"] = json!({"status":"success","elapsedMs": now_ms()-ctx.run.started_at});
            update_run_steps(&ctx.app, &run_id, &steps, "SUCCESS", Some("done"), None, None, true);
            let to_rel = release_id.clone();
            if let Ok(db) = state.db.lock() {
                let _ = db.execute("UPDATE deploy_run SET release_id=?1, to_release_id=COALESCE(to_release_id, ?1) WHERE id=?2", params![to_rel, run_id]);
            }
            emit(&ctx, LdpEvent { event_type:"result".into(), status: Some("SUCCESS".into()), release_id, mode: Some(ctx.run.run_type.clone()), from_release_id: ctx.run.from_release_id.clone(), to_release_id: to_rel, ..Default::default() });
            Ok(())
        }
        Err(e) => {
            let msg = e.to_string();
            let aborted = msg.contains("ABORTED") || is_aborted(&ctx);
            let status = if aborted { "ABORTED" } else { "FAILED" };
            // 中止不是错误：不写错误码，状态用 ABORTED；真实失败则透传具体错误码（LDP-9999 只做兜底）
            let code = if aborted { None } else { Some(error_code_of(&msg).unwrap_or_else(|| "LDP-9999".into())) };
            let cur = step_order_current(&steps);
            if let Some(ref k) = cur {
                steps[k] = json!({"status": if aborted { "aborted" } else { "failed" }, "message": msg});
            }
            update_run_steps(&ctx.app, &run_id, &steps, status, cur.as_deref(), code.as_deref(), Some(&msg), true);
            emit(&ctx, LdpEvent { event_type:"error".into(), step: cur, status: Some(status.into()), message: Some(msg.clone()), error_code: code, mode: Some(ctx.run.run_type.clone()), ..Default::default() });
            Err(anyhow!(msg))
        }
    }
}

async fn run_pipeline(ctx: &Ctx, steps: &mut Value, is_rollback: bool, rollback_release_id: Option<String>, skip_build: bool) -> Result<Option<String>> {
    if is_aborted(ctx) { return Err(anyhow!("ABORTED")); }
    // PRECHECK
    let t0 = Instant::now();
    mark_step(ctx, steps, "precheck", "running", "检查本地与远端环境", None);
    if is_aborted(ctx) { return Err(anyhow!("ABORTED")); }
    ssh::precheck(ctx).await?;
    mark_step(ctx, steps, "precheck", "success", "预检通过", Some(t0.elapsed().as_millis() as i64));

    let artifact: PathBuf;
    let version: String;
    let release_id: String;

    if is_rollback {
        mark_step(ctx, steps, "build", "skipped", "回滚：跳过构建", Some(0));
        let rid = rollback_release_id.ok_or_else(|| anyhow!("missing rollback release"))?;
        let (path, ver, loc): (String, String, String) = {
            let state = ctx.app.state::<AppState>();
            let db = state.db.lock().map_err(|e| anyhow!(e.to_string()))?;
            db.query_row("SELECT artifact_path,version,location FROM release WHERE id=?1", params![rid], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_,Option<String>>(2)?.unwrap_or_else(|| "local".into())))).context("release not found")?
        };
        version = ver;
        release_id = rid;
        let mut local = PathBuf::from(&path);
        if !local.exists() && loc == "remote" {
            // 版本包存在线上目标目录，先下载到本地临时目录再回滚
            mark_step(ctx, steps, "pack", "running", "从线上目录下载版本包", None);
            let file_name = local.file_name().and_then(|s| s.to_str()).unwrap_or("artifact.tar.gz").to_string();
            local = ssh::download_artifact(ctx, &path, &file_name).await?;
            emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some(format!("已下载线上版本包 -> {}", local.display())), ..Default::default() });
            mark_step(ctx, steps, "pack", "success", "版本包已就绪", Some(0));
        } else {
            mark_step(ctx, steps, "pack", "skipped", "回滚：直接使用本地版本包", Some(0));
        }
        artifact = local;
        if !artifact.exists() { return Err(anyhow!("LDP-0501: 回滚版本文件不存在（可能已被清理）")); }
    } else {
        // BUILD
        if skip_build {
            mark_step(ctx, steps, "build", "skipped", "跳过构建：直接使用已有产物", Some(0));
            emit(ctx, LdpEvent { event_type: "log".into(), level: Some("warn".into()), log: Some("已跳过构建，直接打包现有产物。".into()), ..Default::default() });
        } else {
            let t1 = Instant::now();
            mark_step(ctx, steps, "build", "running", "执行构建命令", None);
            run_build(ctx).await?;
            mark_step(ctx, steps, "build", "success", "构建完成", Some(t1.elapsed().as_millis() as i64));
        }

        // PACK
        let t2 = Instant::now();
        mark_step(ctx, steps, "pack", "running", "校验产物并打包", None);
        let (artifact_path, ver) = pack_artifact(ctx)?;
        artifact = artifact_path;
        version = ver;
        release_id = new_id("rel");
        mark_step(ctx, steps, "pack", "success", "打包完成", Some(t2.elapsed().as_millis() as i64));
    }

    if is_aborted(ctx) { return Err(anyhow!("ABORTED")); }
    // BACKUP：备份只保留在本地/线上版本包，不再在远端目录生成备份子目录
    mark_step(ctx, steps, "backup", "skipped", "备份即版本包（本地或线上目录），无需远端备份目录", Some(0));

    if is_aborted(ctx) { return Err(anyhow!("ABORTED")); }
    // UPLOAD
    let t4 = Instant::now();
    mark_step(ctx, steps, "upload", "running", "上传产物包", None);
    let remote_tmp = ssh::upload_artifact(ctx, &artifact).await?;
    mark_step(ctx, steps, "upload", "success", "上传完成", Some(t4.elapsed().as_millis() as i64));

    if is_aborted(ctx) { return Err(anyhow!("ABORTED")); }
    // SWITCH：直接解压到目标目录本身
    // 备份位置：目标设置优先，留空继承项目设置
    let backup_location = if ctx.target.backup_location.is_empty() { ctx.project.backup_location.as_str() } else { ctx.target.backup_location.as_str() };
    let backup_remote = backup_location == "remote" && !is_rollback;
    let t5 = Instant::now();
    mark_step(ctx, steps, "switch", "running", "解压部署到目标目录", None);
    ssh::switch_remote(ctx, &remote_tmp, &version, backup_remote).await?;
    mark_step(ctx, steps, "switch", "success", "切换完成", Some(t5.elapsed().as_millis() as i64));

    if is_aborted(ctx) { return Err(anyhow!("ABORTED")); }
    // POST ACTION
    let t6 = Instant::now();
    mark_step(ctx, steps, "postAction", "running", "执行后置命令", None);
    ssh::run_post_commands(ctx).await?;
    mark_step(ctx, steps, "postAction", "success", "后置命令完成", Some(t6.elapsed().as_millis() as i64));

    // persist release & target current
    let size = fs::metadata(&artifact).map(|m| m.len() as i64).unwrap_or(0);
    // 记录里的路径：线上备份 -> 远端目录里的版本包；本地备份 -> 本地版本库文件
    let release_path = if backup_remote {
        format!("{}/{}.tar.gz", ctx.target.remote_dir.trim_end_matches('/'), version)
    } else {
        artifact.to_string_lossy().to_string()
    };
    {
        let state = ctx.app.state::<AppState>();
        let db = state.db.lock().map_err(|e| anyhow!(e.to_string()))?;
        if !is_rollback {
            db.execute("INSERT INTO release(id,project_id,target_id,version,artifact_path,size_bytes,status,location,created_at,deploy_run_id) VALUES(?1,?2,?3,?4,?5,?6,'AVAILABLE',?7,?8,?9)",
                params![release_id, ctx.project.id, ctx.target.id, version, release_path, size, if backup_remote { "remote" } else { "local" }, now_ms(), ctx.run.id])?;
        }
        db.execute("UPDATE target SET current_release_id=?1, last_deploy_at=?2 WHERE id=?3", params![release_id, now_ms(), ctx.target.id])?;
        db.execute("UPDATE deploy_run SET release_id=?1, to_release_id=COALESCE(to_release_id, ?1) WHERE id=?2", params![release_id, ctx.run.id])?;
    }

    if backup_remote {
        // 线上备份：本地临时包已上传完成，删除本地临时文件；并按保留数清理线上旧版本包
        let _ = fs::remove_file(&artifact);
        let _ = ssh::cleanup_remote_archives(ctx).await;
    }

    // retention cleanup
    if ctx.settings.auto_cleanup && !backup_remote {
        let _ = cleanup_old_releases(&ctx);
    }

    Ok(Some(release_id))
}

fn cleanup_old_releases(ctx: &Ctx) -> Result<()> {
    let keep = ctx.settings.keep_releases.max(1);
    let state = ctx.app.state::<AppState>();
    let db = state.db.lock().map_err(|e| anyhow!(e.to_string()))?;
    let current: Option<String> = db.query_row("SELECT current_release_id FROM target WHERE id=?1", params![ctx.target.id], |r| r.get(0)).ok().flatten();
    let mut stmt = db.prepare("SELECT id, artifact_path FROM release WHERE project_id=?1 AND target_id=?2 AND status='AVAILABLE' ORDER BY created_at DESC")?;
    let rows = stmt.query_map(params![ctx.project.id, ctx.target.id], |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?)))?;
    let all: Vec<(String,String)> = rows.flatten().collect();
    let mut kept = 0i64;
    for (id, path) in all {
        if Some(&id) == current.as_ref() { kept += 1; continue; }
        if kept < keep { kept += 1; continue; }
        let _ = std::fs::remove_file(&path);
        let _ = db.execute("UPDATE release SET status='DELETED' WHERE id=?1", params![id]);
    }
    Ok(())
}

/// 构建/打包的基准目录：有子项目时是「项目根 + 子项目路径」，否则是项目根。
/// 子项目的构建命令与产物路径都相对这个目录，和子项目自己识别出来的配置保持一致。
pub(crate) fn build_base_dir(root: &str, sub: Option<&SubProject>) -> PathBuf {
    let root_path = PathBuf::from(root);
    match sub {
        Some(s) if !s.path.trim().trim_matches('/').is_empty() => root_path.join(s.path.trim().trim_matches('/')),
        _ => root_path,
    }
}

/// 产物目录：与构建命令使用同一个基准目录解析（`.` 或空表示基准目录本身）。
fn artifact_dir_in(base: &Path, artifact_rel: &str) -> PathBuf {
    let rel = artifact_rel.trim();
    if rel.is_empty() || rel == "." { base.to_path_buf() } else { base.join(rel) }
}

/// 包管理器自带的子命令，不是 package.json 里的脚本，校验时直接跳过。
const PM_BUILTINS: &[&str] = &[
    "install", "i", "ci", "add", "remove", "rm", "uninstall", "update", "up", "upgrade",
    "import", "link", "unlink", "prune", "dedupe", "why", "list", "ls", "ll", "la", "outdated",
    "audit", "publish", "pack", "init", "create", "exec", "dlx", "patch", "rebuild", "store",
    "config", "bin", "root", "licenses", "doctor", "setup", "env", "server", "info", "view",
    "search", "login", "logout", "whoami", "dist-tag", "owner", "access", "team", "org", "hook",
    "cache", "workspace", "workspaces", "recursive", "test", "start", "stop", "restart", "deploy",
];

/// 部署前预检：`<pm> run <script>`（或 pnpm/yarn/bun 的简写）在当前工作目录的
/// package.json 里是否有对应脚本。返回 None 表示无法判断或脚本存在。
/// 只做“明显配错”的提示，不改变部署结果。
pub(crate) fn check_build_script(cwd: &str, cmd: &str) -> Option<String> {
    let tokens: Vec<&str> = cmd.split_whitespace().collect();
    let pm = *tokens.first()?;
    if !matches!(pm, "npm" | "pnpm" | "yarn" | "bun") {
        return None;
    }
    let next = *tokens.get(1)?;
    let script = match next {
        "run" | "run-script" => *tokens.get(2)?,
        t if pm != "npm" && !t.starts_with('-') && !PM_BUILTINS.contains(&t) => t,
        _ => return None,
    };
    if script.starts_with('-') {
        return None;
    }
    let text = fs::read_to_string(Path::new(cwd).join("package.json")).ok()?;
    let pkg: Value = serde_json::from_str(&text).ok()?;
    let has = pkg.get("scripts").and_then(|s| s.as_object()).map(|m| m.contains_key(script)).unwrap_or(false);
    if has {
        None
    } else {
        Some(format!("工作目录 {cwd} 的 package.json 没有 `{script}` 脚本，命令 `{cmd}` 会直接失败"))
    }
}

/// 部署前对多个目标做构建命令预检；只返回能确定“脚本不存在”的目标。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildWarning {
    pub target_id: String,
    pub target_name: String,
    pub message: String,
}

fn load_sub_project(db: &rusqlite::Connection, id: &str) -> Option<SubProject> {
    db.query_row("SELECT id,project_id,path,name,stack_type,build_config,infer_result,created_at FROM sub_project WHERE id=?1", params![id], |r| {
        let bc: String = r.get(5)?;
        let ir: Option<String> = r.get(6)?;
        Ok(SubProject {
            id: r.get(0)?, project_id: r.get(1)?, path: r.get(2)?, name: r.get(3)?, stack_type: r.get(4)?,
            build_config: serde_json::from_str(&bc).unwrap_or(json!({})),
            infer_result: ir.and_then(|s| serde_json::from_str(&s).ok()),
            created_at: r.get(7)?, ignored: false,
        })
    }).ok()
}

pub fn check_target_build_cmds(state: &AppState, project_id: &str, target_ids: &[String]) -> Result<Vec<BuildWarning>> {
    let db = state.db.lock().map_err(|e| anyhow!(e.to_string()))?;
    let project = load_project(&db, project_id)?;
    let mut out = Vec::new();
    for tid in target_ids {
        let Ok(target) = load_target(&db, tid) else { continue };
        let sub = target.sub_project_id.as_deref().and_then(|sid| load_sub_project(&db, sid));
        let eff = effective_build(&project, sub.as_ref(), Some(&target));
        if eff.build_cmd.trim().is_empty() {
            continue;
        }
        let cwd = build_base_dir(&project.root_path, sub.as_ref());
        if let Some(message) = check_build_script(&cwd.to_string_lossy(), &eff.build_cmd) {
            out.push(BuildWarning { target_id: target.id.clone(), target_name: target.name.clone(), message });
        }
    }
    Ok(out)
}

async fn run_build(ctx: &Ctx) -> Result<()> {
    let eff = effective_build(&ctx.project, ctx.sub.as_ref(), Some(&ctx.target));
    let cwd = build_base_dir(&ctx.project.root_path, ctx.sub.as_ref()).to_string_lossy().to_string();
    if ctx.sub.is_some() {
        emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some(format!("构建工作目录: {cwd}")), ..Default::default() });
    }

    if eff.install_cmd.is_empty() {
        emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some("无安装步骤，跳过依赖安装。".into()), ..Default::default() });
    } else if ctx.skip_install {
        emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some("一键部署已选择共享安装，本次跳过依赖安装。".into()), ..Default::default() });
    } else if eff.run_install {
        run_step_cmd(ctx, &eff.install_cmd, &cwd, "安装").await?;
    } else {
        emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some("已跳过安装命令（使用本地已有依赖）。".into()), ..Default::default() });
    }

    if eff.build_cmd.is_empty() {
        return Err(anyhow!("LDP-0203: 未配置构建命令，请在项目或目标中填写"));
    }
    // 命令明显配错时先给出提醒，日志里能看到原因（仍按用户配置执行）
    if let Some(w) = check_build_script(&cwd, &eff.build_cmd) {
        emit(ctx, LdpEvent { event_type:"log".into(), level: Some("warn".into()), log: Some(w), ..Default::default() });
    }
    run_step_cmd(ctx, &eff.build_cmd, &cwd, "构建").await?;
    Ok(())
}

async fn run_step_cmd(ctx: &Ctx, cmd: &str, cwd: &str, kind: &str) -> Result<()> {
    emit(ctx, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some(format!("$ {cmd}")), ..Default::default() });
    let status = run_shell(cmd, cwd, ctx).await?;
    if !status.success() { return Err(anyhow!("LDP-0202: {kind}命令失败: {cmd}")); }
    Ok(())
}

/// GUI apps on macOS inherit a minimal PATH, so tools installed via nvm,
/// Homebrew, volta, pnpm, ... are not found. Build a practical PATH once.
#[cfg(target_os = "macos")]
fn shell_path() -> &'static str {
    static PATH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let mut dirs: Vec<String> = Vec::new();
        if let Ok(p) = std::env::var("PATH") {
            dirs.extend(p.split(':').map(|s| s.to_string()));
        }
        for d in ["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"] {
            dirs.push(d.to_string());
        }
        if let Some(h) = dirs::home_dir() {
            for rel in [".volta/bin", ".bun/bin", ".cargo/bin", ".local/bin", "Library/pnpm", ".local/share/pnpm", ".asdf/shims", ".local/share/mise/shims"] {
                dirs.push(h.join(rel).to_string_lossy().to_string());
            }
            if let Ok(rd) = std::fs::read_dir(h.join(".nvm/versions/node")) {
                for e in rd.flatten() {
                    dirs.push(e.path().join("bin").to_string_lossy().to_string());
                }
            }
            if let Ok(rd) = std::fs::read_dir(h.join(".local/share/fnm/node-versions")) {
                for e in rd.flatten() {
                    dirs.push(e.path().join("installation/bin").to_string_lossy().to_string());
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        dirs.retain(|d| !d.is_empty() && seen.insert(d.clone()));
        dirs.join(":")
    })
}

/// 构造一个在工作目录里执行命令的 shell（macOS 补齐 GUI 缺失的 PATH，Linux 用 sh，Windows 用 cmd）。
fn shell_command(cmd: &str, cwd: &str) -> Result<Command> {
    if !Path::new(cwd).is_dir() {
        return Err(anyhow!("LDP-0201: 构建目录不存在: {cwd}"));
    }
    #[cfg(target_os = "macos")]
    let mut c = {
        let mut c = Command::new("sh");
        c.arg("-lc").arg(cmd).current_dir(cwd).env("PATH", shell_path());
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut c = {
        let mut c = Command::new("sh");
        c.arg("-lc").arg(cmd).current_dir(cwd);
        c
    };
    #[cfg(windows)]
    let mut c = {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(cmd).current_dir(cwd);
        c
    };
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    Ok(c)
}

async fn run_shell(cmd: &str, cwd: &str, ctx: &Ctx) -> Result<std::process::ExitStatus> {
    let mut c = shell_command(cmd, cwd)?;
    let mut child = c.spawn().context("spawn shell")?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let ctx1 = ctx.clone(); let ctx2 = ctx.clone();
    let t1 = tokio::spawn(async move {
        if let Some(out) = stdout { let mut lines = BufReader::new(out).lines(); while let Ok(Some(line)) = lines.next_line().await { emit(&ctx1, LdpEvent { event_type:"log".into(), level: Some("info".into()), log: Some(line), ..Default::default() }); } }
    });
    let t2 = tokio::spawn(async move {
        if let Some(out) = stderr { let mut lines = BufReader::new(out).lines(); while let Ok(Some(line)) = lines.next_line().await { emit(&ctx2, LdpEvent { event_type:"log".into(), level: Some("warn".into()), log: Some(line), ..Default::default() }); } }
    });
    let status = loop {
        if is_aborted(ctx) { let _ = child.kill().await; return Err(anyhow!("ABORTED")); }
        if let Some(s) = child.try_wait()? { break s; }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    };
    let _ = t1.await; let _ = t2.await;
    Ok(status)
}

/// Turn an arbitrary name into a safe single path component.
fn safe_component(name: &str) -> Option<String> {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if (c as u32) < 0x20 => '_',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches('.').trim().to_string();
    let meaningless = cleaned.is_empty() || cleaned == "." || cleaned == ".." || cleaned.chars().all(|c| c == '_');
    if meaningless { None } else { Some(cleaned) }
}

fn pack_artifact(ctx: &Ctx) -> Result<(PathBuf, String)> {
    let eff = effective_build(&ctx.project, ctx.sub.as_ref(), Some(&ctx.target));
    let artifact_rel = eff.artifact_path.trim();
    if artifact_rel.is_empty() {
        return Err(anyhow!("LDP-0204: 请先配置产物路径（如 dist），可在项目详情中重新识别或手动填写"));
    }
    let root = Path::new(&ctx.project.root_path);
    let base = build_base_dir(&ctx.project.root_path, ctx.sub.as_ref());
    let mut artifact_dir = artifact_dir_in(&base, artifact_rel);
    // 兼容旧配置：子项目产物路径曾经按项目根解析过，子项目基准下找不到时再按项目根找一次。
    if !artifact_dir.exists() && ctx.sub.is_some() {
        let legacy = artifact_dir_in(root, artifact_rel);
        if legacy.exists() {
            emit(ctx, LdpEvent { event_type:"log".into(), level: Some("warn".into()), log: Some(format!("产物路径 {} 按子项目未找到，回退按项目根解析 -> {}", artifact_rel, legacy.display())), ..Default::default() });
            artifact_dir = legacy;
        }
    }
    if !artifact_dir.exists() { return Err(anyhow!("LDP-0204: 产物路径不存在: {}", artifact_dir.display())); }
    let mut has_any = false;
    if artifact_dir.is_dir() { for e in fs::read_dir(&artifact_dir)? { e?; has_any = true; break; } } else { has_any = true; }
    if !has_any { return Err(anyhow!("LDP-0204: 产物目录为空: {}", artifact_dir.display())); }

    let releases_base = if ctx.settings.release_dir.trim().is_empty() { ctx.app_dir.join("releases") } else { PathBuf::from(&ctx.settings.release_dir) };
    // 本地归档结构：日期 / 项目名称 / 环境 / 压缩包
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let env_label = match ctx.target.env_tag.as_str() {
        "prod" => "生产",
        "preview" => "预览",
        _ => "测试",
    };
    let project_dir = safe_component(&ctx.project.name).unwrap_or_else(|| ctx.project.id.clone());
    let releases_dir = if let Some(sub) = &ctx.sub {
        let sub_dir = safe_component(&sub.name).unwrap_or_else(|| sub.path.split('/').filter(|p| !p.is_empty()).next_back().unwrap_or("sub").to_string());
        releases_base.join(&date).join(&project_dir).join(sub_dir).join(env_label)
    } else {
        releases_base.join(&date).join(&project_dir).join(env_label)
    };
    fs::create_dir_all(&releases_dir)?;
    let version = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let out = releases_dir.join(format!("{version}.tar.gz"));
    let tar_gz = fs::File::create(&out)?;
    let enc = flate2::write::GzEncoder::new(tar_gz, flate2::Compression::default());
    let mut tar = tar::Builder::new(enc);
    let _base = if artifact_dir.is_dir() { artifact_dir.clone() } else { artifact_dir.parent().unwrap_or(root).to_path_buf() };
    fn add_path(tar: &mut tar::Builder<flate2::write::GzEncoder<fs::File>>, p: &Path, base: &Path) -> Result<()> {
        let rel = p.strip_prefix(base).unwrap_or(p);
        if rel.as_os_str().is_empty() { return Ok(()); }
        let name = rel.to_string_lossy();
        if name == ".git" || name.ends_with("/.git") || name.ends_with(".DS_Store") || name == "node_modules" || name.ends_with("/node_modules") { return Ok(()); }
        if p.is_dir() {
            tar.append_dir(rel, p)?;
            for e in fs::read_dir(p)? { add_path(tar, &e?.path(), base)?; }
        } else {
            tar.append_path_with_name(p, rel)?;
        }
        Ok(())
    }
    if artifact_dir.is_dir() { for e in fs::read_dir(&artifact_dir)? { add_path(&mut tar, &e?.path(), &artifact_dir)?; } }
    else { tar.append_path_with_name(&artifact_dir, artifact_dir.file_name().unwrap())?; }
    tar.finish()?;
    Ok((out, version))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sub_project(path: &str) -> SubProject {
        SubProject { id: "sub1".into(), project_id: "p1".into(), path: path.into(), name: "web".into(), stack_type: "vue".into(), build_config: json!({}), infer_result: None, created_at: 0, ignored: false }
    }

    #[test]
    fn build_base_is_root_without_sub_project() {
        let dir = std::env::temp_dir().join("ldp-test-rootsub-root-only");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dist")).unwrap();
        let root = dir.to_string_lossy().to_string();
        // 无子项目：cwd = 项目根，产物按项目根解析
        assert_eq!(build_base_dir(&root, None), dir);
        assert_eq!(artifact_dir_in(&build_base_dir(&root, None), "dist"), dir.join("dist"));
        // "." 表示基准目录本身
        assert_eq!(artifact_dir_in(&build_base_dir(&root, None), "."), dir);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn build_base_joins_sub_project_path() {
        let dir = std::env::temp_dir().join("ldp-test-rootsub-with-sub");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("apps/web/dist")).unwrap();
        let root = dir.to_string_lossy().to_string();
        let sub = sub_project("apps/web");
        // 有子项目：cwd = root + 子项目路径，产物按同一路径解析
        let base = build_base_dir(&root, Some(&sub));
        assert_eq!(base, dir.join("apps/web"));
        assert_eq!(artifact_dir_in(&base, "dist"), dir.join("apps/web/dist"));
        // 子项目路径带首尾斜杠时仍落在同一目录
        let sub_slash = sub_project("/apps/web/");
        assert_eq!(build_base_dir(&root, Some(&sub_slash)), dir.join("apps/web"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn error_code_is_taken_from_message() {
        assert_eq!(error_code_of("LDP-0202: 构建命令失败: pnpm build").as_deref(), Some("LDP-0202"));
        assert_eq!(error_code_of("上传失败 LDP-0303: 超时").as_deref(), Some("LDP-0303"));
        assert_eq!(error_code_of("ABORTED"), None);
        assert_eq!(error_code_of("ssh: connect to host failed"), None);
        // 位数不够不当作错误码
        assert_eq!(error_code_of("LDP-12: 无效"), None);
    }

    #[test]
    fn build_script_check_flags_missing_script() {
        let dir = std::env::temp_dir().join("ldp-test-build-script-check");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("package.json"), r#"{"scripts":{"build":"vite build","build:ele":"vite build --mode ele"}}"#).unwrap();
        let root = dir.to_string_lossy().to_string();

        // 脚本存在：不提示
        assert!(check_build_script(&root, "pnpm run build").is_none());
        assert!(check_build_script(&root, "npm run build:ele").is_none());
        assert!(check_build_script(&root, "pnpm build:ele").is_none());
        // 脚本不存在：明确提示
        assert!(check_build_script(&root, "pnpm build:website").is_some());
        assert!(check_build_script(&root, "npm run build:website").is_some());
        // 安装/其他包管理器/复杂命令：无法判断，不提示
        assert!(check_build_script(&root, "pnpm install").is_none());
        assert!(check_build_script(&root, "npm ci").is_none());
        assert!(check_build_script(&root, "pnpm --filter web build").is_none());
        assert!(check_build_script(&root, "turbo run build").is_none());
        assert!(check_build_script(&root, "cargo build").is_none());
        // 目录里没有 package.json 时静默
        assert!(check_build_script(&dir.join("no-such-dir").to_string_lossy(), "pnpm build").is_none());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn safe_component_replaces_bad_chars() {
        assert_eq!(safe_component("my/app").as_deref(), Some("my_app"));
        assert_eq!(safe_component("a:b/app?").as_deref(), Some("a_b_app_"));
        assert_eq!(safe_component("  项目-1  ").as_deref(), Some("项目-1"));
        assert_eq!(safe_component("x.").as_deref(), Some("x"));
        assert!(safe_component("///").is_none());
        assert!(safe_component("..").is_none());
        assert!(safe_component("").is_none());
    }
}
