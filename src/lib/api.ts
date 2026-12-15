import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { Project, Server, Target, Release, DeployRun, Settings, LdpEvent, InferResult, BuildOption, SubProject, BuildWarning } from '../types'

const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    console.warn('[mock]', cmd, args)
    return mock(cmd, args) as T
  }
  try {
    return await invoke<T>(cmd, args)
  } catch (e) {
    // seam 上的 adapter：Rust 侧 Result<_, String> 的裸 string 归一为 Error
    if (e instanceof Error) throw e
    if (typeof e === 'string') throw new Error(e)
    const msg = (e as any)?.message ?? String(e)
    throw new Error(msg)
  }
}

export const api = {
  listProjects: () => call<Project[]>('list_projects'),
  getProject: (id: string) => call<Project | null>('get_project', { id }),
  saveProject: (project: Partial<Project>) => call<Project>('save_project', { project }),
  deleteProject: (id: string) => call<void>('delete_project', { id }),
  inferProject: (rootPath: string) => call<InferResult>('infer_project', { rootPath }),
  previewCommands: (project: Partial<Project>, sub?: Partial<SubProject> | null, target?: Partial<Target>) => call<string[]>('preview_commands', { project, sub: sub ?? null, target: target ?? null }),
  listSubProjects: (projectId: string) => call<SubProject[]>('list_sub_projects', { projectId }),
  saveSubProject: (sub: Partial<SubProject>) => call<SubProject>('save_sub_project', { sub }),
  deleteSubProject: (id: string) => call<void>('delete_sub_project', { id }),
  syncSubProjects: (projectId: string) => call<SubProject[]>('sync_sub_projects', { projectId }),
  listInnerCandidates: (id: string) => call<{ path: string; name: string; stack: string; manifest: string; buildCmd: string; artifactPath: string; defaultChecked: boolean; kind?: string; runtime?: string; reason?: string }[]>('list_inner_candidates', { id }),
  expandSubProject: (id: string, selected?: string[]) => call<SubProject[]>('expand_sub_project', { id, selected }),
  restoreIgnored: (projectId: string) => call<SubProject[]>('restore_ignored', { projectId }),
  listBuildCommands: (rootPath: string) => call<BuildOption[]>('list_build_commands', { rootPath }),

  listServers: () => call<Server[]>('list_servers'),
  saveServer: (server: Partial<Server>, credential?: string) => call<Server>('save_server', { server, credential }),
  deleteServer: (id: string) => call<void>('delete_server', { id }),
  testServer: (id: string) => call<{ ok: boolean; message: string; fingerprint?: string }>('test_server', { id }),
  getServerRefs: (id: string) => call<{projectName:string; targetName:string}[]>('get_server_refs', { id }),

  listTargets: (projectId?: string) => call<Target[]>('list_targets', projectId ? { projectId } : {}),
  saveTarget: (target: Partial<Target>) => call<Target>('save_target', { target }),
  deleteTarget: (id: string) => call<void>('delete_target', { id }),
  checkTargetDir: (targetId: string) => call<{ exists: boolean; writable: boolean; message: string }>('check_target_dir', { targetId }),

  listReleases: (filter?: { projectId?: string; targetId?: string }) => call<Release[]>('list_releases', { filter: filter ?? {} }),
  deleteReleases: (ids: string[]) => call<void>('delete_releases', { ids }),

  startDeploy: (projectId: string, targetId: string, opts?: { skipBuild?: boolean; skipInstall?: boolean }) => call<DeployRun>('start_deploy', { projectId, targetId, opts: opts ?? {} }),
  checkBuildCommands: (projectId: string, targetIds: string[]) => call<BuildWarning[]>('check_build_commands', { projectId, targetIds }),
  runSharedInstall: (projectId: string) => call<string>('run_shared_install', { projectId }),
  startRollback: (releaseId: string, targetId: string) => call<DeployRun>('start_rollback', { releaseId, targetId }),
  abortDeploy: (runId: string) => call<void>('abort_deploy', { runId }),
  getRun: (runId: string) => call<DeployRun | null>('get_run', { runId }),
  listRuns: (limit?: number) => call<DeployRun[]>('list_runs', { limit: limit ?? 50 }),
  getRunLog: (runId: string) => call<LdpEvent[]>('get_run_log', { runId }),
  deleteRunLog: (runId: string) => call<void>('delete_run_log', { runId }),
  deleteRun: (runId: string) => call<void>('delete_run', { runId }),

  getSettings: () => call<Settings>('get_settings'),
  saveSettings: (settings: Settings) => call<Settings>('save_settings', { settings }),
  getDiagnostics: () => call<string>('get_diagnostics'),
  getPlatformInfo: () => call<{ os: string; arch: string; appDir: string }>('get_platform_info'),
  getDataInfo: () => call<{ appDir: string; dbBytes: number; releasesBytes: number; logsBytes: number; cachesBytes: number }>('get_data_info'),
  clearAllData: () => call<void>('clear_all_data'),
  checkUpdate: () => call<{ currentVersion: string; latestVersion?: string; hasUpdate: boolean; releaseUrl: string; notes?: string; publishedAt?: string; assetUrl?: string; assetName?: string }>('check_update'),
  installUpdate: (assetUrl: string, assetName: string) => call<string>('install_update', { assetUrl, assetName }),
  restartApp: () => call<void>('restart_app'),
  openUrl: (url: string) => call<void>('open_url', { url }),
  pickDirectory: () => call<string | null>('pick_directory'),
  revealPath: (path: string) => call<void>('reveal_path', { path }),
  listDirs: (path: string) => call<{ name: string; path: string; kind: 'dir' | 'file' }[]>('list_dirs', { path }),

  onRunEvent: async (handler: (e: LdpEvent) => void): Promise<UnlistenFn> => {
    if (!isTauri()) return () => {}
    return listen<LdpEvent>('ldp://run-event', (e) => handler(e.payload))
  },
}

