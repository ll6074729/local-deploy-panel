import { computed, ref } from 'vue'
import { api } from '../lib/api'
import { joinRel } from '../lib/format'
import { useAppStore } from '../stores/app'
import { useConfirmStore } from '../stores/confirm'
import { useToastStore } from '../stores/toast'
import type { InferResult, SubProject } from '../types'

/**
 * 子项目管理的共用逻辑：加载/同步/展开/添加/删除。
 * 供项目详情页（与将来的其它入口）复用。
 */
export function useSubProjects(projectId: () => string, rootPath: () => string) {
  const store = useAppStore()
  const ask = useConfirmStore()
  const toast = useToastStore()

  const subProjects = ref<SubProject[]>([])
  const selectedSubId = ref('')
  const selectedSub = computed(() => subProjects.value.find(s => s.id === selectedSubId.value) || null)
  const hasSubs = computed(() => subProjects.value.length > 0)
  const selectedSubPath = computed(() => selectedSub.value?.path || '')
  const subFullPath = computed(() => selectedSub.value ? joinRel(rootPath(), selectedSub.value.path) : rootPath())

  async function loadSubs() {
    subProjects.value = await api.listSubProjects(projectId())
    if (subProjects.value.length && !subProjects.value.some(s => s.id === selectedSubId.value)) {
      selectedSubId.value = subProjects.value[0].id
    }
    if (selectedSubId.value && !subProjects.value.some(s => s.id === selectedSubId.value)) {
      selectedSubId.value = subProjects.value[0]?.id || ''
    }
  }

  /** 多项目/monorepo 目录：候选同步为子项目（幂等） */
  async function syncFromInfer(inferResult: InferResult | null) {
    if ((inferResult?.layout || 'single') === 'single') return
    if (!subProjects.value.length) {
      try {
        subProjects.value = await api.syncSubProjects(projectId())
        await store.refreshProjects()
      } catch { /* 忽略 */ }
    }
  }

  const syncing = ref(false)
  async function syncSubProjects() {
    if (!await ask.ask({
      title: '重新扫描子项目？',
      message: '将把子项目列表与磁盘实际状态对齐：\n· 独立项目会登记/更新\n· 已不存在的子项目会被移除（含其目标与记录）',
      danger: true, confirmText: '重新扫描',
    })) return
    syncing.value = true
    try {
      subProjects.value = await api.syncSubProjects(projectId())
      if (subProjects.value.length && !subProjects.value.some(s => s.id === selectedSubId.value)) {
        selectedSubId.value = subProjects.value[0].id
      }
      await store.refreshProjects()
      toast.push('success', '子项目已同步', `共 ${subProjects.value.length} 个`)
    } catch (e) {
      toast.push('error', '扫描失败', e instanceof Error ? e.message : String(e))
    } finally { syncing.value = false }
  }

  /** 展开工作区子项目为其内部子包 */
  const expanding = ref(false)
  async function expandSub(id: string) {
    const sub = subProjects.value.find(s => s.id === id)
    if (!sub) return
    if (!await ask.ask({
      title: '展开为内部子包？',
      message: `将把「${sub.name}」展开为其内部子包（第一层），并删除它自身的配置项。\n继续？`,
      danger: true, confirmText: '展开',
    })) return
    expanding.value = true
    try {
      subProjects.value = await api.expandSubProject(id)
      selectedSubId.value = subProjects.value[0]?.id || ''
      await store.refreshTargets(); await store.refreshRuns(); await store.refreshReleases()
      toast.push('success', '已展开子包', `共 ${subProjects.value.length} 个子项目`)
    } catch (e) {
      toast.push('error', '展开失败', e instanceof Error ? e.message : String(e))
    } finally { expanding.value = false }
  }

  const adding = ref(false)
  async function addSubByPath(rel: string) {
    const path = rel.trim().replace(/^\/+|\/+$/g, '')
    if (!path) return
    adding.value = true
    try {
      const full = joinRel(rootPath(), path)
      const inf = await api.inferProject(full)
      await api.saveSubProject({
        projectId: projectId(), path,
        name: path.split('/').filter(Boolean).pop() || path,
        stackType: inf.stack,
        buildConfig: {
          installCmd: inf.installCmd?.value || '', buildCmd: inf.buildCmd?.value || '',
          artifactPath: inf.artifactPath?.value || '', packageManager: inf.packageManager?.value,
          runInstall: true,
        },
        inferResult: inf,
      })
      await loadSubs()
      toast.push('success', '子项目已添加', path)
    } catch (e) {
      toast.push('error', '添加失败', e instanceof Error ? e.message : String(e))
    } finally { adding.value = false }
  }

  async function removeSub(id: string) {
    const sub = subProjects.value.find(s => s.id === id)
    if (!await ask.ask({
      title: '删除子项目？',
      message: `将删除「${sub?.name || id}」及其名下的目标、版本包与运行记录。\n服务器不受影响。\n此操作不可恢复！`,
      danger: true, confirmText: '删除', doubleConfirm: true, subject: '子项目',
    })) return
    try {
      await api.deleteSubProject(id)
      if (selectedSubId.value === id) selectedSubId.value = ''
      await loadSubs()
      await store.refreshAfterCascadeDelete()
      toast.push('info', '子项目已删除')
    } catch (e) {
      toast.push('error', '删除失败', e instanceof Error ? e.message : String(e))
    }
  }

  async function saveSub(sub: SubProject): Promise<SubProject> {
    const saved = await api.saveSubProject(sub)
    const idx = subProjects.value.findIndex(s => s.id === saved.id)
    if (idx >= 0) subProjects.value[idx] = { ...saved }
    return saved
  }

  return {
    subProjects, selectedSubId, selectedSub, hasSubs,
    selectedSubPath, subFullPath,
    loadSubs, syncFromInfer, syncSubProjects, syncing,
    expandSub, expanding, addSubByPath, adding, removeSub, saveSub,
  }
}
