import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import type { Project, Server, Target, Release, DeployRun, Settings, PlatformInfo } from '../types'
import { api } from '../lib/api'

export const useAppStore = defineStore('app', () => {
  const projects = ref<Project[]>([])
  const servers = ref<Server[]>([])
  const targets = ref<Target[]>([])
  const releases = ref<Release[]>([])
  const runs = ref<DeployRun[]>([])
  const settings = ref<Settings>({ keepReleases: 3, logKeepDays: 30, diskThresholdGb: 20, releaseDir: '', autoCleanup: true })
  /** 真实平台与数据目录（来自后端，界面不写死 macOS 路径） */
  const platform = ref<PlatformInfo | null>(null)
  const loading = ref(false)
  const ready = ref(false)

  const projectById = computed(() => Object.fromEntries(projects.value.map(p => [p.id, p])))
  const serverById = computed(() => Object.fromEntries(servers.value.map(s => [s.id, s])))
  const targetById = computed(() => Object.fromEntries(targets.value.map(t => [t.id, t])))
  const releaseById = computed(() => Object.fromEntries(releases.value.map(r => [r.id, r])))

  async function bootstrap() {
    loading.value = true
    try {
      // 单项失败不应阻断整个应用：每个接口独立处理。
      const [p, s, t, r, ru, set, plat] = await Promise.allSettled([
        api.listProjects(), api.listServers(), api.listTargets(), api.listReleases(), api.listRuns(50), api.getSettings(), api.getPlatformInfo()
      ])
      if (p.status === 'fulfilled') projects.value = p.value
      if (s.status === 'fulfilled') servers.value = s.value
      if (t.status === 'fulfilled') targets.value = t.value
      if (r.status === 'fulfilled') releases.value = r.value
      if (ru.status === 'fulfilled') runs.value = ru.value
      if (set.status === 'fulfilled') settings.value = set.value
      if (plat.status === 'fulfilled') platform.value = plat.value
      ready.value = true
    } finally { loading.value = false }
  }

  async function refreshProjects() { projects.value = await api.listProjects() }
  async function refreshServers() { servers.value = await api.listServers() }
  async function refreshTargets(projectId?: string) { targets.value = await api.listTargets(projectId) }
  async function refreshReleases(filter?: any) { releases.value = await api.listReleases(filter) }
  async function refreshRuns() { runs.value = await api.listRuns(50) }
  async function refreshSettings() { settings.value = await api.getSettings() }
  async function refreshPlatform() { try { platform.value = await api.getPlatformInfo() } catch { /* 平台信息拿不到时界面不显示 */ } }

  /** 级联删除/部署后的失效刷新：调用方声明哪些片段失效，不必记住排列组合 */
  type StoreKind = 'projects' | 'servers' | 'targets' | 'releases' | 'runs' | 'settings'
  const refreshers: Record<StoreKind, () => Promise<unknown>> = {
    projects: refreshProjects,
    servers: refreshServers,
    targets: () => refreshTargets(),
    releases: () => refreshReleases(),
    runs: refreshRuns,
    settings: refreshSettings,
  }
  async function invalidate(kinds: StoreKind[]) {
    const results = await Promise.allSettled(kinds.map(k => refreshers[k]()))
    for (const r of results) if (r.status === 'rejected') console.warn('[store] refresh failed:', r.reason)
  }
  /** 级联删除后的标准失效组合 */
  async function refreshAfterCascadeDelete() {
    await invalidate(['projects', 'targets', 'runs', 'releases'])
  }

  function upsertRun(run: DeployRun) {
    const i = runs.value.findIndex(r => r.id === run.id)
    if (i >= 0) runs.value[i] = run; else runs.value.unshift(run)
  }

  return { projects, servers, targets, releases, runs, settings, platform, loading, ready,
    projectById, serverById, targetById, releaseById,
    bootstrap, refreshProjects, refreshServers, refreshTargets, refreshReleases, refreshRuns, refreshSettings, refreshPlatform,
    invalidate, refreshAfterCascadeDelete, upsertRun }
})
