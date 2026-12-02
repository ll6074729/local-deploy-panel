use anyhow::Result;
use regex::Regex;
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};
use crate::models::{effective_build, BuildOption, Project, SubProject, Target};

pub fn infer_project(root: &str) -> Result<Value> {
    let root = Path::new(root);
    let files = scan(root);
    let has = |name: &str| files.iter().any(|f| f == name);
    let _has_any = |names: &[&str]| names.iter().any(|n| has(n));

    let pkg = read_json(root.join("package.json"));
    let deps = pkg.as_ref().map(|v| {
        let mut s = vec![];
        for k in ["dependencies", "devDependencies"] {
            if let Some(o) = v.get(k).and_then(|x| x.as_object()) { s.extend(o.keys().cloned()); }
        }
        s
    }).unwrap_or_default();
    let has_dep = |name: &str| deps.iter().any(|d| d == name);

    let (stack, confidence, evidence) = detect_stack(&files, &deps, pkg.as_ref());
    let pm = detect_pm(&files);
    let (install, build, artifact) = infer_commands(&stack, &pm, &files, pkg.as_ref(), root);
    let mut warnings: Vec<String> = vec![];
    if has_dep("react") || has_dep("next") || has_dep("nuxt") || has_dep("svelte") {
        warnings.push("检测到 React/Next/Nuxt/Svelte 等框架，不在内置四类模板内；可选 node 类型并自定义命令。".into());
    }
    if has("pom.xml") && has("package.json") && stack != "java" {
        warnings.push("检测到前后端同仓特征（pom.xml + package.json），请确认部署目标。".into());
    }

    // 多项目 / monorepo 结构识别
    let (layout, candidates) = detect_layout(root);
    let mut warnings2 = warnings;
    if layout == "monorepo" {
        warnings2.push(format!("检测到 monorepo 工作区，共 {} 个子包。请选择要部署的子包目录（或直接使用根目录的构建命令，如 turbo run build）。", candidates.len()));
    } else if layout == "multi" {
        warnings2.push(format!("检测到该目录下有 {} 个独立项目。请选择其中一个子目录作为项目根目录。", candidates.len()));
    }

    Ok(json!({
        "stack": stack,
        "confidence": confidence,
        "evidence": evidence,
        "layout": layout,
        "candidates": candidates,
        "packageManager": {"value": pm, "source": pm_source(&files), "confidence": confidence, "customized": false},
        "installCmd": {"value": install, "source": "推断规则", "confidence": confidence, "customized": false},
        "buildCmd": {"value": build, "source": "推断规则", "confidence": confidence, "customized": false},
        "artifactPath": {"value": artifact, "source": "推断规则", "confidence": confidence, "customized": false},
        "warnings": warnings2,
    }))
}

/// 一个候选子项目的信息
fn candidate_json(root: &Path, rel: &str, manifest: &str) -> Value {
    let dir = root.join(rel);
    let files = scan(&dir);
    let pkg = read_json(dir.join("package.json"));
    let deps: Vec<String> = pkg.as_ref().map(|v| {
        let mut s = vec![];
        for k in ["dependencies", "devDependencies"] {
            if let Some(o) = v.get(k).and_then(|x| x.as_object()) { s.extend(o.keys().cloned()); }
        }
        s
    }).unwrap_or_default();
    let (stack, confidence, _) = detect_stack(&files, &deps, pkg.as_ref());
    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| rel.to_string());
    let artifact = package_artifact(&dir, &files, pkg.as_ref());
    json!({
        "path": rel,
        "name": name,
        "stack": stack,
        "confidence": confidence,
        "manifest": manifest,
        "artifactPath": artifact,
    })
}

fn dir_has_manifest(dir: &Path) -> Option<&'static str> {
    for m in ["package.json", "pom.xml", "build.gradle", "build.gradle.kts", "composer.json"] {
        if dir.join(m).is_file() { return Some(m); }
    }
    None
}

fn is_ignored_dir(name: &str) -> bool {
    ["node_modules", ".git", "dist", "build", "target", ".idea", ".vscode", ".ldp_backup", "vendor", "__pycache__"].contains(&name)
}