// Minimal browser mock so UI can be developed without Tauri
const MOCK_NOW = 1796191200000
const mockProjects: any[] = [
  { id: 'p1', name: '电商平台 (monorepo)', rootPath: '/Users/demo/ecommerce', stackType: 'vue', buildConfig: { installCmd: 'pnpm install --frozen-lockfile', buildCmd: 'pnpm build', artifactPath: 'dist', packageManager: 'pnpm', runInstall: true }, backupLocation: 'local', depStrategy: 'remote', toolPaths: {}, createdAt: MOCK_NOW - 86400000 * 30 },
  { id: 'p2', name: '订单服务', rootPath: '/Users/demo/order-api', stackType: 'node', buildConfig: { installCmd: 'pnpm install', buildCmd: 'pnpm build', artifactPath: 'dist', packageManager: 'pnpm', runInstall: true }, backupLocation: 'local', depStrategy: 'remote', toolPaths: {}, createdAt: MOCK_NOW - 86400000 * 20 },
  { id: 'p3', name: '客户后台', rootPath: '/Users/demo/admin', stackType: 'php', buildConfig: { installCmd: 'composer install', buildCmd: '', artifactPath: 'public', packageManager: 'composer', runInstall: true }, backupLocation: 'local', depStrategy: 'remote', toolPaths: {}, createdAt: MOCK_NOW - 86400000 * 10 },
]
const mockServers: any[] = [
  { id: 's1', name: '生产机 A', host: '203.0.113.10', port: 22, username: 'deploy', authType: 'key', credentialRef: 'keychain://ldp/s1', lastTestAt: MOCK_NOW - 3600000, lastTestOk: true, createdAt: MOCK_NOW - 86400000 * 30 },
  { id: 's2', name: '测试机', host: '10.0.0.8', port: 22, username: 'deploy', authType: 'password', credentialRef: 'keychain://ldp/s2', lastTestAt: MOCK_NOW - 7200000, lastTestOk: true, createdAt: MOCK_NOW - 86400000 * 28 },
]
const mockSubs: any[] = [
  { id: 'sp1', projectId: 'p1', path: 'apps/shop-web', name: 'shop-web', stackType: 'vue', buildConfig: { configured: true, runInstall: true, installCmd: 'pnpm install --frozen-lockfile', buildCmd: 'pnpm --filter shop-web build', artifactPath: 'apps/shop-web/dist', packageManager: 'pnpm' }, createdAt: MOCK_NOW - 86400000 * 29 },
  { id: 'sp2', projectId: 'p1', path: 'apps/admin-web', name: 'admin-web', stackType: 'vue', buildConfig: { configured: true, runInstall: true, installCmd: 'pnpm install --frozen-lockfile', buildCmd: 'pnpm --filter admin-web build', artifactPath: 'apps/admin-web/dist', packageManager: 'pnpm' }, createdAt: MOCK_NOW - 86400000 * 29 },
  { id: 'sp3', projectId: 'p1', path: 'apps/api', name: 'api', stackType: 'node', buildConfig: { configured: true, runInstall: true, installCmd: 'pnpm install --frozen-lockfile', buildCmd: 'pnpm --filter api build', artifactPath: 'apps/api/dist', packageManager: 'pnpm' }, createdAt: MOCK_NOW - 86400000 * 29 },
]
const mockTargets: any[] = [
  { id: 't1', projectId: 'p1', serverId: 's1', name: 'shop-web / 生产', remoteDir: '/www/shop', deployMode: 'overwrite', envTag: 'prod', postCommands: [], subProjectId: 'sp1', currentReleaseId: 'r1', lastDeployAt: MOCK_NOW - 3600000, createdAt: MOCK_NOW - 86400000 * 29 },
  { id: 't2', projectId: 'p1', serverId: 's2', name: 'shop-web / 测试', remoteDir: '/www/shop-test', deployMode: 'overwrite', envTag: 'test', postCommands: [], subProjectId: 'sp1', lastDeployAt: MOCK_NOW - 86400000, createdAt: MOCK_NOW - 86400000 * 29 },
  { id: 't3', projectId: 'p2', serverId: 's1', name: 'order-api / 生产', remoteDir: '/www/order-api', deployMode: 'overwrite', envTag: 'prod', postCommands: [], subProjectId: null, currentReleaseId: 'r5', createdAt: MOCK_NOW - 86400000 * 20 },
  { id: 't4', projectId: 'p3', serverId: 's2', name: 'admin / 预览', remoteDir: '/www/admin-preview', deployMode: 'overwrite', envTag: 'preview', postCommands: [], subProjectId: null, createdAt: MOCK_NOW - 86400000 * 10 },
]
const mockReleases: any[] = [
  { id: 'r1', projectId: 'p1', targetId: 't1', version: '20261202-1420', artifactPath: 'releases/p1/s1/20261202-1420.tar.gz', sizeBytes: 8388608, status: 'AVAILABLE', location: 'local', createdAt: MOCK_NOW - 3600000 },
  { id: 'r2', projectId: 'p1', targetId: 't1', version: '20261201-2200', artifactPath: 'releases/p1/s1/20261201-2200.tar.gz', sizeBytes: 8178892, status: 'AVAILABLE', location: 'local', createdAt: MOCK_NOW - 86400000 },
  { id: 'r3', projectId: 'p1', targetId: 't1', version: '20261130-1630', artifactPath: 'releases/p1/s1/20261130-1630.tar.gz', sizeBytes: 7864320, status: 'AVAILABLE', location: 'local', createdAt: MOCK_NOW - 86400000 * 2 },
  { id: 'r4', projectId: 'p1', targetId: 't2', version: '20261202-1050', artifactPath: 'releases/p1/s2/20261202-1050.tar.gz', sizeBytes: 8074035, status: 'AVAILABLE', location: 'local', createdAt: MOCK_NOW - 86400000 - 7200000 },
  { id: 'r5', projectId: 'p2', targetId: 't3', version: '20261201-1800', artifactPath: 'releases/p2/s1/20261201-1800.tar.gz', sizeBytes: 2306867, status: 'AVAILABLE', location: 'local', createdAt: MOCK_NOW - 86400000 * 1 - 3600000 },
]
const okSteps = () => ({ precheck: { status: 'success', elapsedMs: 320 }, build: { status: 'success', elapsedMs: 18400 }, pack: { status: 'success', elapsedMs: 2100 }, backup: { status: 'success', elapsedMs: 1800 }, upload: { status: 'success', elapsedMs: 9600 }, switch: { status: 'success', elapsedMs: 1200 }, postAction: { status: 'success', elapsedMs: 900 }, done: { status: 'success', elapsedMs: 40 } })
const mockRuns: any[] = [
  { id: 'run1', projectId: 'p1', targetId: 't1', type: 'deploy', status: 'SUCCESS', toReleaseId: 'r1', startedAt: MOCK_NOW - 3600000, finishedAt: MOCK_NOW - 3570000, logPath: '/logs/run1.log', steps: okSteps(), currentStep: 'done' },
  { id: 'run2', projectId: 'p2', targetId: 't3', type: 'deploy', status: 'FAILED', errorCode: 'BUILD_FAILED', errorMessage: 'pnpm build 退出码 1', startedAt: MOCK_NOW - 86400000, finishedAt: MOCK_NOW - 86400000 + 12000, logPath: '/logs/run2.log', steps: { ...okSteps(), build: { status: 'failed', elapsedMs: 4200, message: 'exit code 1' } } },
]
const mockLogs: any[] = [
  { ts: MOCK_NOW - 3600000, type: 'step', runId: 'run1', step: 'precheck', status: 'running' },
  { ts: MOCK_NOW - 3599000, type: 'log', runId: 'run1', log: '$ pnpm install --frozen-lockfile', level: 'info' },
  { ts: MOCK_NOW - 3595000, type: 'log', runId: 'run1', log: 'Packages: +312', level: 'info' },
  { ts: MOCK_NOW - 3580000, type: 'log', runId: 'run1', log: '$ pnpm --filter shop-web build', level: 'info' },
  { ts: MOCK_NOW - 3575000, type: 'log', runId: 'run1', log: 'vite v6.0.0 building for production...', level: 'info' },
  { ts: MOCK_NOW - 3572000, type: 'log', runId: 'run1', log: '✓ 1240 modules transformed.', level: 'info' },
  { ts: MOCK_NOW - 3570500, type: 'log', runId: 'run1', log: '上传并切换版本完成', level: 'info' },
  { ts: MOCK_NOW - 3570000, type: 'result', runId: 'run1', status: 'SUCCESS' },
]
// 39 个包的 Vben 风格 monorepo：只有 apps/* 是可部署应用，其余是共享库/工具包（与 Rust 识别输出一致）
const mockMonoApps = [
  { path: 'apps/backend-mock', name: 'backend-mock', stack: 'node', artifactPath: '.output', runtime: 'server', reason: '位于应用目录 · 服务端框架 · 有 build 脚本' },
  { path: 'apps/web-ele', name: 'web-ele', stack: 'vue', artifactPath: 'dist', runtime: 'static', reason: '位于应用目录 · 有 index.html · 有 build 脚本' },
]
const mockMonoLibs = [
  'packages/types', 'packages/utils', 'packages/stores', 'packages/locales',
  'packages/constants', 'packages/icons', 'packages/styles', 'packages/preferences',
  'packages/@core/base/design', 'packages/@core/base/icons', 'packages/@core/base/shared', 'packages/@core/base/typings',
  'packages/@core/ui-kit/form-ui', 'packages/@core/ui-kit/layout-ui', 'packages/@core/ui-kit/menu-ui',
  'packages/@core/ui-kit/popup-ui', 'packages/@core/ui-kit/shadcn-ui', 'packages/@core/ui-kit/tabs-ui',
  'packages/effects/access', 'packages/effects/common-ui', 'packages/effects/hooks',
  'packages/effects/layouts', 'packages/effects/plugins', 'packages/effects/request',
  'packages/@core/composables', 'packages/@core/preferences',
]
const mockMonoTools = [
  'internal/tailwind-config', 'internal/tsconfig', 'internal/vite-config', 'internal/node-utils',
  'internal/lint-configs/commitlint-config', 'internal/lint-configs/eslint-config',
  'internal/lint-configs/oxfmt-config', 'internal/lint-configs/oxlint-config',
  'internal/lint-configs/stylelint-config', 'scripts/turbo-run', 'scripts/vsh',
]
const mockInfer: any = {
  stack: 'vue', confidence: 'high', evidence: ['pnpm-workspace.yaml', 'turbo.json', 'apps/web-ele/index.html'], layout: 'monorepo',
  candidates: [
    ...mockMonoApps.map(a => ({ ...a, confidence: 'high', manifest: 'package.json', kind: 'app' })),
    { path: '.', name: 'vben-admin-monorepo', stack: 'node', confidence: 'high', manifest: 'package.json', artifactPath: 'dist', kind: 'root', runtime: 'static', reason: '根构建命令：pnpm run build' },
  ],
  libraries: [
    ...mockMonoLibs.map(p => ({ path: p, name: p.split('/').pop(), stack: 'node', confidence: 'medium', manifest: 'package.json', kind: 'lib', reason: '被其它 workspace 包依赖' })),
    ...mockMonoTools.map(p => ({ path: p, name: p.split('/').pop(), stack: 'node', confidence: 'medium', manifest: 'package.json', kind: 'tool', reason: '工具包 / 工程配置目录' })),
  ],
  counts: { workspaceMembers: 39, apps: 2, libraries: 26, tools: 11 },
  packageManager: { value: 'pnpm', source: 'packageManager 字段', confidence: 'high', customized: false },
  installCmd: { value: 'pnpm install --frozen-lockfile', source: 'pnpm-lock.yaml', confidence: 'high', customized: false },
  buildCmd: { value: 'pnpm build', source: 'package.json scripts', confidence: 'high', customized: false },
  artifactPath: { value: 'dist', source: 'vite.config.ts', confidence: 'medium', customized: false },
  warnings: ['检测到 monorepo 工作区：共 39 个包，其中 2 个可部署应用；26 个共享库、11 个工具包已忽略。'],
}
const mockBuildOptions: any[] = [
  { cmd: 'pnpm --filter shop-web build', label: '构建 shop-web', source: 'package.json scripts', artifactPath: 'apps/shop-web/dist' },
  { cmd: 'pnpm --filter admin-web build', label: '构建 admin-web', source: 'package.json scripts', artifactPath: 'apps/admin-web/dist' },
  { cmd: 'pnpm --filter api build', label: '构建 api', source: 'package.json scripts', artifactPath: 'apps/api/dist' },
]
function mock(cmd: string, args?: any): any {
  if (cmd === 'list_projects') return mockProjects
  if (cmd === 'get_project') return mockProjects.find(p => p.id === args?.id) ?? null
  if (cmd === 'list_servers') return mockServers
  if (cmd === 'list_targets') return args?.projectId ? mockTargets.filter(t => t.projectId === args.projectId) : mockTargets
  if (cmd === 'list_releases') return mockReleases.filter(r => (!args?.filter?.projectId || r.projectId === args.filter.projectId) && (!args?.filter?.targetId || r.targetId === args.filter.targetId))
  if (cmd === 'list_runs') return mockRuns
  if (cmd === 'get_run') return mockRuns.find(r => r.id === args?.runId) ?? null
  if (cmd === 'get_run_log') return mockLogs
  if (cmd === 'list_sub_projects') return mockSubs.filter(s => s.projectId === args?.projectId)
  if (cmd === 'sync_sub_projects') return mockSubs.filter(s => s.projectId === args?.projectId)
  if (cmd === 'list_build_commands') return mockBuildOptions
  if (cmd === 'infer_project') {
    const p = String(args?.rootPath || '').replace(/\/+$/, '')
    const m = p.match(/\/apps\/([^/]+)$/)
    if (!m) return mockInfer
    const name = m[1]
    const isServer = name === 'api' || name === 'backend-mock'
    return {
      ...mockInfer,
      stack: isServer ? 'node' : 'vue',
      layout: 'single',
      candidates: [],
      confidence: 'high',
      evidence: ['package.json', 'vite.config.ts', 'tsconfig.json', 'pnpm-lock.yaml'],
      buildCmd: { value: `pnpm --filter ${name} build`, source: 'package.json scripts', confidence: 'high', customized: false },
      artifactPath: { value: isServer ? '.output' : 'dist', source: isServer ? 'nitro' : 'vite.config.ts', confidence: 'medium', customized: false },
    }
  }
  if (cmd === 'preview_commands') return ['pnpm install --frozen-lockfile', 'pnpm --filter shop-web build', 'tar -czf app.tar.gz apps/shop-web/dist', 'scp app.tar.gz deploy@203.0.113.10:/www/shop', 'ssh deploy@203.0.113.10 "pm2 restart shop"']
  if (cmd === 'get_settings') return { keepReleases: 3, logKeepDays: 30, diskThresholdGb: 20, releaseDir: '/Users/demo/Library/Application Support/Local Deploy Panel/releases', autoCleanup: true }
  if (cmd === 'get_platform_info') return { os: 'macos', arch: 'aarch64', appDir: '/Users/demo/Library/Application Support/Local Deploy Panel' }
  if (cmd === 'get_diagnostics') return 'LDP dev mock\nmacOS 14.5 · Apple Silicon\nnode v22.0.0 · pnpm 9.0.0'
  if (cmd === 'get_data_info') return { appDir: '/Users/demo/Library/Application Support/Local Deploy Panel', dbBytes: 184320, releasesBytes: 16777216, logsBytes: 942080, cachesBytes: 245760 }
  if (cmd === 'check_update') return { currentVersion: '0.1.3', latestVersion: '0.1.3', hasUpdate: false, releaseUrl: 'https://github.com/ll6074729/local-deploy-panel/releases' }
  if (cmd === 'get_server_refs') return []
  if (cmd === 'test_server') return { ok: true, message: 'ok', fingerprint: 'SHA256:mock' }
  if (cmd === 'pick_directory') return '/Users/demo/ecommerce'
  if (cmd === 'start_deploy' || cmd === 'start_rollback') {
    const target = mockTargets.find(t => t.id === args?.targetId)
    const base = mockRuns[0]
    const now = Date.now()
    const run: DeployRun = {
      ...base,
      id: 'run-' + now + '-' + Math.random().toString(36).slice(2, 6),
      projectId: target?.projectId || base.projectId,
      targetId: args?.targetId || base.targetId,
      type: cmd === 'start_rollback' ? 'rollback' : 'deploy',
      status: 'SUCCESS',
      startedAt: now - 32000,
      finishedAt: now,
    }
    mockRuns.unshift(run)
    return run
  }
  if (cmd === 'abort_deploy' || cmd === 'delete_run_log' || cmd === 'delete_releases' || cmd === 'delete_run') return undefined
  if (cmd === 'run_shared_install') return 'pnpm install --frozen-lockfile'
  if (cmd === 'check_build_commands') return []
  return null
}
