use anyhow::{Context, Result};
use rusqlite::Connection;
use std::{collections::HashMap, fs, path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex as AsyncMutex;
use crate::db::init_db;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub app_dir: PathBuf,
    pub caches_dir: PathBuf,
    pub runs: AsyncMutex<HashMap<String, RunHandle>>,
}

pub struct RunHandle {
    pub abort: tokio::sync::watch::Sender<bool>,
}

impl AppState {
    pub fn new(app: &AppHandle) -> Result<Self> {
        let app_dir = app.path().app_data_dir().context("app_data_dir unavailable")?;
        fs::create_dir_all(&app_dir)?;
        // 用户数据在 Application Support（重装不丢）；可清理的缓存放系统 Caches
        let caches_dir = app.path().app_cache_dir().unwrap_or_else(|_| app_dir.join("caches"));
        fs::create_dir_all(&caches_dir)?;
        let releases_dir = app_dir.join("releases");
        let logs_dir = app_dir.join("logs");
        fs::create_dir_all(&releases_dir)?;
        fs::create_dir_all(&logs_dir)?;
        let db_path = app_dir.join("ldp.db");
        let conn = Connection::open(&db_path).with_context(|| format!("open db {}", db_path.display()))?;
        init_db(&conn)?;
        Ok(Self { db: Mutex::new(conn), app_dir, caches_dir, runs: AsyncMutex::new(HashMap::new()) })
    }

    pub fn db_path(&self) -> PathBuf { self.app_dir.join("ldp.db") }
    pub fn releases_dir(&self) -> PathBuf { self.app_dir.join("releases") }
    pub fn logs_dir(&self) -> PathBuf { self.app_dir.join("logs") }
    pub fn caches_dir(&self) -> PathBuf { self.caches_dir.join("tmp") }
}