/// 识别目录布局：
/// - single: 根目录就是项目
/// - monorepo: 存在工作区配置（pnpm-workspace / workspaces / lerna / turbo / nx / maven modules / gradle settings）
/// - multi: 无工作区配置，但一级子目录里发现多个独立项目
fn detect_layout(root: &Path) -> (&'static str, Vec<Value>) {
    let mut rels: Vec<(String, &'static str)> = Vec::new();
    let mut workspace = false;

    // pnpm-workspace.yaml: 解析 'packages/*' 风格的通配
    if let Ok(text) = fs::read_to_string(root.join("pnpm-workspace.yaml")) {
        workspace = true;
        for line in text.lines() {
            let line = line.trim();
            if !line.starts_with("- ") { continue; }
            let pat = line.trim_start_matches("- ").trim().trim_matches(|c| c == '\'' || c == '"');
            if !pat.contains('*') { continue; }
            expand_glob(root, pat, &mut rels);
        }
    }

    // 根 package.json 的 workspaces 字段
    if let Some(pkg) = read_json(root.join("package.json")) {
        let ws = pkg.get("workspaces").cloned().unwrap_or(Value::Null);
        let globs: Vec<String> = match ws {
            Value::Array(a) => a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect(),
            Value::Object(o) => o.get("packages").and_then(|p| p.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()).unwrap_or_default(),
            _ => vec![],
        };
        if !globs.is_empty() {
            workspace = true;
            for pat in globs { expand_glob(root, &pat, &mut rels); }
        }
    }

    // lerna.json / turbo.json / nx.json / rush.json 存在也算 monorepo
    for marker in ["lerna.json", "turbo.json", "nx.json", "rush.json"] {
        if root.join(marker).is_file() { workspace = true; }
    }
    if root.join("lerna.json").is_file() {
        if let Some(l) = read_json(root.join("lerna.json")) {
            if let Some(a) = l.get("packages").and_then(|p| p.as_array()) {
                for v in a.iter().filter_map(|x| x.as_str()) { expand_glob(root, v, &mut rels); }
            }
        }
    }

    // Maven 多模块
    if let Ok(pom) = fs::read_to_string(root.join("pom.xml")) {
        if let Ok(re) = Regex::new(r"<module>\s*([^<\s]+)\s*</module>") {
            let mods: Vec<String> = re.captures_iter(&pom).map(|c| c[1].to_string()).collect();
            if !mods.is_empty() {
                workspace = true;
                for m in mods {
                    if root.join(&m).join("pom.xml").is_file() { rels.push((m, "pom.xml")); }
                }
            }
        }
    }

    // Gradle settings.gradle include
    for f in ["settings.gradle", "settings.gradle.kts"] {
        if let Ok(text) = fs::read_to_string(root.join(f)) {
            if let Ok(re) = Regex::new(r#"include(?:\(\s*)?['\"]([^'\"]+)['\"]"#) {
                let mods: Vec<String> = re.captures_iter(&text).map(|c| c[1].replace(':', "/")).collect();
                if !mods.is_empty() {
                    workspace = true;
                    for m in mods {
                        if dir_has_manifest(&root.join(&m)).is_some() { rels.push((m, "build.gradle")); }
                    }
                }
            }
        }
    }

    // 去重
    let mut seen = std::collections::HashSet::new();
    rels.retain(|(p, _)| seen.insert(p.clone()) && !p.is_empty());

    if !workspace && rels.len() < 2 {
        // 无工作区配置：扫描一级子目录找独立项目
        rels.clear();
        if let Ok(rd) = fs::read_dir(root) {
            for e in rd.flatten() {
                if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) { continue; }
                let name = e.file_name().to_string_lossy().to_string();
                if is_ignored_dir(&name) || name.starts_with('.') { continue; }
                if let Some(manifest) = dir_has_manifest(&e.path()) {
                    rels.push((name.clone(), manifest));
                }
            }
        }
    }

    if rels.is_empty() { return ("single", vec![]); }
    let candidates: Vec<Value> = rels.iter().map(|(rel, m)| candidate_json(root, rel, m)).collect();
    if workspace { ("monorepo", candidates) } else if candidates.len() > 1 { ("multi", candidates) } else { ("single", candidates) }
}

