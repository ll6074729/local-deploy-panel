# AGENTS.md

本文件约定在本仓库工作的 agent / 开发者必须遵守的流程。

## 每次发版必须记录改动

发版不是只打 tag：必须把「当前版本改了什么、新增了什么」写进仓库，否则发布说明无从追溯。

### 发版步骤

1. **改版本号**（四处保持一致）：
   - `package.json`
   - `src-tauri/Cargo.toml`
   - `src-tauri/tauri.conf.json`
   - `src-tauri/Cargo.lock` 中 `name = "local-deploy-panel"` 的 `version`
2. **更新 `CHANGELOG.md`**：在最顶部新增 `## vX.Y.Z · YYYY-MM-DD`，写清楚：
   - 新增（Added）：新功能、新能力
   - 变更（Changed）：行为、交互、识别的变化
   - 修复（Fixed）：修掉的问题
   只写用户能感知的内容，不堆砌 commit 列表。
3. **同步 `README.md`** 中的「当前版本为 x.y.z」。
4. **验证**：
   ```bash
   npx vue-tsc --noEmit
   npm run build
   cd src-tauri && cargo test
   ```
5. **提交**：`release: vX.Y.Z — 一句话主题`，正文列出本次新增与修改（与 CHANGELOG 对应）。
6. **打 tag 并推送**：
   ```bash
   git tag -a vX.Y.Z -m "vX.Y.Z — 一句话主题"
   git push origin main
   git push origin vX.Y.Z
   ```
   推送 `v*` 标签会触发 GitHub Actions：跑测试、打包 macOS dmg / Windows exe，并发布 GitHub Release。
7. **发布后确认**：Actions 全部通过、Release 附带安装包；Release 正文中的改动说明取自 `CHANGELOG.md` 对应版本段落。

### 禁止事项

- 未更新 `CHANGELOG.md` 就发版。
- 复用或强推已存在的 tag。
- 把与本次发布无关的改动混进 release 提交。
