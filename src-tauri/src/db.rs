use anyhow::Result;
use rusqlite::Connection;

pub fn init_db(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = OFF;

        CREATE TABLE IF NOT EXISTS project (
          id TEXT PRIMARY KEY,
          name TEXT NOT NULL,
          root_path TEXT NOT NULL,
          stack_type TEXT NOT NULL,
          build_config TEXT NOT NULL DEFAULT '{}',
          dep_strategy TEXT NOT NULL DEFAULT 'remote',
          tool_paths TEXT NOT NULL DEFAULT '{}',
          infer_result TEXT,
          created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS server (
          id TEXT PRIMARY KEY,
          name TEXT NOT NULL UNIQUE,
          host TEXT NOT NULL,
          port INTEGER NOT NULL DEFAULT 22,
          username TEXT NOT NULL,
          auth_type TEXT NOT NULL,
          credential_ref TEXT NOT NULL,
          host_key_fp TEXT,
          last_test_at INTEGER,
          last_test_ok INTEGER,
          created_at INTEGER NOT NULL
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_server_conn ON server(host, port, username);

        CREATE TABLE IF NOT EXISTS target (
          id TEXT PRIMARY KEY,
          project_id TEXT NOT NULL,
          server_id TEXT NOT NULL,
          name TEXT NOT NULL,
          remote_dir TEXT NOT NULL,
          -- deploy_mode 为历史字段：当前部署链路统一「就地覆盖」，不再读取该值
          deploy_mode TEXT NOT NULL DEFAULT 'overwrite',
          env_tag TEXT NOT NULL DEFAULT 'test',
          post_commands TEXT NOT NULL DEFAULT '[]',
          build_config TEXT NOT NULL DEFAULT '{}',
          current_release_id TEXT,
          last_deploy_at INTEGER,
          created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_target_server ON target(server_id);

        CREATE TABLE IF NOT EXISTS release (
          id TEXT PRIMARY KEY,
          project_id TEXT NOT NULL,
          target_id TEXT NOT NULL,
          version TEXT NOT NULL,
          artifact_path TEXT NOT NULL,
          size_bytes INTEGER NOT NULL,
          status TEXT NOT NULL DEFAULT 'AVAILABLE',
          created_at INTEGER NOT NULL,
          deploy_run_id TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_release_target ON release(target_id, created_at DESC);

        CREATE TABLE IF NOT EXISTS deploy_run (
          id TEXT PRIMARY KEY,
          project_id TEXT NOT NULL,
          target_id TEXT NOT NULL,
          type TEXT NOT NULL DEFAULT 'deploy',
          from_release_id TEXT,
          to_release_id TEXT,
          release_id TEXT,
          status TEXT NOT NULL,
          current_step TEXT,
          error_code TEXT,
          error_message TEXT,
          started_at INTEGER NOT NULL,
          finished_at INTEGER,
          log_path TEXT NOT NULL,
          steps TEXT NOT NULL DEFAULT '{}'
        );
        CREATE INDEX IF NOT EXISTS idx_run_target_time ON deploy_run(target_id, started_at DESC);

        CREATE TABLE IF NOT EXISTS setting (
          key TEXT PRIMARY KEY,
          value TEXT NOT NULL
        );
        "#,
    )?;

    // Idempotent migrations for databases created by older versions.
    ensure_column(conn, "target", "build_config", "TEXT NOT NULL DEFAULT '{}'")?;
    ensure_column(conn, "target", "backup_location", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "project", "backup_location", "TEXT NOT NULL DEFAULT 'local'")?;
    ensure_column(conn, "release", "location", "TEXT NOT NULL DEFAULT 'local'")?;
    ensure_column(conn, "target", "sub_project_id", "TEXT")?;
    // sub_project 表本身可能是老库缺失的，先确保存在，再补 ignored 列
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS sub_project (
          id TEXT PRIMARY KEY,
          project_id TEXT NOT NULL,
          path TEXT NOT NULL,
          name TEXT NOT NULL,
          stack_type TEXT NOT NULL DEFAULT 'unknown',
          build_config TEXT NOT NULL DEFAULT '{}',
          infer_result TEXT,
          created_at INTEGER NOT NULL,
          ignored INTEGER NOT NULL DEFAULT 0,
          UNIQUE(project_id, path)
        );
        "#,
    )?;
    ensure_column(conn, "sub_project", "ignored", "INTEGER NOT NULL DEFAULT 0")?;
    Ok(())
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let exists = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .flatten()
        .any(|name| name == column);
    Ok(exists)
}

fn ensure_column(conn: &Connection, table: &str, column: &str, decl: &str) -> Result<()> {
    if !has_column(conn, table, column)? {
        conn.execute(&format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"), [])?;
    }
    Ok(())
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn new_id(prefix: &str) -> String {
    format!("{}_{}", prefix, uuid::Uuid::new_v4().simple())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    #[test]
    fn init_and_insert() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        conn.execute("INSERT INTO server(id,name,host,port,username,auth_type,credential_ref,created_at) VALUES('s1','n','h',22,'u','key','ref',1)", []).unwrap();
        let c: i64 = conn.query_row("SELECT COUNT(*) FROM server", [], |r| r.get(0)).unwrap();
        assert_eq!(c, 1);
        assert!(has_column(&conn, "target", "build_config").unwrap());
    }

    #[test]
    fn migration_adds_build_config_to_legacy_db() {
        let conn = Connection::open_in_memory().unwrap();
        // Simulate a legacy database whose target table lacks build_config.
        conn.execute_batch(
            r#"
            CREATE TABLE target (
              id TEXT PRIMARY KEY,
              project_id TEXT NOT NULL,
              server_id TEXT NOT NULL,
              name TEXT NOT NULL,
              remote_dir TEXT NOT NULL,
              deploy_mode TEXT NOT NULL DEFAULT 'versioned',
              env_tag TEXT NOT NULL DEFAULT 'test',
              post_commands TEXT NOT NULL DEFAULT '[]',
              current_release_id TEXT,
              last_deploy_at INTEGER,
              created_at INTEGER NOT NULL
            );
            "#,
        ).unwrap();
        init_db(&conn).unwrap();
        assert!(has_column(&conn, "target", "build_config").unwrap());
        assert!(has_column(&conn, "sub_project", "ignored").unwrap());
        conn.execute(r#"INSERT INTO target(id,project_id,server_id,name,remote_dir,created_at,build_config) VALUES('t1','p1','s1','n','/app',1,'{"buildCmd":"npm run build"}')"#, []).unwrap();
        let bc: String = conn.query_row("SELECT build_config FROM target WHERE id='t1'", [], |r| r.get(0)).unwrap();
        assert!(bc.contains("buildCmd"));
    }
}