/// 展开 'packages/*' 风格通配：* 匹配一级目录段，** 匹配到二级
fn expand_glob(root: &Path, pat: &str, out: &mut Vec<(String, &'static str)>) {
    let pat = pat.trim().trim_matches('/');
    if pat.is_empty() { return; }
    if !pat.contains('*') {
        if dir_has_manifest(&root.join(pat)).is_some() { out.push((pat.to_string(), "package.json")); }
        return;
    }
    let segments: Vec<&str> = pat.split('/').collect();
    let mut cur: Vec<PathBuf> = vec![root.to_path_buf()];
    let mut walked = 0usize;
    for seg in segments.iter().copied() {
        let mut next: Vec<PathBuf> = vec![];
        for base in &cur {
            if let Ok(rd) = fs::read_dir(base) {
                for e in rd.flatten() {
                    if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) { continue; }
                    let name = e.file_name().to_string_lossy().to_string();
                    if is_ignored_dir(&name) || name.starts_with('.') { continue; }
                    if seg == "**" || seg == "*" { next.push(e.path()); }
                    else if name == seg { next.push(e.path()); }
                }
            }
        }
        cur = next;
        walked += 1;
        if seg == "**" && walked < segments.len() { break; } // 简化：** 只展开到下一级
    }
    for p in cur {
        if let Some(manifest) = dir_has_manifest(&p) {
            if let Ok(rel) = p.strip_prefix(root) {
                // Windows 路径分隔符归一化为 /
                out.push((rel.to_string_lossy().replace('\\', "/"), manifest));
            }
        }
    }
}

fn scan(root: &Path) -> Vec<String> {
    let mut out = vec![];
    let Ok(rd) = fs::read_dir(root) else { return out; };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        out.push(name.clone());
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) && !["node_modules",".git","dist","build","target",".idea",".vscode"].contains(&name.as_str()) {
            if let Ok(sub) = fs::read_dir(e.path()) {
                for se in sub.flatten().take(80) {
                    out.push(format!("{}/{}", name, se.file_name().to_string_lossy()));
                }
            }
        }
    }
    out
}

fn read_json(p: impl AsRef<Path>) -> Option<Value> { fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()) }

fn detect_stack(files: &[String], deps: &[String], pkg: Option<&Value>) -> (String, String, Vec<String>) {
    let has = |n: &str| files.iter().any(|f| f == n);
    let has_dep = |n: &str| deps.iter().any(|d| d == n);
    let mut evidence = vec![];
    if has("pom.xml") { evidence.push("pom.xml".into()); return ("java".into(), "high".into(), evidence); }
    if has("build.gradle") || has("build.gradle.kts") { evidence.push("build.gradle*".into()); return ("java".into(), "high".into(), evidence); }
    let pkg_has_build = pkg.and_then(|p| p.get("scripts").and_then(|s| s.get("build"))).is_some();
    if has_dep("vue") {
        evidence.push("package.json:vue".into());
        let conf = ["vite.config.ts","vite.config.js","vue.config.js","webpack.config.js","nuxt.config.ts","nuxt.config.js"];
        let mut found = None;
        for c in conf { if has(c) { found = Some(c); break; } }
        if let Some(c) = found { evidence.push(c.into()); return ("vue".into(), "high".into(), evidence); }
        return ("vue".into(), "medium".into(), evidence);
    }
    if has("package.json") {
        evidence.push("package.json".into());
        if pkg_has_build { return ("node".into(), "high".into(), evidence); }
        return ("node".into(), "medium".into(), evidence);
    }
    if has("composer.json") { evidence.push("composer.json".into()); return ("php".into(), "high".into(), evidence); }
    if files.iter().any(|f| f.ends_with(".php")) { evidence.push("*.php".into()); return ("php".into(), "medium".into(), evidence); }
    ("unknown".into(), "low".into(), evidence)
}

fn detect_pm(files: &[String]) -> String {
    let has = |n: &str| files.iter().any(|f| f == n);
    if has("pnpm-lock.yaml") { return "pnpm".into(); }
    if has("yarn.lock") { return "yarn".into(); }
    if has("bun.lockb") { return "bun".into(); }
    if has("package-lock.json") { return "npm".into(); }
    "npm".into()
}
fn pm_source(files: &[String]) -> String {
    let has = |n: &str| files.iter().any(|f| f == n);
    if has("pnpm-lock.yaml") { "pnpm-lock.yaml".into() }
    else if has("yarn.lock") { "yarn.lock".into() }
    else if has("bun.lockb") { "bun.lockb".into() }
    else if has("package-lock.json") { "package-lock.json".into() }
    else { "默认".into() }
}

