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
    let layout = detect_layout(root);
    let mut warnings2 = warnings;
    warnings2.extend(layout.warnings.iter().cloned());

    Ok(json!({
        "stack": stack,
        "confidence": confidence,
        "evidence": evidence,
        "layout": layout.layout,
        "candidates": layout.candidates,
        "libraries": layout.libraries,
        "counts": layout.counts,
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

/// 识别结果：布局、可部署候选、被忽略的共享库/工具包、统计与提示
struct LayoutDetection {
    layout: &'static str,
    candidates: Vec<Value>,
    /// monorepo 中被忽略的共享库 / 工具包（不参与部署，仅用于诊断与测试）
    libraries: Vec<Value>,
    counts: Value,
    warnings: Vec<String>,
}

fn empty_counts() -> Value {
    json!({ "workspaceMembers": 0, "apps": 0, "libraries": 0, "tools": 0 })
}

/// 识别目录布局：
/// - single: 根目录就是项目
/// - monorepo: 存在工作区配置（pnpm-workspace / workspaces / lerna / turbo / nx / maven modules / gradle settings）
/// - multi: 无工作区配置，但一级子目录里发现多个独立项目
///
/// monorepo 只把「可部署应用」放进 candidates：
/// - 应用目录（apps/examples/services…）下的包
/// - 或不被其它 workspace 包依赖、且有 index.html / 服务端框架 + build 的包
/// 被其它包依赖的一律视为共享库，internal/scripts 等配置包视为工具包，两者都不参与部署。
fn detect_layout(root: &Path) -> LayoutDetection {
    let mut rels: Vec<(String, &'static str)> = Vec::new();
    let mut workspace = false;
    // 是否是 JS/npm 风格 workspace；Maven/Gradle 多模块不走应用/库分类
    let mut js_workspace = false;

    // pnpm-workspace.yaml: 解析 'packages/*' 风格的通配
    if let Ok(text) = fs::read_to_string(root.join("pnpm-workspace.yaml")) {
        workspace = true;
        js_workspace = true;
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
            js_workspace = true;
            for pat in globs { expand_glob(root, &pat, &mut rels); }
        }
    }

    // lerna.json / turbo.json / nx.json / rush.json 存在也算 monorepo
    for marker in ["lerna.json", "turbo.json", "nx.json", "rush.json"] {
        if root.join(marker).is_file() { workspace = true; js_workspace = true; }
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

    // 没有 packages 声明的 pnpm-workspace.yaml（只放 onlyBuiltDependencies 等）不是工作区：
    // workspace=true 时跳过一级目录扫描，最终按单项目处理。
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

    if rels.is_empty() {
        return LayoutDetection { layout: "single", candidates: vec![], libraries: vec![], counts: empty_counts(), warnings: vec![] };
    }

    if !workspace {
        let candidates: Vec<Value> = rels.iter().map(|(rel, m)| candidate_json(root, rel, m)).collect();
        if candidates.len() > 1 {
            return LayoutDetection {
                layout: "multi",
                warnings: vec![format!("检测到该目录下有 {} 个独立项目。请选择其中一个子目录作为项目根目录。", candidates.len())],
                counts: json!({ "workspaceMembers": candidates.len(), "apps": candidates.len(), "libraries": 0, "tools": 0 }),
                candidates,
                libraries: vec![],
            };
        }
        return LayoutDetection { layout: "single", candidates, libraries: vec![], counts: empty_counts(), warnings: vec![] };
    }

    // Maven / Gradle 多模块：没有应用/库的概念，全部列为候选
    if !js_workspace {
        let candidates: Vec<Value> = rels.iter().map(|(rel, m)| candidate_json(root, rel, m)).collect();
        return LayoutDetection {
            layout: "monorepo",
            warnings: vec![format!("检测到多模块工程，共 {} 个模块。", candidates.len())],
            counts: json!({ "workspaceMembers": candidates.len(), "apps": candidates.len(), "libraries": 0, "tools": 0 }),
            candidates,
            libraries: vec![],
        };
    }

    // JS workspace：区分可部署应用 / 共享库 / 工具包
    let (mut candidates, libraries) = classify_workspace(root, &rels);
    let detected_apps = candidates.len();
    let libraries_n = libraries.iter().filter(|v| v["kind"] == "lib").count();
    let tools_n = libraries.iter().filter(|v| v["kind"] == "tool").count();

    let mut warnings = vec![];
    if detected_apps == 0 {
        // 一个应用都没识别出来：回退为「共享库也可选」，避免用户无路可走
        candidates = libraries.iter().filter(|v| v["kind"] == "lib").cloned().collect();
        warnings.push("未识别出明确的可部署应用，已把共享库列为候选，请手动确认要部署的目录。".into());
    } else {
        warnings.push(format!(
            "检测到 monorepo 工作区：共 {} 个包，其中 {} 个可部署应用；{} 个共享库、{} 个工具包已忽略。",
            rels.len(), detected_apps, libraries_n, tools_n
        ));
    }

    // 根目录本身有 build 脚本（如 turbo build）时，额外提供「整个仓库」候选
    if let Some(pkg) = read_json(root.join("package.json")) {
        let files = scan(root);
        if let Some(rc) = root_candidate_json(root, &files, &pkg) {
            candidates.push(rc);
        }
    }

    LayoutDetection {
        layout: "monorepo",
        candidates,
        libraries,
        counts: json!({
            "workspaceMembers": rels.len(),
            "apps": detected_apps,
            "libraries": libraries_n,
            "tools": tools_n,
        }),
        warnings,
    }
}

const APP_DIRS: &[&str] = &[
    "apps", "app", "applications", "examples", "example", "demos", "demo",
    "sites", "site", "services", "servers", "playground",
];
const TOOL_DIRS: &[&str] = &[
    "internal", "internals", "tooling", "tools", "config", "configs",
    "scripts", "docs", "doc", "e2e", "tests",
];
const FRONTEND_DEPS: &[&str] = &[
    "vue", "react", "react-dom", "@angular/core", "svelte", "solid-js", "next", "nuxt",
    "preact", "lit", "astro", "@remix-run/react", "@sveltejs/kit", "@tauri-apps/api",
    "electron", "vite", "webpack",
];
const SERVER_DEPS: &[&str] = &[
    "nitro", "nitropack", "h3", "express", "fastify", "koa", "@nestjs/core",
    "hono", "@hono/node-server", "srvx",
];

fn pkg_deps(pkg: &Value) -> Vec<String> {
    let mut out = vec![];
    for k in ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"] {
        if let Some(o) = pkg.get(k).and_then(|x| x.as_object()) {
            out.extend(o.keys().cloned());
        }
    }
    out
}

fn pkg_name(pkg: &Value) -> Option<String> {
    pkg.get("name").and_then(|v| v.as_str()).map(|s| s.to_string())
}

fn build_script_name(pkg: &Value) -> Option<String> {
    let scripts = pkg.get("scripts").and_then(|s| s.as_object())?;
    scripts.keys().find(|k| k.as_str() == "build")
        .or_else(|| scripts.keys().find(|k| k.as_str().starts_with("build")))
        .cloned()
}

fn has_build_script(pkg: &Value) -> bool {
    build_script_name(pkg).is_some()
}

fn is_config_package(name: &str) -> bool {
    let lower = name.to_lowercase();
    ["eslint-config", "stylelint-config", "lint-config", "tsconfig", "tailwind", "commitlint", "prettier", "oxlint", "oxfmt", "vite-config", "config-conventional"]
        .iter().any(|k| lower.contains(k))
}

fn app_reason(in_app_dir: bool, has_index: bool, server: bool, has_build: bool) -> String {
    let mut parts = vec![];
    if in_app_dir { parts.push("位于应用目录".to_string()); }
    if has_index { parts.push("有 index.html".to_string()); }
    if server { parts.push("服务端框架".to_string()); }
    if has_build { parts.push("有 build 脚本".to_string()); }
    if parts.is_empty() { "无人依赖且具备应用特征".into() } else { parts.join(" · ") }
}

fn lib_reason(inbound: usize, has_entry: bool, has_index: bool) -> String {
    if inbound > 0 { return format!("被 {inbound} 个 workspace 包依赖"); }
    if has_entry { return "库入口（main/module/exports），无应用特征".into(); }
    if has_index { return "含 index.html 但被其它包依赖".into(); }
    "无应用特征".into()
}

fn tool_reason(in_tool_dir: bool, config_name: bool, private: bool, has_build: bool) -> String {
    if in_tool_dir { return "工具包 / 工程配置目录".into(); }
    if config_name { return "工程配置包".into(); }
    if private && !has_build { return "private 且无 build 脚本".into(); }
    "工具包".into()
}

/// 把 workspace 成员分类为可部署应用（返回 candidates）与被忽略的库/工具包（返回 libraries）。
fn classify_workspace(root: &Path, rels: &[(String, &'static str)]) -> (Vec<Value>, Vec<Value>) {
    let members: Vec<Option<Value>> = rels.iter()
        .map(|(rel, _)| read_json(root.join(rel).join("package.json")))
        .collect();

    // 包名索引 + 入度（谁依赖我）
    let mut by_name: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (i, pkg) in members.iter().enumerate() {
        if let Some(p) = pkg {
            if let Some(n) = pkg_name(p) { by_name.insert(n, i); }
        }
    }
    let mut inbound = vec![0usize; members.len()];
    for i in 0..members.len() {
        let Some(pkg) = members[i].as_ref() else { continue };
        for dep in pkg_deps(pkg) {
            if let Some(&j) = by_name.get(&dep) {
                if j != i { inbound[j] += 1; }
            }
        }
    }

    let mut apps: Vec<Value> = vec![];
    let mut ignored: Vec<Value> = vec![];
    for (i, (rel, manifest)) in rels.iter().enumerate() {
        let pkg = members[i].as_ref();
        let name = pkg.and_then(pkg_name)
            .unwrap_or_else(|| rel.rsplit('/').next().unwrap_or(rel).to_string());
        let deps = pkg.map(pkg_deps).unwrap_or_default();
        let segs: Vec<&str> = rel.split('/').collect();
        let in_app_dir = segs.iter().take(2).any(|s| APP_DIRS.contains(s));
        let in_tool_dir = segs.first().map(|s| TOOL_DIRS.contains(s)).unwrap_or(false);
        let config_name = is_config_package(&name);
        let dir = root.join(rel);
        let has_index = dir.join("index.html").is_file();
        let has_build = pkg.map(has_build_script).unwrap_or(false);
        let private = pkg.and_then(|p| p.get("private")).and_then(|v| v.as_bool()).unwrap_or(false);
        let frontend = deps.iter().any(|d| FRONTEND_DEPS.iter().any(|f| f == d));
        let server = deps.iter().any(|d| SERVER_DEPS.iter().any(|s| s == d));
        let has_entry = pkg.map(|p| ["main", "module", "browser", "types", "typings", "exports"].iter().any(|k| p.get(*k).is_some())).unwrap_or(false);

        if in_tool_dir || (config_name && !in_app_dir) || (!in_app_dir && private && !has_build && !has_index) {
            ignored.push(json!({
                "path": rel,
                "name": name,
                "kind": "tool",
                "reason": tool_reason(in_tool_dir, config_name, private, has_build),
            }));
            continue;
        }

        let is_app = in_app_dir || (inbound[i] == 0 && (has_index || (server && has_build)));
        if is_app {
            let mut c = candidate_json(root, rel, manifest);
            if let Some(obj) = c.as_object_mut() {
                obj.insert("kind".into(), json!("app"));
                obj.insert("runtime".into(), json!(if server && !frontend && !has_index { "server" } else { "static" }));
                obj.insert("reason".into(), json!(app_reason(in_app_dir, has_index, server, has_build)));
            }
            apps.push(c);
        } else {
            ignored.push(json!({
                "path": rel,
                "name": name,
                "kind": "lib",
                "reason": lib_reason(inbound[i], has_entry, has_index),
            }));
        }
    }

    (apps, ignored)
}

/// 根目录本身作为「整个仓库」候选：根 package.json 有 build 脚本时才生成（path 用 "." 表示）。
fn root_candidate_json(root: &Path, files: &[String], pkg: &Value) -> Option<Value> {
    let script = build_script_name(pkg)?;
    let pm = detect_pm(files);
    let deps = pkg_deps(pkg);
    let (stack, confidence, _) = detect_stack(files, &deps, Some(pkg));
    let name = pkg_name(pkg).or_else(|| root.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_else(|| "整个仓库".into());
    Some(json!({
        "path": ".",
        "name": name,
        "stack": stack,
        "confidence": confidence,
        "manifest": "package.json",
        "artifactPath": package_artifact(root, files, Some(pkg)),
        "kind": "root",
        "runtime": "static",
        "reason": format!("根构建命令：{} run {}", pm, script),
    }))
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
    // 与部署链路一致：有子项目时工作目录是「项目根 + 子项目路径」，产物按同一目录解析
    let dir = match sub {
        Some(s) if !s.path.trim().trim_matches('/').is_empty() => format!("{}/{}", p.root_path.trim_end_matches('/'), s.path.trim().trim_matches('/')),
        _ => p.root_path.clone(),
    };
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
    let rel = eff.artifact_path.trim().trim_matches('/');
    let artifact = if rel.is_empty() || rel == "." { dir.clone() } else { format!("{}/{}", dir.trim_end_matches('/'), rel.trim_start_matches("./")) };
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
    if deps.iter().any(|d| d == "nitro" || d == "nitropack") {
        return ".output".into();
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

    fn write_pkg(dir: &Path, json: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("package.json"), json).unwrap();
    }

    /// Vben 风格的 39 包 monorepo：只有 apps/* 是可部署应用，packages/* 是共享库，internal/scripts 是工具包。
    #[test]
    fn vben_like_monorepo_only_lists_apps() {
        let dir = std::env::temp_dir().join("ldp-test-mono-vben");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("pnpm-workspace.yaml"), "packages:\n  - 'internal/*'\n  - 'internal/lint-configs/*'\n  - 'packages/*'\n  - 'packages/@core/*'\n  - 'packages/@core/base/*'\n  - 'packages/@core/ui-kit/*'\n  - 'packages/effects/*'\n  - 'apps/*'\n  - 'scripts/*'\n").unwrap();
        fs::write(dir.join("package.json"), r#"{"name":"vben-admin-monorepo","private":true,"scripts":{"build":"turbo run build"}}"#).unwrap();
        fs::write(dir.join("pnpm-lock.yaml"), "").unwrap();

        let web = dir.join("apps/web-ele");
        write_pkg(&web, r#"{"name":"@vben/web-ele","dependencies":{"vue":"^3","@demo/packages-types":"workspace:*"},"scripts":{"build":"vite build"}}"#);
        fs::write(web.join("index.html"), "<div id=app></div>").unwrap();
        write_pkg(&dir.join("apps/backend-mock"), r#"{"name":"@vben/backend-mock","dependencies":{"nitro":"^2"},"scripts":{"build":"nitro build"}}"#);

        let libs = [
            "packages/types", "packages/utils", "packages/stores", "packages/locales",
            "packages/constants", "packages/icons", "packages/styles", "packages/preferences",
            "packages/@core/base/design", "packages/@core/base/icons", "packages/@core/base/shared", "packages/@core/base/typings",
            "packages/@core/ui-kit/form-ui", "packages/@core/ui-kit/layout-ui", "packages/@core/ui-kit/menu-ui",
            "packages/@core/ui-kit/popup-ui", "packages/@core/ui-kit/shadcn-ui", "packages/@core/ui-kit/tabs-ui",
            "packages/effects/access", "packages/effects/common-ui", "packages/effects/hooks",
            "packages/effects/layouts", "packages/effects/plugins", "packages/effects/request",
            "packages/@core/composables", "packages/@core/preferences",
        ];
        for rel in libs {
            let name = format!("@demo/{}", rel.replace('/', "-"));
            write_pkg(&dir.join(rel), &format!(r#"{{"name":"{name}","main":"src/index.ts","scripts":{{"build":"tsdown"}}}}"#));
        }

        let tools = [
            "internal/tailwind-config", "internal/tsconfig", "internal/vite-config", "internal/node-utils",
            "internal/lint-configs/commitlint-config", "internal/lint-configs/eslint-config",
            "internal/lint-configs/oxfmt-config", "internal/lint-configs/oxlint-config",
            "internal/lint-configs/stylelint-config", "scripts/turbo-run", "scripts/vsh",
        ];
        for rel in tools {
            write_pkg(&dir.join(rel), r#"{"private":true}"#);
        }

        let r = infer_project(dir.to_str().unwrap()).unwrap();
        assert_eq!(r["layout"], "monorepo");
        let cands = r["candidates"].as_array().unwrap();
        let paths: Vec<&str> = cands.iter().filter_map(|c| c["path"].as_str()).collect();
        assert_eq!(paths.len(), 3, "{paths:?}");
        assert!(paths.contains(&"apps/web-ele"), "{paths:?}");
        assert!(paths.contains(&"apps/backend-mock"), "{paths:?}");
        assert!(paths.contains(&"."), "{paths:?}");
        for p in &paths {
            assert!(!p.starts_with("internal/") && !p.starts_with("packages/") && !p.starts_with("scripts/"), "共享库/工具包不应成为候选: {p}");
        }

        let web = cands.iter().find(|c| c["path"] == "apps/web-ele").unwrap();
        assert_eq!(web["kind"], "app");
        assert_eq!(web["runtime"], "static");
        assert_eq!(web["artifactPath"], "dist");
        let mock = cands.iter().find(|c| c["path"] == "apps/backend-mock").unwrap();
        assert_eq!(mock["kind"], "app");
        assert_eq!(mock["runtime"], "server");
        assert_eq!(mock["artifactPath"], ".output");
        let root = cands.iter().find(|c| c["path"] == ".").unwrap();
        assert_eq!(root["kind"], "root");
        assert!(root["reason"].as_str().unwrap().contains("pnpm run build"));

        assert_eq!(r["counts"]["workspaceMembers"], 39);
        assert_eq!(r["counts"]["apps"], 2);
        assert_eq!(r["counts"]["libraries"], 26);
        assert_eq!(r["counts"]["tools"], 11);
        assert_eq!(r["libraries"].as_array().unwrap().len(), 37);
    }

    /// 一个应用都识别不出来时回退为共享库候选，避免用户无路可走。
    #[test]
    fn monorepo_without_apps_falls_back_to_libraries() {
        let dir = std::env::temp_dir().join("ldp-test-mono-fallback");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("pnpm-workspace.yaml"), "packages:\n  - 'packages/*'\n").unwrap();
        fs::write(dir.join("package.json"), r#"{"name":"lib-mono","private":true}"#).unwrap();
        write_pkg(&dir.join("packages/lib-a"), r#"{"name":"@demo/lib-a","main":"src/index.ts","scripts":{"build":"tsc"}}"#);

        let r = infer_project(dir.to_str().unwrap()).unwrap();
        assert_eq!(r["layout"], "monorepo");
        assert_eq!(r["counts"]["apps"], 0);
        let cands = r["candidates"].as_array().unwrap();
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0]["path"], "packages/lib-a");
        assert_eq!(cands[0]["kind"], "lib");
        let warnings: Vec<&str> = r["warnings"].as_array().unwrap().iter().filter_map(|w| w.as_str()).collect();
        assert!(warnings.iter().any(|w| w.contains("未识别出")), "{warnings:?}");
    }

    /// 应用目录下的包即使 private / 名字像配置包，也仍然算应用。
    #[test]
    fn app_dir_wins_over_tooling_heuristics() {
        let dir = std::env::temp_dir().join("ldp-test-mono-appdir");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("pnpm-workspace.yaml"), "packages:\n  - 'apps/*'\n").unwrap();
        fs::write(dir.join("package.json"), r#"{"name":"mono","private":true}"#).unwrap();
        write_pkg(&dir.join("apps/example-config"), r#"{"name":"@demo/example-config","private":true}"#);

        let r = infer_project(dir.to_str().unwrap()).unwrap();
        let cands = r["candidates"].as_array().unwrap();
        assert_eq!(cands.len(), 1, "{cands:?}");
        assert_eq!(cands[0]["path"], "apps/example-config");
        assert_eq!(cands[0]["kind"], "app");
    }

    /// pnpm-workspace.yaml 只放 onlyBuiltDependencies 等配置时不算 monorepo。
    #[test]
    fn pnpm_workspace_config_without_packages_is_single() {
        let dir = std::env::temp_dir().join("ldp-test-pnpm-config-only");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("pnpm-workspace.yaml"), "onlyBuiltDependencies:\n  - esbuild\n").unwrap();
        fs::write(dir.join("package.json"), r#"{"name":"single-app","scripts":{"build":"vite build"}}"#).unwrap();
        write_pkg(&dir.join("apps/foo"), r#"{"name":"foo","scripts":{"build":"vite build"}}"#);

        let r = infer_project(dir.to_str().unwrap()).unwrap();
        assert_eq!(r["layout"], "single");
        assert!(r["candidates"].as_array().unwrap().is_empty());
    }
}

