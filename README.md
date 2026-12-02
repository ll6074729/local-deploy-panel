# Local Deploy Panel（本地部署面板）

> 一个单人本地使用的桌面工具：把「构建 → 打包 → 备份 → 上传 → 切换 → 重启」收敛为选项目、选目标、点部署，全过程可见、失败可回滚。

[![Stars](https://img.shields.io/github/stars/ll6074729/local-deploy-panel?style=flat-square)](https://github.com/ll6074729/local-deploy-panel)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows-lightgrey?style=flat-square)](https://github.com/ll6074729/local-deploy-panel)

本地部署面板使用 Tauri 2 做桌面壳、Vue 3 + TypeScript 做界面，Rust 负责本地构建、打包、SSH 传输与版本管理。项目配置和部署记录保存在本机 SQLite，服务器凭据保存在系统钥匙串。除检查更新时请求 GitHub Releases API 外，项目路径、凭据和日志都不会上传。当前版本为 0.1.1。

## 界面预览

项目列表：自动识别技术栈，一眼看到目标数和最近部署结果。

![项目列表](screenshots/projects.png)

项目详情：monorepo 目录可登记多个子项目，各自有独立构建配置和目标；普通目录则直接显示识别结果。

![项目详情与子项目](screenshots/project-detail.png)

服务器管理：地址和凭据只配一次，多个目标复用同一台服务器。

![服务器管理](screenshots/servers.png)

版本管理：看清哪个版本在线，一键回滚到历史版本。

![版本管理](screenshots/releases.png)

部署运行页：准备 / 传输 / 上线三阶段进度，展开可看八步细节和实时日志。

![部署运行页](screenshots/run.png)

设置：版本保留策略、日志天数、数据占用与清除、检查更新和诊断信息。

![设置页](screenshots/settings.png)

## 适合谁用

- 同时维护 Vue / Node / PHP / Java 等多个技术栈项目的独立开发者或小团队技术负责人
- 项目是 monorepo 或多项目目录，需要挑出某个子包单独部署的人
- 同一台服务器部署到多个目录，需要清楚区分测试与生产目标的人
- 希望看到部署卡在哪一步、失败后能从本地版本包快速回滚的人

## 项目亮点

- **自动识别项目**：选择本地目录后自动判定技术栈，并推断包管理器、安装命令、构建命令与产物路径；每个结论都带置信度和判定依据，可在界面中手动覆盖，还能预览将要执行的命令。
- **monorepo 与多项目目录**：识别 pnpm/npm workspaces、lerna、turbo、nx、rush、Maven modules 等布局，列出候选子包供选择；选中后作为独立「子项目」保存，各自带构建配置，可单独配置目标并部署。
- **服务器集中管理**：主机地址和凭据只在「服务器」页配置一次；项目目标只引用服务器并填写远端目录。换密钥时改一处，所有引用该服务器的目标下次部署自动生效。
- **部署过程可见**：主视图按准备 / 传输 / 上线三个阶段展示进度，可展开八步执行细节和实时日志；部署可中止，生产目标部署前会二次确认。
- **本地版本库与回滚**：每次部署的产物本地留存，支持保留数量配置、自动清理和手动删除；回滚时跳过构建，确认框会明确显示从哪个版本退到哪个版本。
- **凭据不落库**：密码或私钥保存在系统钥匙串，SQLite 只保存引用；远端目录有白名单校验，禁止部署到系统目录。
- **本机数据可控**：设置页可查看数据目录与各部分占用、打开数据目录、一键清除全部本机数据（含钥匙串凭据）；并可手动检查 GitHub Releases 上的新版本。

## 安装

从源码构建需要本机具备：

- Node.js 与 pnpm（CI 使用 Node 24 与 `package.json` 中 `packageManager` 指定的 pnpm 版本；本地以 `pnpm-lock.yaml` 为准）
- Rust 工具链（通过 [rustup](https://rustup.rs/) 安装）
- macOS：Xcode Command Line Tools；Windows：[WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) 与 Visual Studio C++ 构建工具

```bash
git clone https://github.com/ll6074729/local-deploy-panel.git
cd local-deploy-panel
pnpm install
```

以上命令在 macOS / Linux（终端）和 Windows（PowerShell）中均可直接使用。

### 下载安装包

到 [Releases](https://github.com/ll6074729/local-deploy-panel/releases/latest) 下载对应平台的文件：

| 文件 | 平台 |
|---|---|
| `Local Deploy Panel_*_aarch64.dmg` | macOS Apple Silicon（M 系列） |
| `Local Deploy Panel_*_x64-setup.exe` | Windows 10/11 x64 |

**macOS 首次打开提示"已损坏，无法打开"？**

这是 macOS Gatekeeper 的拦截，**应用本身没有损坏**。原因：安装包未做 Apple 开发者签名（签名与公证需 Apple Developer Program，$99/年），从浏览器下载的文件会带上 `com.apple.quarantine` 隔离标记，macOS 对"未签名 + 被隔离"的应用会直接报"已损坏"。

**解决**：在终端执行一次以下命令，清除隔离标记后再打开（每个新版本下载后执行一次）：

```bash
xattr -cr "/Applications/Local Deploy Panel.app"
```

> 说明：
> - 如果还没把 App 拖进「应用程序」文件夹，把路径换成 DMG 挂载目录里的路径即可。
> - 可用 `xattr -l "/Applications/Local Deploy Panel.app"` 确认是否还残留 `com.apple.quarantine`。
> - 提示"已损坏"≠真的损坏：从本机源码构建（`pnpm tauri build`）产物直接打开则不会遇到该提示。
> - 彻底消除该提示需要 Developer ID 证书签名 + 公证（notarization）。当前 CI（`github/workflows/release.yml`）只负责打包和发布，未接入签名。

**Windows**：若 SmartScreen 提示，点击"更多信息 → 仍要运行"。

## 快速开始

```bash
pnpm tauri dev
```

应用启动后，按以下顺序完成首次部署：

1. 进入「项目」→「新建项目」→ 选择本地目录 →「创建并识别」。识别卡会显示技术栈、置信度和判定依据，并填好包管理器、安装命令、构建命令与产物路径；若选的是 monorepo 或多项目目录，再从候选子包中选中要部署的子目录，需要改的字段可直接改，保存。
2. 进入「服务器」→「添加服务器」→ 填写主机、端口、用户名，选择密码或 SSH 密钥认证 → 保存后点「测试连接」。
3. 回到项目详情 →「添加目标」→ 选择上一步配置的服务器，填写远端目录、环境标签和部署模式，按需添加后置命令 → 保存。目标可以挂在根目录，也可以挂在某个子项目下。
4. 在目标卡片上点「部署」。生产标签的目标会先弹出确认框；执行过程中可查看三阶段进度、日志和中止按钮。
5. 进入「版本」可选择历史版本回滚；「设置」可调整版本保留数量、日志保留天数和自动清理，也可查看数据占用、清除全部本机数据或检查新版本。

## 使用示例

前端通过 Tauri `invoke` 调用 Rust 命令，运行事件通过 `ldp://run-event` 推送：

```ts
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

// 推断项目类型与构建配置
const result = await invoke('infer_project', { rootPath: '/path/to/project' })

// 启动一次部署，返回部署记录
const run = await invoke('start_deploy', { projectId, targetId })

// 订阅进度与日志事件
const unlisten = await listen('ldp://run-event', (event) => {
  console.log(event.payload)
})
```

常用命令（实现见 `src-tauri/src/commands/` 与 `src-tauri/src/lib.rs`）：

| 命令                                                                | 用途              |
| ------------------------------------------------------------------- | --------------- |
| `list_projects` / `save_project` / `delete_project`                 | 项目增删改查          |
| `infer_project` / `preview_commands` / `list_build_commands`        | 技术栈推断、命令预览与构建选项  |
| `list_sub_projects` / `save_sub_project` / `delete_sub_project` / `sync_sub_projects` | 子项目 CRUD 与候选扫描同步 |
| `list_servers` / `save_server` / `test_server` / `get_server_refs`  | 服务器管理与连接测试      |
| `list_targets` / `save_target` / `check_target_dir`                 | 目标管理与远端目录校验     |
| `start_deploy` / `start_rollback` / `abort_deploy`                  | 部署、回滚与中止        |
| `get_run` / `list_runs` / `get_run_log`                             | 运行记录与日志回放       |
| `list_releases` / `delete_releases`                                 | 本地版本库管理         |
| `get_settings` / `save_settings` / `get_diagnostics`                | 设置与诊断信息         |
| `get_data_info` / `clear_all_data`                                  | 本机数据占用与一键清除     |
| `check_update` / `open_url`                                         | 检查 GitHub 新版本与打开链接 |
| `pick_directory` / `reveal_path`                                    | 系统目录选择与在文件管理器中显示 |

## 项目结构

```text
src/                       Vue 3 前端
  pages/                   项目、服务器、版本、运行、设置页面
  stores/                  Pinia 状态
  lib/api.ts               Tauri invoke 封装与浏览器 mock
  types/index.ts           前后端共享的数据类型
src-tauri/                 Rust 桌面壳与后端
  commands/                Tauri 命令入口（含子项目、更新检查、数据管理）
  infer/                   项目类型、构建配置与 monorepo 布局推断
  deploy/                  构建、打包、SSH 传输、切换与回滚
  security/                系统钥匙串与路径校验
  db.rs / models.rs        SQLite 存储与数据模型
  tauri.conf.json          窗口、打包与权限配置
.github/workflows/         v* 标签触发的双平台打包与发布
screenshots/               README 界面截图
dist/                      前端构建产物（不纳入版本控制）
```

## 开发与验证

```bash
pnpm dev              # 只启动 Vite 前端，使用浏览器 mock 数据调试界面
pnpm build            # vue-tsc 类型检查 + 前端构建
pnpm tauri dev        # 启动桌面应用
pnpm tauri build      # 构建安装包
cargo test --manifest-path src-tauri/Cargo.toml   # 运行 Rust 单元测试
```

推荐 IDE 配置：VS Code + Vue - Official + Tauri + rust-analyzer 插件。

Rust 侧已有单元测试（推断规则、数据模型、SSH 工具、部署状态等）；推送 `v*` 标签时，`.github/workflows/release.yml` 会在 macOS 与 Windows 上先跑 `cargo test --release`，再构建 DMG / NSIS 安装包并发布到 GitHub Releases。界面与端到端部署流程目前以手动验证为主：新建项目并确认识别结果（含 monorepo 子包选择），配置服务器与目标，分别执行部署、回滚与中止，检查运行日志和版本库清理。

## 现状与边界

- 当前部署执行在 Tauri 壳的 Rust 后端内完成，通过系统 OpenSSH（`ssh` / `scp`）连接远端，独立 CLI sidecar 内核尚未实现。
- 单人本地使用，无账号体系、云端同步、多人协作与审批流。
- 不做 CI/CD 编排、容器与 K8s、灰度发布、断点续传；一次部署只针对一个目标，但一个项目下可配置多个目标与多个子项目。
- 未签名的安装包在 macOS 和 Windows 上可能触发系统安全提示；对外分发前需按平台要求签名与公证。
- 检查更新会向 GitHub Releases API 发起请求；该功能失败不影响本地部署，其余数据均不上传。

## 贡献与 License

欢迎通过 Issue 和 Pull Request 反馈问题、补充技术栈模板与测试用例。

仓库目前没有 LICENSE 文件，许可证类型待维护者补充后再对外声明。