fn infer_commands(stack: &str, pm: &str, files: &[String], pkg: Option<&Value>, _root: &Path) -> (String, String, String) {
    let has = |n: &str| files.iter().any(|f| f == n);
    match stack {
        "vue" => {
            let install = match pm { "pnpm"=>"pnpm install --frozen-lockfile".into(), "yarn"=>"yarn install --frozen-lockfile".into(), "bun"=>"bun install --frozen-lockfile".into(), _=> if has("package-lock.json") {"npm ci".into()} else {"npm install".into()} };
            let build = format!("{pm} run build");
            let artifact = if has("dist") || !has("build") { "dist".into() } else { "build".into() };
            (install, build, artifact)
        }
        "node" => {
            let install = match pm { "pnpm"=>"pnpm install --frozen-lockfile".into(), "yarn"=>"yarn install --frozen-lockfile".into(), "bun"=>"bun install --frozen-lockfile".into(), _=> if has("package-lock.json") {"npm ci".into()} else {"npm install".into()} };
            let has_build = pkg.and_then(|p| p.get("scripts").and_then(|s| s.get("build"))).is_some();
            let build = if has_build { format!("{pm} run build") } else { "".into() };
            let artifact = if has("dist") { "dist".into() } else { ".".into() };
            (install, build, artifact)
        }
        "java" => {
            let has_mvnw = has("mvnw");
            let has_gradlew = has("gradlew") || has("gradlew.bat");
            if has("pom.xml") || has_mvnw {
                let cmd = if has_mvnw { "./mvnw clean package -DskipTests".into() } else { "mvn clean package -DskipTests".into() };
                ("".into(), cmd, "target".into())
            } else {
                let cmd = if has_gradlew { "./gradlew build -x test".into() } else { "gradle build -x test".into() };
                ("".into(), cmd, "build/libs".into())
            }
        }
        "php" => {
            let install = if has("composer.json") { "composer install --no-dev --no-interaction".into() } else { "".into() };
            ("".into(), install, ".".into())
        }
        _ => ("".into(), "".into(), ".".into())
    }
}

pub fn preview_commands(p: &Project, sub: Option<&SubProject>, t: Option<&Target>) -> Vec<String> {
    let eff = effective_build(p, sub, t);
    let mut cmds = vec![];
    let dir = &p.root_path;
    cmds.push(format!("# 工作目录: {dir}"));
    if let Some(s) = sub {
        cmds.push(format!("# 子项目: {} ({} → {})", s.name, s.stack_type, s.path));
    }
    if let Some(t) = t {
        cmds.push(format!("# 目标: {} ({})", t.name, t.env_tag));
    }
    if eff.install_cmd.is_empty() {
        cmds.push("# 无安装步骤".into());
    } else if eff.run_install {
        cmds.push(eff.install_cmd.clone());
    } else {
        cmds.push(format!("# 已跳过安装: {}", eff.install_cmd));
    }
    if eff.build_cmd.is_empty() {
        cmds.push("# 未配置构建命令".into());
    } else {
        cmds.push(eff.build_cmd.clone());
    }
    let artifact = if eff.artifact_path.is_empty() { "(未配置)" } else { &eff.artifact_path };
    cmds.push(format!("# 校验产物路径: {artifact}"));
    cmds.push(format!("# 打包: tar -czf <release>.tar.gz -C {artifact} ."));
    cmds
}

fn detect_modes(files: &[String]) -> Vec<String> {
    let mut modes: Vec<String> = files
        .iter()
        .filter_map(|f| {
            f.strip_prefix(".env.")
                .filter(|m| !m.is_empty() && !m.contains('/') && !m.contains(".local"))
                .map(|m| m.to_string())
        })
        .collect();
    modes.sort();
    modes.dedup();
    modes
}

