import { computed, ref } from 'vue'
import { useTask } from './useTask'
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

  const syncTask = useTask()
  const syncing = syncTask.busy
  async function syncSubProjects() {
    if (!await ask.ask({
      title: '重新扫描子项目？',
      message: '将把子项目列表与磁盘实际状态对齐：\n· 独立项目会登记/更新\n· 已不存在的子项目会被移除（含其目标与记录）',
      danger: true, confirmText: '重新扫描',
    })) return
    await syncTask.run(async () => {
      subProjects.value = await api.syncSubProjects(projectId())
      if (subProjects.value.length && !subProjects.value.some(s => s.id === selectedSubId.value)) {
        selectedSubId.value = subProjects.value[0].id
      }
      await store.refreshProjects()
      toast.push('success', '子项目已同步', `共 ${subProjects.value.length} 个`)
    }, { toast: e => toast.push('error', '扫描失败', e.message) })
  }

  /** 展开工作区子项目为其内部子包 */
  const expandTask = useTask()
  const expanding = expandTask.busy
  /** 展开弹窗状态 */
  const expandOpen = ref(false)
  const expandTargetId = ref('')
  const expandTargetName = ref('')
  const expandChildren = ref<{ path: string; name: string; stack: string; manifest: string; buildCmd: string; artifactPath: string; defaultChecked: boolean; kind?: string; runtime?: string; reason?: string }[]>([])

  /** 打开「展开子包」弹窗：拉取内部候选供用户勾选 */
  async function openExpandSub(id: string) {
    const sub = subProjects.value.find(s => s.id === id)
    if (!sub) return
    await expandTask.run(async () => {
      expandTargetId.value = id
      expandTargetName.value = sub.name
      expandChildren.value = await api.listInnerCandidates(id)
      expandOpen.value = true
    }, { toast: e => toast.push('error', '读取子包失败', e.message) })
  }

  /** 确认：只登记用户勾选的子包，替换原工作区子项目 */
  async function confirmExpand(selected: string[]) {
    await expandTask.run(async () => {
      subProjects.value = await api.expandSubProject(expandTargetId.value, selected)
      selectedSubId.value = subProjects.value[0]?.id || ''
      expandOpen.value = false
      await store.refreshTargets(); await store.refreshRuns(); await store.refreshReleases()
      toast.push('success', '已添加所选子包', `共 ${subProjects.value.length} 个子项目`)
    }, { toast: e => toast.push('error', '展开失败', e.message) })
  }

  const addTask = useTask()
  const adding = addTask.busy
  async function addSubByPath(rel: string) {
    const path = rel.trim().replace(/^\/+|\/+$/g, '')
    if (!path) return
    await addTask.run(async () => {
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
    }, { toast: e => toast.push('error', '添加失败', e.message) })
  }

  const removeTask = useTask()
  async function removeSub(id: string) {
    const sub = subProjects.value.find(s => s.id === id)
    if (!await ask.ask({
      title: '删除子项目？',
      message: `将删除「${sub?.name || id}」及其名下的目标、版本包与运行记录。\n服务器不受影响。\n此操作不可恢复！`,
      danger: true, confirmText: '删除', doubleConfirm: true, subject: '子项目',
    })) return
    await removeTask.run(async () => {
      await api.deleteSubProject(id)
      if (selectedSubId.value === id) selectedSubId.value = ''
      await loadSubs()
      await store.refreshAfterCascadeDelete()
      toast.push('info', '子项目已删除')
    }, { toast: e => toast.push('error', '删除失败', e.message) })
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
    expandOpen, expandTargetName, expandChildren, expanding, openExpandSub, confirmExpand, addSubByPath, adding, removeSub, saveSub,
  }
}
