use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub root_path: String,
    pub stack_type: String,
    pub build_config: Value,
    /// 产物备份位置：local = 本地版本库，remote = 线上目标目录
    pub backup_location: String,
    pub dep_strategy: String,
    pub tool_paths: Value,
    pub infer_result: Option<Value>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: i64,
    pub username: String,
    pub auth_type: String,
    pub credential_ref: String,
    pub host_key_fp: Option<String>,
    pub last_test_at: Option<i64>,
    pub last_test_ok: Option<bool>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PostCommand {
    pub id: String,
    pub cmd: String,
    pub ignore_error: bool,
    pub timeout_sec: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Target {
    pub id: String,
    pub project_id: String,
    pub server_id: String,
    pub name: String,
    pub remote_dir: String,
    pub deploy_mode: String,
    pub env_tag: String,
    pub post_commands: Vec<PostCommand>,
    /// 所属子项目（可选；为空表示直接属于项目根目录）
    pub sub_project_id: Option<String>,
    /// 备份位置：'' = 继承项目，local = 本地版本库，remote = 线上目标目录
    pub backup_location: String,
    /// Per-target build overrides. Empty/absent fields inherit the project config.
    pub build_config: Value,
    pub current_release_id: Option<String>,
    pub last_deploy_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Release {
    pub id: String,
    pub project_id: String,
    pub target_id: String,
    pub version: String,
    pub artifact_path: String,
    pub size_bytes: i64,
    pub status: String,
    /// 版本包存放位置：local = 本地版本库，remote = 线上目标目录
    pub location: String,
    pub created_at: i64,
    pub deploy_run_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DeployRun {
    pub id: String,
    pub project_id: String,
    pub target_id: String,
    #[serde(rename = "type")]
    pub run_type: String,
    pub from_release_id: Option<String>,
    pub to_release_id: Option<String>,
    pub release_id: Option<String>,
    pub status: String,
    pub current_step: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub log_path: String,
    pub steps: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub keep_releases: i64,
    pub log_keep_days: i64,
    pub disk_threshold_gb: i64,
    pub release_dir: String,
    pub auto_cleanup: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { keep_releases: 3, log_keep_days: 30, disk_threshold_gb: 20, release_dir: String::new(), auto_cleanup: true }
    }
}

/// Build configuration after merging project defaults with target overrides.
#[derive(Debug, Clone, Default)]
pub struct EffectiveBuild {
    pub run_install: bool,
    pub install_cmd: String,
    pub build_cmd: String,
    pub artifact_path: String,
}

fn non_empty_str(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Merge project build config with optional target overrides.
/// Target values win only when they are non-empty; install mode defaults to inherit.
/// 子项目：一个项目目录下的某个可部署子目录（multi / monorepo 场景）。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SubProject {
    pub id: String,
    pub project_id: String,
    /// 相对项目根目录的路径，如 "backend-admin-api" 或 "backend-admin/packages/web"
    pub path: String,
    pub name: String,
    pub stack_type: String,
    pub build_config: Value,
    pub infer_result: Option<Value>,
    pub created_at: i64,
    /// 用户标记"这不是项目"：列表不显示，重新扫描也不复活
    #[serde(default)]
    pub ignored: bool,
}

pub fn effective_build(project: &Project, sub: Option<&SubProject>, target: Option<&Target>) -> EffectiveBuild {
    let pbc = &project.build_config;
    let empty = Value::Object(Default::default());
    let sbc = sub.map(|s| &s.build_config).unwrap_or(&empty);
    let tbc = target.map(|t| &t.build_config).unwrap_or(&empty);

    fn mode_of(v: &Value) -> &str {
        v.get("installMode").and_then(|x| x.as_str()).unwrap_or("inherit")
    }
    fn flag_of(v: &Value) -> Option<bool> {
        v.get("runInstall").and_then(|x| x.as_bool())
    }
    // 优先级：目标 installMode → 子项目 installMode → 子项目 runInstall（显式）→ 项目 runInstall。
    // 子项目未显式设置时继承项目默认值；显式 false（用户取消勾选）必须原样生效。
    let run_install = match mode_of(tbc) {
        "run" => true,
        "skip" => false,
        _ => match mode_of(sbc) {
            "run" => true,
            "skip" => false,
            _ => flag_of(sbc).or_else(|| flag_of(pbc)).unwrap_or(true),
        },
    };

    let pick = |key: &str| non_empty_str(tbc, key).or_else(|| non_empty_str(sbc, key)).or_else(|| non_empty_str(pbc, key)).unwrap_or_default();

    EffectiveBuild {
        run_install,
        install_cmd: pick("installCmd"),
        build_cmd: pick("buildCmd"),
        artifact_path: pick("artifactPath"),
    }
}

/// One selectable build command discovered in a project config file.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BuildOption {
    pub cmd: String,
    pub label: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LdpEvent {
    pub ts: i64,
    #[serde(rename = "type")]
    pub event_type: String,
    pub run_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_release_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_release_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn project_deserialize_minimal() {
        let v = json!({"name":"p","rootPath":"/tmp/p"});
        let p: Project = serde_json::from_value(v).unwrap();
        assert_eq!(p.name, "p");
        assert_eq!(p.root_path, "/tmp/p");
        assert_eq!(p.id, "");
    }
}

#[cfg(test)]
mod build_tests {
    use super::*;
    use serde_json::json;

    fn project(bc: Value) -> Project {
        Project { id: "p1".into(), name: "p".into(), root_path: "/tmp/x".into(), stack_type: "node".into(), build_config: bc, backup_location: "local".into(), dep_strategy: "remote".into(), tool_paths: json!({}), infer_result: None, created_at: 0 }
    }
    fn target(bc: Value) -> Target {
        Target { id: "t1".into(), project_id: "p1".into(), server_id: "s1".into(), name: "t".into(), remote_dir: "/app".into(), deploy_mode: "versioned".into(), env_tag: "test".into(), post_commands: vec![], sub_project_id: None, backup_location: String::new(), build_config: bc, current_release_id: None, last_deploy_at: None, created_at: 0 }
    }

    #[test]
    fn effective_build_project_only() {
        let p = project(json!({"runInstall": false, "installCmd":"npm ci", "buildCmd":"npm run build", "artifactPath":"dist"}));
        let e = effective_build(&p, None, None);
        assert!(!e.run_install);
        assert_eq!(e.build_cmd, "npm run build");
        assert_eq!(e.artifact_path, "dist");
    }

    #[test]
    fn effective_build_target_overrides() {
        let p = project(json!({"runInstall": true, "installCmd":"pnpm install", "buildCmd":"pnpm run build", "artifactPath":"dist"}));
        // target overrides build + artifact; inherits install
        let t = target(json!({"buildCmd":"pnpm run build:test", "artifactPath":"dist-test"}));
        let e = effective_build(&p, None, Some(&t));
        assert_eq!(e.build_cmd, "pnpm run build:test");
        assert_eq!(e.artifact_path, "dist-test");
        assert_eq!(e.install_cmd, "pnpm install");
        assert!(e.run_install);
        // target skips install
        let t2 = target(json!({"installMode":"skip", "installCmd":"", "buildCmd":"", "artifactPath":""}));
        let e2 = effective_build(&p, None, Some(&t2));
        assert!(!e2.run_install);
        assert_eq!(e2.build_cmd, "pnpm run build");
        // target forces install even if project skips
        let p2 = project(json!({"runInstall": false, "installCmd":"npm ci", "buildCmd":"npm run build", "artifactPath":"dist"}));
        let t3 = target(json!({"installMode":"run"}));
        assert!(effective_build(&p2, None, Some(&t3)).run_install);
    }

    #[test]
    fn effective_build_defaults_run_install_true() {
        // legacy data without runInstall -> treated as true
        let p = project(json!({"installCmd":"npm ci", "buildCmd":"npm run build", "artifactPath":"dist"}));
        assert!(effective_build(&p, None, None).run_install);
    }

    fn sub(bc: Value) -> SubProject {
        SubProject {
            id: "s1".into(), project_id: "p1".into(), path: "apps/web".into(), name: "web".into(),
            stack_type: "vue".into(), build_config: bc, infer_result: None, created_at: 0, ignored: false,
        }
    }

    #[test]
    fn effective_build_honors_sub_project_skip() {
        // 项目执行安装，但子项目明确取消勾选 → 必须跳过（用户报告的 bug）
        let p = project(json!({"runInstall": true, "installCmd":"pnpm install", "buildCmd":"pnpm run build", "artifactPath":"dist"}));
        let s = sub(json!({"runInstall": false, "installCmd":"pnpm install", "buildCmd":"pnpm run build", "artifactPath":"apps/web/dist"}));
        let e = effective_build(&p, Some(&s), None);
        assert!(!e.run_install);
        assert_eq!(e.artifact_path, "apps/web/dist");
    }

    #[test]
    fn effective_build_sub_without_flag_inherits_project() {
        let p = project(json!({"runInstall": false, "installCmd":"pnpm install", "buildCmd":"pnpm run build", "artifactPath":"dist"}));
        let s = sub(json!({"buildCmd":"pnpm run build"}));
        assert!(!effective_build(&p, Some(&s), None).run_install);
        // 子项目显式 run 覆盖项目 skip
        let s2 = sub(json!({"runInstall": true}));
        assert!(effective_build(&p, Some(&s2), None).run_install);
        // 子项目 installMode=skip 覆盖项目 run
        let s3 = sub(json!({"installMode":"skip"}));
        assert!(!effective_build(&p, Some(&s3), None).run_install);
    }

    #[test]
    fn effective_build_target_mode_still_wins() {
        let p = project(json!({"runInstall": true, "installCmd":"pnpm install", "buildCmd":"pnpm run build", "artifactPath":"dist"}));
        let s = sub(json!({"runInstall": false}));
        let t = target(json!({"installMode":"run"}));
        assert!(effective_build(&p, Some(&s), Some(&t)).run_install);
        let t2 = target(json!({"installMode":"skip"}));
        let p2 = project(json!({"runInstall": true}));
        let s2 = sub(json!({"runInstall": true}));
        assert!(!effective_build(&p2, Some(&s2), Some(&t2)).run_install);
    }
}