fn out_dir_from_config(root: &Path, files: &[String]) -> Option<String> {
    let re = Regex::new(r#"(?:outDir|outputDir)\s*:\s*['"]([^'"]+)['"]"#).ok()?;
    for name in ["vite.config.ts", "vite.config.js", "vite.config.mts", "vite.config.mjs", "vue.config.js", "vue.config.ts"] {
        if files.iter().any(|f| f == name) {
            if let Ok(text) = fs::read_to_string(root.join(name)) {
                if let Some(c) = re.captures(&text) {
                    return Some(c[1].to_string());
                }
            }
        }
    }
    None
}

fn package_artifact(root: &Path, files: &[String], pkg: Option<&Value>) -> String {
    let deps: Vec<String> = pkg
        .map(|p| {
            let mut s = vec![];
            for k in ["dependencies", "devDependencies"] {
                if let Some(o) = p.get(k).and_then(|x| x.as_object()) {
                    s.extend(o.keys().cloned());
                }
            }
            s
        })
        .unwrap_or_default();
    if deps.iter().any(|d| d == "next") {
        return "out".into();
    }
    if let Some(dir) = out_dir_from_config(root, files) {
        return dir;
    }
    if files.iter().any(|f| f == "dist") {
        return "dist".into();
    }
    if files.iter().any(|f| f == "build") {
        return "build".into();
    }
    "dist".into()
}

/// Scan project config files and return selectable build commands.
pub fn list_build_commands(root: &str) -> Result<Vec<BuildOption>> {
    let root = Path::new(root);
    let files = scan(root);
    let has = |n: &str| files.iter().any(|f| f == n);
    let pkg = read_json(root.join("package.json"));
    let mut out: Vec<BuildOption> = Vec::new();

    if let Some(pkg) = pkg.as_ref() {
        let pm = detect_pm(&files);
        let artifact = package_artifact(root, &files, Some(pkg));
        if let Some(scripts) = pkg.get("scripts").and_then(|s| s.as_object()) {
            let mut keys: Vec<&String> = scripts.keys().collect();
            keys.sort_by_key(|k| {
                if k.as_str() == "build" { 0 }
                else if k.starts_with("build") { 1 }
                else { 2 }
            });
            for key in keys {
                let script = scripts.get(key).and_then(|v| v.as_str()).unwrap_or("");
                let cmd = if key == "build" {
                    format!("{pm} run build")
                } else {
                    format!("{pm} run {key}")
                };
                out.push(BuildOption {
                    cmd,
                    label: format!("{key} — {script}"),
                    source: format!("package.json scripts.{key}"),
                    artifact_path: Some(artifact.clone()),
                });
            }
            let modes = detect_modes(&files);
            if scripts.contains_key("build") {
                for mode in modes {
                    out.push(BuildOption {
                        cmd: format!("{pm} run build --mode {mode}"),
                        label: format!("build --mode {mode}"),
                        source: format!(".env.{mode}"),
                        artifact_path: Some(artifact.clone()),
                    });
                }
            }
        }
    }

    if has("pom.xml") {
        let pom = fs::read_to_string(root.join("pom.xml")).unwrap_or_default();
        let bin = if has("mvnw") { "./mvnw" } else { "mvn" };
        let base = format!("{bin} clean package -DskipTests");
        let artifact = pom_artifact(&pom);
        out.push(BuildOption { cmd: base.clone(), label: "Maven 打包（跳过测试）".into(), source: "pom.xml".into(), artifact_path: Some(artifact.clone()) });
        let re = Regex::new(r"(?s)<profile>.*?<id>\s*([^<\s]+)\s*</id>.*?</profile>").unwrap();
        for c in re.captures_iter(&pom) {
            let id = c[1].to_string();
            out.push(BuildOption {
                cmd: format!("{base} -P{id}"),
                label: format!("Maven profile: {id}"),
                source: format!("pom.xml <profile>{id}</profile>"),
                artifact_path: Some(artifact.clone()),
            });
        }
    } else if has("build.gradle") || has("build.gradle.kts") {
        let gradle = fs::read_to_string(root.join("build.gradle"))
            .or_else(|_| fs::read_to_string(root.join("build.gradle.kts")))
            .unwrap_or_default();
        let bin = if has("gradlew") { "./gradlew" } else { "gradle" };
        let spring = gradle.contains("org.springframework.boot");
        let task = if spring { "bootJar" } else { "build" };
        out.push(BuildOption {
            cmd: format!("{bin} clean {task} -x test"),
            label: format!("Gradle {task}"),
            source: "build.gradle".into(),
            artifact_path: Some("build/libs".into()),
        });
        if spring {
            out.push(BuildOption {
                cmd: format!("{bin} build -x test"),
                label: "Gradle build".into(),
                source: "build.gradle".into(),
                artifact_path: Some("build/libs".into()),
            });
        }
    }

    if has("composer.json") {
        let composer = read_json(root.join("composer.json"));
        if let Some(scripts) = composer.as_ref().and_then(|c| c.get("scripts")).and_then(|s| s.as_object()) {
            for (key, _) in scripts {
                out.push(BuildOption {
                    cmd: format!("composer run {key}"),
                    label: format!("composer {key}"),
                    source: format!("composer.json scripts.{key}"),
                    artifact_path: Some(".".into()),
                });
            }
        }
        out.push(BuildOption {
            cmd: "composer install --no-dev --no-interaction".into(),
            label: "Composer 安装依赖（无 dev）".into(),
            source: "composer.json".into(),
            artifact_path: Some(".".into()),
        });
    }

    Ok(out)
}

fn pom_artifact(pom: &str) -> String {
    let final_name = Regex::new(r"<finalName>\s*([^<\s]+)\s*</finalName>")
        .ok()
        .and_then(|re| re.captures(pom).map(|c| c[1].to_string()));
    let packaging = Regex::new(r"<packaging>\s*([^<\s]+)\s*</packaging>")
        .ok()
        .and_then(|re| re.captures(pom).map(|c| c[1].to_string()))
        .unwrap_or_else(|| "jar".into());
    match final_name {
        Some(name) => format!("target/{name}.{packaging}"),
        None => "target".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn build_options_from_multi_scripts() {
        let dir = std::env::temp_dir().join("ldp-test-scripts");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("package.json"), r#"{"scripts":{"build":"vite build","build:prod":"vite build --mode production","lint":"eslint ."},"devDependencies":{"vite":"^5"}}"#).unwrap();
        fs::write(dir.join("pnpm-lock.yaml"), "").unwrap();
        let opts = list_build_commands(dir.to_str().unwrap()).unwrap();
        let cmds: Vec<&str> = opts.iter().map(|o| o.cmd.as_str()).collect();
        assert!(cmds.contains(&"pnpm run build"));
        assert!(cmds.contains(&"pnpm run build:prod"));
        assert!(cmds.contains(&"pnpm run lint"));
        // build sorted first
        assert_eq!(opts[0].cmd, "pnpm run build");
        assert_eq!(opts[0].source, "package.json scripts.build");
    }

    #[test]
    fn build_options_env_modes() {
        let dir = std::env::temp_dir().join("ldp-test-modes");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("package.json"), r#"{"scripts":{"build":"vite build"}}"#).unwrap();
        fs::write(dir.join(".env.test"), "VITE_API=/test").unwrap();
        fs::write(dir.join(".env.preview"), "VITE_API=/preview").unwrap();
        let opts = list_build_commands(dir.to_str().unwrap()).unwrap();
        let cmds: Vec<&str> = opts.iter().map(|o| o.cmd.as_str()).collect();
        assert!(cmds.iter().any(|c| c.contains("--mode test")));
        assert!(cmds.iter().any(|c| c.contains("--mode preview")));
    }

    #[test]
    fn build_options_maven_profiles() {
        let dir = std::env::temp_dir().join("ldp-test-maven");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("pom.xml"), r#"<project><artifactId>demo</artifactId><packaging>jar</packaging>
<profiles><profile><id>prod</id></profile><profile><id>test</id></profile></profiles></project>"#).unwrap();
        let opts = list_build_commands(dir.to_str().unwrap()).unwrap();
        let cmds: Vec<&str> = opts.iter().map(|o| o.cmd.as_str()).collect();
        assert!(cmds.iter().any(|c| c.contains("clean package -DskipTests")));
        assert!(cmds.iter().any(|c| c.contains("-Pprod")));
        let artifact = opts.iter().find(|o| o.cmd.contains("clean package")).unwrap().artifact_path.clone().unwrap();
        assert_eq!(artifact, "target");
    }

    #[test]
    fn build_options_composer() {
        let dir = std::env::temp_dir().join("ldp-test-composer");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("composer.json"), r#"{"scripts":{"build":"php build.php"}}"#).unwrap();
        let opts = list_build_commands(dir.to_str().unwrap()).unwrap();
        let cmds: Vec<&str> = opts.iter().map(|o| o.cmd.as_str()).collect();
        assert!(cmds.contains(&"composer run build"));
        assert!(cmds.contains(&"composer install --no-dev --no-interaction"));
    }

    #[test]
    fn infer_vue() {
        let dir = std::env::temp_dir().join("ldp-test-vue");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("package.json"), r#"{"dependencies":{"vue":"^3.0.0"},"scripts":{"build":"vite build"}}"#).unwrap();
        fs::write(dir.join("vite.config.ts"), "export default {}").unwrap();
        let r = infer_project(dir.to_str().unwrap()).unwrap();
        assert_eq!(r["stack"], "vue");
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn monorepo_pnpm_workspace() {
        let dir = std::env::temp_dir().join("ldp-test-mono");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("apps/web")).unwrap();
        fs::create_dir_all(dir.join("apps/api")).unwrap();
        fs::create_dir_all(dir.join("docs")).unwrap();
        fs::write(dir.join("pnpm-workspace.yaml"), "packages:\n  - 'apps/*'\n").unwrap();
        fs::write(dir.join("apps/web/package.json"), r#"{"dependencies":{"vue":"^3"},"scripts":{"build":"vite build"}}"#).unwrap();
        fs::write(dir.join("apps/web/vite.config.ts"), "export default {}").unwrap();
        fs::write(dir.join("apps/api/package.json"), r#"{"scripts":{"build":"tsc"}}"#).unwrap();
        fs::write(dir.join("docs/readme.md"), "doc only").unwrap();
        let r = infer_project(dir.to_str().unwrap()).unwrap();
        assert_eq!(r["layout"], "monorepo");
        let cands = r["candidates"].as_array().unwrap();
        assert_eq!(cands.len(), 2);
        let web = cands.iter().find(|c| c["path"] == "apps/web").unwrap();
        assert_eq!(web["stack"], "vue");
        assert_eq!(web["artifactPath"], "dist");
    }

    #[test]
    fn multi_projects_no_workspace() {
        let dir = std::env::temp_dir().join("ldp-test-multi");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("site-a")).unwrap();
        fs::create_dir_all(dir.join("site-b")).unwrap();
        fs::write(dir.join("site-a/package.json"), r#"{"scripts":{"build":"vite build"}}"#).unwrap();
        fs::write(dir.join("site-b/package.json"), r#"{"scripts":{"build":"vite build"}}"#).unwrap();
        let r = infer_project(dir.to_str().unwrap()).unwrap();
        assert_eq!(r["layout"], "multi");
        assert_eq!(r["candidates"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn maven_multi_module() {
        let dir = std::env::temp_dir().join("ldp-test-maven-modules");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("server")).unwrap();
        fs::create_dir_all(dir.join("client")).unwrap();
        fs::write(dir.join("pom.xml"), "<project><modules><module>server</module><module>client</module></modules></project>").unwrap();
        fs::write(dir.join("server/pom.xml"), "<project/>").unwrap();
        // client 无 pom，应被跳过
        let r = infer_project(dir.to_str().unwrap()).unwrap();
        assert_eq!(r["layout"], "monorepo");
        let cands = r["candidates"].as_array().unwrap();
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0]["path"], "server");
        assert_eq!(cands[0]["stack"], "java");
    }

    #[test]
    fn single_layout_unchanged() {
        let dir = std::env::temp_dir().join("ldp-test-single");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dist")).unwrap();
        fs::write(dir.join("package.json"), r#"{"scripts":{"build":"vite build"}}"#).unwrap();
        let r = infer_project(dir.to_str().unwrap()).unwrap();
        assert_eq!(r["layout"], "single");
        assert!(r["candidates"].as_array().unwrap().is_empty());
    }
}
