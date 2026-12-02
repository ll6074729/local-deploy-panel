import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { Project, Server, Target, Release, DeployRun, Settings, LdpEvent, InferResult, BuildOption, SubProject } from '../types'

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
  expandSubProject: (id: string) => call<SubProject[]>('expand_sub_project', { id }),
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

  startDeploy: (projectId: string, targetId: string, opts?: { skipBuild?: boolean }) => call<DeployRun>('start_deploy', { projectId, targetId, opts: opts ?? {} }),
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
  getDataInfo: () => call<{ appDir: string; dbBytes: number; releasesBytes: number; logsBytes: number; cachesBytes: number }>('get_data_info'),
  clearAllData: () => call<void>('clear_all_data'),
  checkUpdate: () => call<{ currentVersion: string; latestVersion?: string; hasUpdate: boolean; releaseUrl: string; notes?: string; publishedAt?: string; assetUrl?: string; assetName?: string }>('check_update'),
  installUpdate: (assetUrl: string, assetName: string) => call<string>('install_update', { assetUrl, assetName }),
  restartApp: () => call<void>('restart_app'),
  openUrl: (url: string) => call<void>('open_url', { url }),
  pickDirectory: () => call<string | null>('pick_directory'),
  revealPath: (path: string) => call<void>('reveal_path', { path }),

  onRunEvent: async (handler: (e: LdpEvent) => void): Promise<UnlistenFn> => {
    if (!isTauri()) return () => {}
    return listen<LdpEvent>('ldp://run-event', (e) => handler(e.payload))
  },
}

// Minimal browser mock so UI can be developed without Tauri
function mock(cmd: string, _args?: any): any {
  if (cmd === 'list_projects') return []
  if (cmd === 'list_servers') return []
  if (cmd === 'list_targets') return []
  if (cmd === 'list_releases') return []
  if (cmd === 'list_runs') return []
  if (cmd === 'get_settings') return { keepReleases: 3, logKeepDays: 30, diskThresholdGb: 20, releaseDir: '', autoCleanup: true }
  if (cmd === 'get_diagnostics') return 'LDP dev mock'
  return null
}
