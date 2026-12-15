<script setup lang="ts">
import { envTagMeta, fmtBytes, fmtMs, fmtTimeShort, runStatusMeta } from '@/lib/format'
import { mergeBuildConfig } from '../lib/buildConfig'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Input } from '@/components/ui/input'
import BuildConfigFields from '@/components/BuildConfigFields.vue'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import TargetDrawer from '@/components/TargetDrawer.vue'
import RecordsDialog from '@/components/RecordsDialog.vue'
import { useSubProjects } from '../composables/useSubProjects'
import SubProjectWizard from '@/components/SubProjectWizard.vue'
import ExpandSubDialog from '@/components/ExpandSubDialog.vue'
import BulkDeployDialog from '@/components/BulkDeployDialog.vue'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'
import { ref, computed, onMounted, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useAppStore } from '../stores/app'
import { useToastStore } from '../stores/toast'
import { useConfirmStore } from '../stores/confirm'
import { api } from '../lib/api'
import type { Project, Target, InferResult, BuildOption, TargetBuildConfig, DeployRun, Release, SubProject } from '../types'

const route = useRoute(); const router = useRouter(); const store = useAppStore(); const toast = useToastStore(); const ask = useConfirmStore()
const id = computed(() => route.params.id as string)
const project = ref<Project | null>(null)
const targets = ref<Target[]>([])
const inferring = ref(false)
const infer = ref<InferResult | null>(null)
const saving = ref(false)
const showTargetDrawer = ref(false)
const editingTarget = ref<Partial<Target> | null>(null)
const editBuild = ref<TargetBuildConfig>({ installMode: 'inherit', installCmd: '', buildCmd: '', artifactPath: '' })
const preview = ref<string[] | null>(null)

// ---- 子项目（逻辑下沉到 useSubProjects）----
const subs = useSubProjects(() => id.value, () => project.value?.rootPath || '')
const { subProjects, selectedSubId, selectedSub, hasSubs, subFullPath, loadSubs, syncFromInfer, syncSubProjects, syncing, expandOpen, expandTargetName, expandChildren, expanding, openExpandSub, confirmExpand, addSubByPath, removeSub, saveSub } = subs
// 当前编辑的构建配置：有子项目时绑定子项目，否则绑定项目根
const bf = computed(() => (hasSubs.value ? selectedSub.value?.buildConfig : project.value?.buildConfig) as TargetBuildConfig | undefined)

const serverOptions = computed(() => store.servers)
const serverName = (sid: string) => store.serverById[sid]?.name || sid

const envLabel = (t?: string) => envTagMeta(t).label

const buildOptions = ref<BuildOption[]>([])
const loadingBuildOptions = ref(false)
const targetsInView = computed(() => hasSubs.value ? targets.value.filter(t => t.subProjectId === selectedSubId.value) : targets.value)

// 历史项目根目录，供下拉选择；也可手填
const recentRuns = computed(() => store.runs.filter(r => r.projectId === id.value).slice(0, 6))
const releaseCount = computed(() => store.releases.filter(r => r.projectId === id.value).length)
const projectReleases = computed(() => store.releases.filter(r => r.projectId === id.value))
const projectBytes = computed(() => projectReleases.value.reduce((a, r) => a + r.sizeBytes, 0))
const onlineVersion = computed(() => {
  const t = targets.value.find(t => t.currentReleaseId)
  return t ? store.releaseById[t.currentReleaseId!]?.version : ''
})
const confidence = computed(() => infer.value?.confidence || project.value?.inferResult?.confidence)
const confidenceText = computed(() => confidence.value === 'high' ? '高置信度' : confidence.value === 'medium' ? '中置信度' : confidence.value === 'low' ? '低置信度' : '待识别')
const stackTitle = computed(() => ({ vue: 'Vue 3 + Vite', node: 'Node.js', php: 'PHP', java: 'Java', unknown: '待确认' } as Record<string, string>)[project.value?.stackType || 'unknown'] || '待确认')
function targetState(t: Target) {
  const list = store.releases.filter(r => r.targetId === t.id)
  if (!t.currentReleaseId) return { label: '尚未部署', cls: 'off' }
  const cur = list.find(r => r.id === t.currentReleaseId)
  if (!cur) return { label: '当前线上', cls: 'ok' }
  const newer = list.filter(r => r.createdAt > cur.createdAt).length
  return newer ? { label: `落后 ${newer} 个版本`, cls: 'warn' } : { label: '当前线上', cls: 'ok' }
}
function targetDeployCount(t: Target) { return store.runs.filter(r => r.targetId === t.id).length }
function targetCmd(t: Target) {
  const m = mergeBuildConfig(project.value, subProjects.value.find(s => s.id === t.subProjectId), t)
  return `${m.buildCmd || '未配置'} → ${m.artifactPath || '—'}`
}
function runVersion(r: DeployRun) {
  return store.releaseById[r.toReleaseId || '']?.version || store.releaseById[r.releaseId || '']?.version || r.id.slice(-12)
}

const recentRoots = computed(() => {
  const seen: string[] = []
  for (const p of store.projects) {
    if (p.rootPath && !seen.includes(p.rootPath)) seen.push(p.rootPath)
  }
  return seen.slice(0, 8)
})

async function browseRoot() {
  saveErr.value = ''
  try {
    const p = await api.pickDirectory()
    if (p && project.value) project.value.rootPath = p
  } catch (e:any) { saveErr.value = String(e?.message || e) }
}

const loadErr = ref('')
async function load() {
  loadErr.value = ''
  try {
    project.value = await api.getProject(id.value)
    if (project.value?.buildConfig && project.value.buildConfig.runInstall === undefined) {
      project.value.buildConfig.runInstall = true
    }
    if (project.value && !project.value.backupLocation) project.value.backupLocation = 'local'
    await store.refreshServers()
    targets.value = await api.listTargets(id.value)
    if (project.value?.inferResult) infer.value = project.value.inferResult
    await loadSubs()
    if (project.value) await syncFromInfer(infer.value)
    if (subProjects.value.length && !selectedSubId.value) selectedSubId.value = subProjects.value[0].id
    if (selectedSubId.value && !subProjects.value.some(s => s.id === selectedSubId.value)) {
      selectedSubId.value = subProjects.value[0]?.id || ''
    }
    await loadBuildOptions()
    // 有未配置的子项目时，自动进入配置向导（跳过过的不会再弹）
    if (project.value && hasSubs.value && subProjects.value.some(s => !isSubConfigured(s))) {
      await openWizard()
    }
  } catch(e:any) { loadErr.value = String(e?.message || e) }
}

async function loadBuildOptions() {
  const path = hasSubs.value ? subFullPath.value : project.value?.rootPath
  if (!path) return
  loadingBuildOptions.value = true
  try { buildOptions.value = await api.listBuildCommands(path) }
  catch { buildOptions.value = [] }
  finally { loadingBuildOptions.value = false }
}

onMounted(load)
watch(id, load)

const layout = computed(() => infer.value?.layout || 'single')
const candidates = computed(() => (infer.value?.candidates || []).filter(c => c.kind !== 'root'))
const candidatesTitle = computed(() => {
  if (layout.value !== 'monorepo') return '该目录下的独立项目'
  return (infer.value?.counts?.apps ?? 0) === 0 ? '未识别出可部署应用，以下为共享库' : 'Monorepo 可部署应用'
})

// ---- 子项目管理 ----
async function ignoreSub(id: string) {
  const sub = subProjects.value.find(s => s.id === id)
  if (!sub) return
  if (!await ask.ask({ title: `忽略「${sub.name}」？`, message: '它不会出现在子项目列表中，重新扫描也不会复活。\n之后可用「恢复忽略项」找回。', danger: true, confirmText: '忽略' })) return
  await saveSub({ ...sub, ignored: true })
  await loadSubs()
  toast.push('info', '已忽略', sub.name)
}

async function restoreIgnored() {
  const list = await api.restoreIgnored(project.value!.id)
  await loadSubs()
  toast.push(list.length ? 'success' : 'info', list.length ? `已恢复 ${list.length} 个` : '没有忽略项')
}

// ---- 多选删除 ----
const multiDelete = ref(false)
const multiSelected = ref<string[]>([])
function toggleMultiDelete() {
  multiDelete.value = !multiDelete.value
  multiSelected.value = []
}
function toggleMulti(id: string) {
  multiSelected.value = multiSelected.value.includes(id)
    ? multiSelected.value.filter(x => x !== id)
    : [...multiSelected.value, id]
}
async function deleteMultiSelected() {
  if (!multiSelected.value.length) return
  const names = multiSelected.value.map(id => subProjects.value.find(s => s.id === id)?.name || '').join('、')
  if (!await ask.ask({ title: `删除 ${multiSelected.value.length} 个子项目？`, message: `将删除：${names}\n及其名下的目标、版本包与运行记录。\n服务器不受影响。\n此操作不可恢复！`, danger: true, confirmText: `删除 ${multiSelected.value.length} 个`, doubleConfirm: true, subject: '所选子项目' })) return
  for (const id of multiSelected.value) {
    try { await api.deleteSubProject(id) } catch (e) { toast.push('error', '删除失败', e instanceof Error ? e.message : String(e)) }
  }
  await loadSubs()
  await store.refreshAfterCascadeDelete()
  toast.push('success', `已删除 ${multiSelected.value.length} 个子项目`)
  multiDelete.value = false
  multiSelected.value = []
}

// ---- 子项目配置向导：逐个完善未配置的子项目 ----
const wizardOpen = ref(false)
const wizardIndex = ref(0)
const wizardSaving = ref(false)
const wizardSub = computed(() => subProjects.value[wizardIndex.value] || null)
const wizardBuildOptions = ref<BuildOption[]>([])
const wizardFullPath = computed(() => {
  const base = (project.value?.rootPath || '').replace(/\/+$/, '')
  return wizardSub.value ? `${base}/${wizardSub.value.path}` : base
})

function isSubConfigured(s: SubProject) {
  const bc: any = s.buildConfig || {}
  return !!bc.configured
}
async function openWizard() {
  // 从第一个未配置的开始；全部已配置则直接关闭
  const first = subProjects.value.findIndex(s => !isSubConfigured(s))
  if (first < 0) { wizardOpen.value = false; return }
  wizardIndex.value = first
  wizardOpen.value = true
  wizardSaving.value = false
  try { wizardBuildOptions.value = await api.listBuildCommands(wizardFullPath.value) } catch { wizardBuildOptions.value = [] }
}

async function wizardSave(advance: boolean) {
  const s = wizardSub.value
  if (!s || !project.value) return
  if (!s.buildConfig.buildCmd?.trim() && !s.buildConfig.artifactPath?.trim()) {
    saveErr.value = '构建命令与产物路径至少要填一个，或选择「跳过」'
    return
  }
  wizardSaving.value = true
  saveErr.value = ''
  try {
    ;(s.buildConfig as any).configured = true
    // 显式 false 必须原样保存：用户取消勾选“执行安装命令”后不能被改回 true
    await api.saveSubProject(s)
    toast.push('success', '子项目配置已保存', s.name)
    if (advance) {
      const next = subProjects.value.findIndex((x, i) => i > wizardIndex.value && !isSubConfigured(x))
      if (next >= 0) {
        wizardIndex.value = next
        try { wizardBuildOptions.value = await api.listBuildCommands(wizardFullPath.value) } catch { wizardBuildOptions.value = [] }
      } else {
        wizardOpen.value = false
        toast.push('success', '全部子项目配置完成')
      }
    } else {
      wizardOpen.value = false
    }
  } catch (e:any) { saveErr.value = String(e?.message || e) }
  finally { wizardSaving.value = false }
}

async function wizardSkip() {
  const s = wizardSub.value
  if (!s) { wizardOpen.value = false; return }
  ;(s.buildConfig as any).configured = true
  try { await api.saveSubProject(s) } catch (e:any) { saveErr.value = String(e?.message || e) }
  toast.push('info', '已跳过', s.name)
  const next = subProjects.value.findIndex((x, i) => i > wizardIndex.value && !isSubConfigured(x))
  if (next >= 0) {
    wizardIndex.value = next
    try { wizardBuildOptions.value = await api.listBuildCommands(wizardFullPath.value) } catch { wizardBuildOptions.value = [] }
  } else {
    wizardOpen.value = false
    toast.push('success', '子项目配置完成', '未配置的以后可随时在详情页补')
  }
}

// ---- 一键部署：弹窗选择要部署的目标 ----
const bulkOpen = ref(false)
const bulkBusy = ref(false)
function openBulkDeploy() {
  bulkOpen.value = true
}
async function runBulkDeploy(ids: string[], opts: { sharedInstall?: boolean } = {}) {
  if (!project.value || !ids.length) return
  const prodNames = ids
    .map(id => targets.value.find(t => t.id === id))
    .filter((t): t is Target => !!t && t.envTag === 'prod')
    .map(t => t.name)
  const installCmd = (project.value.buildConfig.installCmd || '').trim()
  const shared = !!opts.sharedInstall && !!installCmd && ids.length > 1
  bulkBusy.value = true
  saveErr.value = ''
  try {
    await persistBeforeDeploy()
    const warns = await buildWarnings(ids)
    let msg = `将依次发起 ${ids.length} 个部署任务（并行执行、各自弹结果提示）。`
    if (installCmd) msg += shared
      ? `\n\n安装：仓库共享安装一次（${installCmd}），各目标只构建。`
      : '\n\n安装：每个目标各自执行安装（可在目标里单独跳过）。'
    if (prodNames.length) msg += `\n\n其中【生产环境】：${prodNames.join('、')}，请确认。`
    if (warns.length) msg += `\n\n⚠ 构建命令预检：\n${warns.join('\n')}`
    if (!await ask.ask({ title: '开始一键部署？', message: msg, danger: prodNames.length > 0, confirmText: '开始部署' })) return
    if (shared) {
      toast.push('info', '正在共享安装', `${installCmd} · 执行期间请勿关闭窗口`)
      try { await api.runSharedInstall(project.value.id) }
      catch (e:any) {
        toast.push('error', '共享安装失败', `${String(e?.message || e)}\n未发起任何部署。`)
        return
      }
    }
    let firstRunId = ''
    for (const tid of ids) {
      const run = await api.startDeploy(project.value.id, tid, shared ? { skipInstall: true } : undefined)
      if (!firstRunId) firstRunId = run.id
    }
    await store.refreshRuns()
    bulkOpen.value = false
    toast.push('success', `已发起 ${ids.length} 个部署`, '结果会逐个弹提示')
    if (firstRunId) router.push(`/runs/${firstRunId}`)
  } catch (e:any) { saveErr.value = String(e?.message || e) }
  finally { bulkBusy.value = false }
}
const bulkDisplayRows = computed(() => [...targets.value]
  .sort((a, b) => (a.subProjectId || '').localeCompare(b.subProjectId || ''))
  .map(t => ({ id: t.id, subName: subProjects.value.find(s => s.id === t.subProjectId)?.name || '—', name: t.name, envTag: t.envTag, serverLine: `${serverName(t.serverId)} · ${t.remoteDir}` })))
// ---- 删除运行日志 / 运行记录 ----
async function removeRunLog(runId: string) {
  if (!await ask.ask({ title: '删除部署日志？', message: '该次运行的日志文件会被删除，运行记录保留。', danger: true, confirmText: '删除日志' })) return
  try {
    await api.deleteRunLog(runId)
    toast.push('info', '日志已删除')
  } catch (e:any) { saveErr.value = String(e?.message || e) }
}
async function removeRun(runId: string) {
  if (!await ask.ask({ title: '删除运行记录？', message: '将删除该条记录及其日志文件。\n此操作不可恢复！', danger: true, confirmText: '删除', doubleConfirm: true, subject: '运行记录' })) return
  try {
    await api.deleteRun(runId)
    recordsRuns.value = recordsRuns.value.filter(r => r.id !== runId)
    await store.refreshRuns()
    toast.push('info', '运行记录已删除')
  } catch (e:any) { saveErr.value = String(e?.message || e) }
}

const addSubOpen = ref(false)
const addSubPathInput = ref('')

function openAddSub() {
  addSubPathInput.value = ''
  addSubOpen.value = true
}

async function confirmAddSub() {
  const path = addSubPathInput.value.trim()
  if (!path) { saveErr.value = '请输入子目录相对路径'; return }
  addSubOpen.value = false
  saveErr.value = ''
  await addSubByPath(path)
  await load()
}

async function reinferSub() {
  const sub = selectedSub.value
  if (!project.value || !sub) return
  inferring.value = true
  saveErr.value = ''
  try {
    const inf = await api.inferProject(subFullPath.value)
    sub.stackType = inf.stack
    sub.buildConfig.installCmd = inf.installCmd?.value || sub.buildConfig.installCmd
    sub.buildConfig.buildCmd = inf.buildCmd?.value || sub.buildConfig.buildCmd
    sub.buildConfig.artifactPath = inf.artifactPath?.value || sub.buildConfig.artifactPath
    sub.buildConfig.packageManager = inf.packageManager?.value
    sub.inferResult = inf
    infer.value = inf
    await api.saveSubProject(sub)
    await loadBuildOptions()
    toast.push('success', '子项目已重新识别', sub.name)
  } catch (e:any) { saveErr.value = String(e?.message || e) }
  finally { inferring.value = false }
}

// 保存：有子项目时保存当前子项目，否则保存项目
async function saveCurrent() {
  if (!project.value) return
  if (!hasSubs.value) { await saveProject(); return }
  const sub = selectedSub.value
  if (!sub) return
  saving.value = true
  saveErr.value = ''
  try {
    const saved = await saveSub(sub)
    savedOk.value = true
    toast.push('success', '子项目已保存', saved.name)
    window.clearTimeout(savedTimer)
    savedTimer = window.setTimeout(() => savedOk.value = false, 2000)
  } catch (e:any) { saveErr.value = String(e?.message || e) }
  finally { saving.value = false }
}

const inheritedBuild = computed(() => {
  // 目标抽屉里的“继承”按该目标所属子项目解析，避免子项目跳过安装时仍显示“执行”
  const sub = subProjects.value.find(s => s.id === editingTarget.value?.subProjectId) || selectedSub.value
  return { ...mergeBuildConfig(project.value, sub), backupLocation: project.value?.backupLocation ?? '' }
})

const editingEffective = computed(() => {
  const tb = editBuild.value
  const tgt = editingTarget.value as Target | null
  const merged = mergeBuildConfig(project.value, selectedSub.value, tgt)
  // 抽屉中的"编辑中"值优先于已保存值（用户正在编辑的就是最新意图）
  const mode = tb.installMode || 'inherit'
  return {
    runInstall: mode === 'run' ? true : mode === 'skip' ? false : merged.runInstall,
    installCmd: (tb.installCmd ?? '').trim() || merged.installCmd,
    buildCmd: (tb.buildCmd ?? '').trim() || merged.buildCmd,
    artifactPath: (tb.artifactPath ?? '').trim() || merged.artifactPath,
  }
})

const effectiveText = computed(() => {
  const e = editingEffective.value
  if (!e) return ''
  const parts: string[] = []
  if (e.installCmd) parts.push(e.runInstall ? e.installCmd : `(跳过安装) ${e.installCmd}`)
  if (e.buildCmd) parts.push(e.buildCmd)
  parts.push(`产物: ${e.artifactPath || '未配置'}`)
  return parts.join(' → ')
})

async function runInfer() {
  if (!project.value) return
  inferring.value = true
  saveErr.value = ''
  try {
    infer.value = await api.inferProject(project.value.rootPath)
    if (project.value && infer.value) {
      project.value.stackType = infer.value.stack
      project.value.buildConfig.installCmd = infer.value.installCmd?.value || project.value.buildConfig.installCmd
      project.value.buildConfig.buildCmd = infer.value.buildCmd?.value || project.value.buildConfig.buildCmd
      project.value.buildConfig.artifactPath = infer.value.artifactPath?.value || project.value.buildConfig.artifactPath
      project.value.buildConfig.packageManager = infer.value.packageManager?.value
      project.value.inferResult = infer.value
    }
  } catch (e:any) { saveErr.value = String(e?.message || e) }
  finally { inferring.value = false }
}

const saveErr = ref('')
const savedOk = ref(false)
let savedTimer: number | undefined
async function saveProject() {
  if (!project.value) return
  saving.value = true
  saveErr.value = ''
  try {
    project.value = await api.saveProject(project.value)
    await store.refreshProjects()
    if (project.value?.buildConfig && project.value.buildConfig.runInstall === undefined) {
      project.value.buildConfig.runInstall = true
    }
    savedOk.value = true
    toast.push('success', '项目已保存', project.value.name)
    window.clearTimeout(savedTimer)
    savedTimer = window.setTimeout(() => savedOk.value = false, 2000)
  } catch (e:any) { saveErr.value = String(e?.message || e) }
  finally { saving.value = false }
}

async function showPreview() {
  if (!project.value) return
  try { preview.value = await api.previewCommands(project.value, selectedSub.value) }
  catch (e:any) { saveErr.value = String(e?.message || e) }
}

const targetErr = ref('')

function openTarget(t?: Target) {
  targetErr.value = ''
  editingTarget.value = t ? {
    ...t,
    postCommands: t.postCommands.map(c => ({...c})),
    buildConfig: { installMode: 'inherit', installCmd: '', buildCmd: '', artifactPath: '', ...(t.buildConfig || {}) },
    backupLocation: t.backupLocation ?? '',
  } : {
    projectId: id.value, serverId: store.servers[0]?.id || '', name: '', remoteDir: '',
    deployMode: 'overwrite', envTag: 'test', postCommands: [],
    buildConfig: { installMode: 'inherit', installCmd: '', buildCmd: '', artifactPath: '' },
    backupLocation: '', subProjectId: hasSubs.value ? selectedSubId.value : null,
  }
  editBuild.value = { installMode: 'inherit', installCmd: '', buildCmd: '', artifactPath: '', ...(editingTarget.value!.buildConfig || {}) }
  preview.value = null
  showTargetDrawer.value = true
}

const savingTarget = ref(false)
async function saveTarget() {
  if (!editingTarget.value) return
  targetErr.value = ''
  savingTarget.value = true
  try {
    if (!editingTarget.value.name) {
      const s = store.serverById[editingTarget.value.serverId || '']
      const dir = (editingTarget.value.remoteDir || '').split('/').filter(Boolean).pop() || 'target'
      editingTarget.value.name = s ? `${s.name} / ${dir}` : dir
    }
    editingTarget.value.buildConfig = { ...editBuild.value }
    await api.saveTarget(editingTarget.value)
    showTargetDrawer.value = false
    await load(); await store.refreshTargets()
  } catch (e:any) { targetErr.value = String(e?.message || e) }
  finally { savingTarget.value = false }
}

async function removeTarget(tid: string) {
  const tg = targets.value.find(x => x.id === tid)
  if (!await ask.ask({ title: '删除目标？', message: `将删除「${tg?.name || tid}」及其部署记录、本地版本包与运行日志。\n服务器不受影响。\n此操作不可恢复！`, danger: true, confirmText: '删除', doubleConfirm: true, subject: '目标' })) return
  try { await api.deleteTarget(tid); await load(); await store.refreshTargets(); await store.refreshRuns(); await store.refreshReleases() }
  catch (e:any) { saveErr.value = String(e?.message || e) }
}

/** 部署前保存：项目 + 子项目（默认全部），确保“执行过的命令”就是界面上记住的命令 */
async function persistBeforeDeploy(subId?: string | null) {
  if (!project.value) return
  project.value = await api.saveProject(project.value)
  const subs = subId ? subProjects.value.filter(s => s.id === subId) : subProjects.value
  for (const s of subs) await saveSub(s)
  await store.refreshProjects()
}

/** 构建命令预检：只返回“当前目录 package.json 里确实没有该脚本”的目标 */
async function buildWarnings(ids: string[]): Promise<string[]> {
  if (!project.value || !ids.length) return []
  try {
    const ws = await api.checkBuildCommands(project.value.id, ids)
    return ws.map(w => `· ${w.targetName}：${w.message}`)
  } catch { return [] }
}

async function deployTarget(tid: string) {
  if (!project.value) return
  saveErr.value = ''
  const t = targets.value.find(x => x.id === tid)
  try {
    await persistBeforeDeploy(t?.subProjectId)
  } catch (e:any) {
    saveErr.value = `保存配置失败：${String(e?.message || e)}`
    return
  }
  const warns = await buildWarnings([tid])
  const warnText = warns.length ? `\n\n⚠ 构建命令预检：\n${warns.join('\n')}` : ''
  if (t?.envTag === 'prod') {
    // 用三级合并后的真实配置做确认，避免“界面显示跳过、实际却安装”的不一致
    const sub = subProjects.value.find(s => s.id === t.subProjectId) || selectedSub.value
    const eff = mergeBuildConfig(project.value, sub, t)
    const installText = !eff.installCmd ? '无' : eff.runInstall ? eff.installCmd : `跳过（${eff.installCmd}）`
    const subLine = sub ? `子项目：${sub.name}\n` : ''
    if (!await ask.ask({ title: '即将部署到【生产环境】', message: `项目：${project.value.name}\n${subLine}目标：${t.name}\n目录：${t.remoteDir}\n\n安装：${installText}\n构建：${eff.buildCmd || '未配置'}\n产物：${eff.artifactPath || '未配置'}${warnText}`, danger: true, confirmText: '确认部署' })) return
  } else if (warns.length) {
    if (!await ask.ask({ title: '构建命令可能无法执行', message: `预检发现：\n\n${warns.join('\n')}\n\n仍然继续部署吗？`, confirmText: '仍然部署' })) return
  }
  try {
    const run = await api.startDeploy(project.value.id, tid)
    await store.refreshRuns()
    router.push(`/runs/${run.id}`)
  } catch (e:any) { saveErr.value = String(e?.message || e) }
}

async function previewTarget() {
  if (!project.value || !editingTarget.value) return
  try {
    editingTarget.value.buildConfig = { ...editBuild.value }
    const sub = subProjects.value.find(s => s.id === editingTarget.value?.subProjectId) || selectedSub.value
    preview.value = await api.previewCommands(project.value, sub, editingTarget.value)
    showTargetDrawer.value = false
  } catch (e:any) { targetErr.value = String(e?.message || e) }
}

// ---- 目标记录 ----
const recordsTarget = ref<Target | null>(null)
const recordsRuns = ref<DeployRun[]>([])
const recordsReleases = ref<Release[]>([])
const recordsLoading = ref(false)
const recordsErr = ref('')

async function openRecords(t: Target) {
  recordsTarget.value = t
  recordsErr.value = ''
  recordsLoading.value = true
  try {
    const [runs, rels] = await Promise.all([
      api.listRuns(200),
      api.listReleases({ targetId: t.id }),
    ])
    recordsRuns.value = runs.filter(r => r.targetId === t.id)
    recordsReleases.value = rels
  } catch (e:any) { recordsErr.value = String(e?.message || e) }
  finally { recordsLoading.value = false }
}


async function reveal(rel?: Release) {
  if (!rel) return
  recordsErr.value = ''
  try { await api.revealPath(rel.artifactPath) }
  catch (e:any) { recordsErr.value = String(e?.message || e) }
}

async function rollbackTo(rel: Release) {
  if (!recordsTarget.value) return
  if (store.targetById[rel.targetId]?.currentReleaseId === rel.id) return
  if (!await ask.ask({ title: '确认回滚？', message: `将用版本 ${rel.version} 的包替换线上当前内容。\n目标：${recordsTarget.value.name}\n目录：${recordsTarget.value.remoteDir}\n\n回滚过程可在运行记录中查看。`, danger: true, confirmText: '确认回滚' })) return
  recordsErr.value = ''
  try {
    const run = await api.startRollback(rel.id, rel.targetId)
    recordsTarget.value = null
    await store.invalidate(['runs','releases','targets'])
    router.push(`/runs/${run.id}`)
  } catch (e:any) { recordsErr.value = String(e?.message || e) }
}
function goRun(id: string) { router.push(`/runs/${id}`) }

async function deleteThisProject() {
  if (!project.value) return
  const n = targets.value.length
  if (!await ask.ask({ title: `删除项目「${project.value.name}」？`, message: `将同时删除：${subProjects.value.length} 个子项目、${n} 个目标及其全部部署记录、本地版本包、运行日志。\n服务器与凭据不受影响。\n此操作不可恢复！`, danger: true, confirmText: '删除', doubleConfirm: true, subject: '项目' })) return
  try {
    await api.deleteProject(project.value.id)
    await store.refreshAfterCascadeDelete()
    toast.push('info', '项目已删除', project.value.name)
    router.push('/projects')
  } catch (e:any) { saveErr.value = String(e?.message || e) }
}

</script>

<template>
  <div v-if="project">
    <div class="page-wrap">
      <div class="page-head">
        <div class="crumb mono">
          <button class="crumb-back" @click="router.push('/projects')">←</button>
          <button class="crumb-link" @click="router.push('/projects')">项目</button>
          <span class="crumb-sep">/</span>
          <span>{{ confidence ? `已识别 · ${confidenceText}` : '项目详情' }}</span>
        </div>
        <div class="title-row">
          <h1 class="page-title">{{ project.name }}</h1>
          <span class="stack" :class="`stack--${project.stackType}`">{{ project.stackType }}</span>
          <span class="grow"></span>
          <span v-if="savedOk" class="saved-ok">✓ 已保存</span>
          <button class="btn btn--ghost btn--sm" @click="showPreview">预览命令</button>
          <button class="btn btn--primary btn--sm" v-if="targets.length" @click="openBulkDeploy">一键部署</button>
          <button class="btn btn--outline btn--sm" @click="saveCurrent" :disabled="saving">{{ saving ? '保存中…' : '保存' }}</button>
          <button class="link-danger" @click="deleteThisProject">删除项目</button>
        </div>
        <div class="detail-meta mono">
          <span>{{ project.rootPath }}</span>
          <span class="meta-sep">·</span>
          <span>{{ targets.length }} 个部署目标</span>
          <template v-if="recentRuns[0]"><span class="meta-sep">·</span><span>最近部署 {{ fmtTimeShort(recentRuns[0].startedAt) }}</span></template>
          <template v-if="onlineVersion"><span class="meta-sep">·</span><span>线上版本 {{ onlineVersion }}</span></template>
        </div>
      </div>
    </div>

    <div class="body detail">
      <div class="detail__col detail__col--main">
        <Alert v-if="loadErr" variant="destructive"><AlertDescription>{{ loadErr }}</AlertDescription></Alert>
        <Alert v-if="saveErr" variant="destructive"><AlertDescription>{{ saveErr }}</AlertDescription></Alert>

        <section class="sec">
          <div class="sec-head">
            <span class="sec-head__n">01</span><span class="sec-head__t">识别结果</span><span class="sec-head__line"></span>
            <button class="link" :disabled="inferring" @click="hasSubs ? reinferSub() : runInfer()">{{ inferring ? '识别中…' : '重新识别' }}</button>
          </div>
          <div class="sec-card">
            <div class="ident-head">
              <span class="ident-title">{{ hasSubs ? selectedSub?.name : stackTitle }}</span>
              <span v-if="confidence" class="conf-pill" :class="`conf-pill--${confidence}`">{{ confidenceText }} · {{ infer?.evidence.length || 0 }} 项证据</span>
            </div>
            <div v-if="infer" class="evidence">
              <span v-for="e in infer.evidence" :key="e" class="src-tag mono">{{ e }}</span>
              <span v-if="!infer.evidence.length" class="faint">未命中特征文件，请手动配置。</span>
            </div>

            <div v-if="hasSubs" class="sub-block">
              <div class="sub-toolbar">
                <span class="sub-toolbar__label">子项目（{{ subProjects.length }}）</span>
                <div class="sub-toolbar__acts">
                  <button class="link" @click="openAddSub">+ 添加</button>
                  <button class="link" @click="syncSubProjects">{{ syncing ? '扫描中…' : '重新扫描' }}</button>
                  <button class="link" @click="restoreIgnored">恢复忽略项</button>
                  <button class="link" @click="toggleMultiDelete">{{ multiDelete ? '取消多选' : '多选删除' }}</button>
                  <button class="link" v-if="selectedSub?.inferResult?.layout && selectedSub.inferResult.layout !== 'single'" @click="openExpandSub(selectedSub!.id)">展开子包</button>
                  <button class="link" v-if="selectedSub && !multiDelete" @click="ignoreSub(selectedSub.id)">忽略</button>
                  <button class="link link--danger" v-if="selectedSub && !multiDelete" @click="removeSub(selectedSub.id)">删除</button>
                  <button class="link link--danger" v-if="multiDelete" :disabled="!multiSelected.length" @click="deleteMultiSelected">删除({{ multiSelected.length }})</button>
                </div>
              </div>
              <Tabs v-if="!multiDelete" v-model="selectedSubId">
                <TabsList class="w-full">
                  <TabsTrigger v-for="s in subProjects" :key="s.id" :value="s.id" class="gap-1.5">
                    <span class="stack" :class="`stack--${s.stackType}`">{{ s.stackType }}</span>
                    {{ s.name }}
                  </TabsTrigger>
                </TabsList>
              </Tabs>
              <div v-else class="sub-multi">
                <button v-for="s in subProjects" :key="s.id" class="sub-tab" :class="{ 'sub-tab--on': multiSelected.includes(s.id), 'sub-tab--danger': multiSelected.includes(s.id) }" @click="toggleMulti(s.id)">
                  <span class="stack" :class="`stack--${s.stackType}`">{{ s.stackType }}</span>
                  {{ s.name }}
                  <span v-if="multiSelected.includes(s.id)" style="color:var(--danger)">✕</span>
                </button>
              </div>
              <div class="hint">子项目路径：<span class="mono">{{ selectedSub?.path }}</span></div>
            </div>
            <div v-else-if="layout !== 'single' && candidates.length" class="sub-block">
              <div class="sub-toolbar__label">
                {{ candidatesTitle }} · 共 {{ candidates.length }} 个
              </div>
              <div v-for="c in candidates" :key="c.path" class="cand">
                <span class="stack" :class="`stack--${c.stack}`">{{ c.stack }}</span>
                <span class="cand__path mono">{{ c.path }}</span>
                <span v-if="c.runtime === 'server'" class="cand__tag">服务端</span>
                <span class="faint" style="font-size:var(--t-2xs)">{{ c.manifest }} · 产物 {{ c.artifactPath || '—' }}</span>
                <span class="grow"></span>
              </div>
              <button class="btn btn--secondary btn--sm" style="align-self:flex-start" @click="syncSubProjects">{{ syncing ? '生成中…' : '生成子项目' }}</button>
              <span class="hint">点「生成子项目」把这些应用登记为子项目，每个子项目可独立配置构建命令并挂载自己的部署目标。共享库和工具包不会出现在这里；也可以不生成，直接用根目录构建（如 turbo run build）。</span>
            </div>

            <div v-if="bf && !hasSubs" class="field-row">
              <label class="infer-field"><div class="infer-field__label">技术栈</div>
                <Select v-model="project.stackType">
                  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
                  <SelectContent>
                    <SelectItem value="vue">vue</SelectItem><SelectItem value="node">node</SelectItem><SelectItem value="php">php</SelectItem><SelectItem value="java">java</SelectItem><SelectItem value="unknown">unknown</SelectItem>
                  </SelectContent>
                </Select>
              </label>
              <label class="infer-field"><div class="infer-field__label">依赖策略</div>
                <Select v-model="project.depStrategy">
                  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
                  <SelectContent>
                    <SelectItem value="remote">远端安装</SelectItem><SelectItem value="local">本地随包上传</SelectItem>
                  </SelectContent>
                </Select>
              </label>
            </div>

            <BuildConfigFields
              v-if="bf"
              :config="bf"
              :options="buildOptions"
              :loading="loadingBuildOptions"
              show-install-toggle
              :inherited-run-install="project?.buildConfig?.runInstall !== false"
              :monorepo="hasSubs ? selectedSub?.inferResult?.layout === 'monorepo' : (infer?.layout === 'monorepo')"
              :browse-root="hasSubs ? subFullPath : (project?.rootPath || '')"
            />
            <Alert v-if="infer?.warnings?.length && !hasSubs"><AlertDescription><div v-for="w in infer.warnings" :key="w">{{ w }}</div></AlertDescription></Alert>
            <div v-if="preview" class="cmd-block"><div v-for="(c,i) in preview" :key="i" class="cmd-block__row"><span class="cmd-block__cwd">{{ i+1 }}</span><span class="cmd-block__cmd grow">{{ c }}</span></div></div>
          </div>
        </section>

        <section class="sec">
          <div class="sec-head">
            <span class="sec-head__n">02</span><span class="sec-head__t">部署目标</span><span class="sec-head__line"></span>
            <button class="link" @click="openTarget()">+ 添加目标</button>
          </div>
          <div v-if="!targetsInView.length" class="sec-card">
            <div class="empty" style="padding:28px 20px"><div class="empty__title">还没有目标</div><div class="empty__desc">先在「服务器」页配好主机，再在这里只填目录。</div></div>
          </div>
          <div v-else class="sec-card sec-card--flush">
            <div v-for="t in targetsInView" :key="t.id" class="target-row">
              <div class="target-main">
                <div class="target-title">
                  {{ t.name }}
                  <span class="env-tag">{{ envLabel(t.envTag) }}</span>
                  <span class="target-state" :class="`target-state--${targetState(t).cls}`">{{ targetState(t).label }}</span>
                </div>
                <div class="target-meta">{{ serverName(t.serverId) }} · <span class="mono">{{ t.remoteDir }}</span> · 就地覆盖 · 第 {{ targetDeployCount(t) }} 次部署</div>
              </div>
              <div class="target-cmd mono">{{ targetCmd(t) }}</div>
              <div class="target-acts">
                <button class="link" @click="openRecords(t)">记录</button>
                <button class="link" @click="openTarget(t)">编辑</button>
                <button class="link link--danger row-del" @click="removeTarget(t.id)">删除</button>
                <button class="btn btn--soft btn--sm" @click="deployTarget(t.id)">部署</button>
              </div>
            </div>
          </div>
        </section>

        <section class="sec">
          <div class="sec-head">
            <span class="sec-head__n">03</span><span class="sec-head__t">最近部署</span><span class="sec-head__line"></span>
            <button class="link" @click="router.push('/releases')">查看全部 ›</button>
          </div>
          <div v-if="!recentRuns.length" class="sec-card">
            <div class="empty" style="padding:24px 20px"><div class="empty__desc">还没有部署记录。</div></div>
          </div>
          <div v-else class="sec-card sec-card--flush">
            <div class="run-head">
              <span class="rh rh--ver">版本</span><span class="rh rh--tgt">目标</span><span class="rh rh--dur">耗时</span><span class="rh rh--st">状态</span><span class="rh rh--time">时间</span>
            </div>
            <div v-for="r in recentRuns.slice(0,3)" :key="r.id" class="run-row" @click="goRun(r.id)">
              <span class="rr rr--ver mono">{{ runVersion(r) }}</span>
              <span class="rr rr--tgt">{{ store.targetById[r.targetId]?.name || '目标' }}</span>
              <span class="rr rr--dur mono">{{ r.finishedAt ? fmtMs(r.finishedAt - r.startedAt) : '—' }}</span>
              <span class="rr rr--st"><span class="status-dot" :class="r.status==='SUCCESS'?'status-dot--ok':r.status==='FAILED'?'status-dot--fail':'status-dot--off'">{{ runStatusMeta(r.status, r.type === 'rollback').t }}</span></span>
              <span class="rr rr--time mono">{{ fmtTimeShort(r.startedAt) }}</span>
            </div>
          </div>
        </section>
      </div>

      <aside class="detail__col detail__col--rail">
        <section class="rail-card">
          <div class="rail-head"><span class="rail-label">PROJECT <em>/ 项目信息</em></span><span class="rail-meta">编辑中</span></div>
          <label class="field"><span class="label">名称</span><Input v-model="project.name" /></label>
          <label class="field"><span class="label">根目录</span>
            <div class="row row--gap">
              <Input class="mono grow" v-model="project.rootPath" list="recent-roots-detail" />
              <datalist id="recent-roots-detail">
                <option v-for="r in recentRoots" :key="r" :value="r">{{ r }}</option>
              </datalist>
              <button class="btn btn--outline btn--sm" @click="browseRoot">浏览…</button>
            </div>
          </label>
          <div class="rail-note">版本包保存在 <span class="mono">{{ store.platform?.appDir || '本机数据目录' }}/releases</span> 下；删除项目会把这些本地版本包一并删除。</div>
        </section>

        <section class="rail-card">
          <div class="rail-head"><span class="rail-label">RETENTION <em>/ 保留与用量</em></span></div>
          <div class="kv"><span>本地版本</span><b>{{ releaseCount }} 个</b></div>
          <div class="kv"><span>保留策略</span><b>{{ store.settings.keepReleases }} 个 / {{ store.settings.autoCleanup ? '自动清理' : '手动清理' }}</b></div>
          <div class="kv"><span>项目占用</span><b>{{ fmtBytes(projectBytes) }}</b></div>
        </section>

        <div class="info-box info-box--accent">
          <div class="info-box__k mono">部署方式</div>
          <div class="info-box__d">产物直接解压到 <span class="mono">{{ targetsInView[0]?.remoteDir || '/www/shop' }}</span>（就地覆盖）；每次成功的产物同时存入本地版本库，回滚时重新上传该版本包，不重新构建。</div>
        </div>

        <div class="info-box info-box--danger">
          <div class="info-box__k mono">DANGER <span>/ 危险操作</span></div>
          <div class="info-box__d">删除项目会移除配置、{{ targets.length }} 个目标及其本地版本包与运行日志；远端目录不受影响。</div>
        </div>
      </aside>
    </div>

    <TargetDrawer
      :open="showTargetDrawer"
      :target="editingTarget"
      :edit-build="editBuild"
      :server-options="serverOptions"
      :inherited="inheritedBuild"
      :build-options="buildOptions"
      :loading-options="loadingBuildOptions"
      :monorepo="selectedSub?.inferResult?.layout === 'monorepo'"
      :browse-root="subFullPath"
      :effective-text="effectiveText"
      :err="targetErr"
      :saving="savingTarget"
      @update:open="showTargetDrawer = $event"
      @save="saveTarget"
      @preview="previewTarget"
      @remove="editingTarget?.id && (showTargetDrawer = false, removeTarget(editingTarget.id))"
    />

    <RecordsDialog
      :open="!!recordsTarget"
      :target="recordsTarget"
      :runs="recordsRuns"
      :releases="recordsReleases"
      :loading="recordsLoading"
      :err="recordsErr"
      @update:open="(v: boolean) => recordsTarget = v ? recordsTarget : null"
      @go-run="goRun"
      @remove-run-log="removeRunLog"
      @remove-run="removeRun"
      @rollback="rollbackTo"
      @reveal="reveal"
    />

    <Dialog :open="addSubOpen" @update:open="addSubOpen = $event">
      <DialogContent class="max-w-[520px]">
        <DialogHeader>
          <DialogTitle>添加子项目</DialogTitle>
          <DialogDescription>输入相对项目根目录的路径（可包含多级），保存时会自动识别技术栈与构建命令。</DialogDescription>
        </DialogHeader>
        <label class="field"><span class="label">子目录相对路径</span>
          <Input class="mono" v-model="addSubPathInput" placeholder="如 backend-admin/packages/web 或 love-api" @keydown.enter="confirmAddSub" />
        </label>
        <div class="hint" style="margin-top:var(--s-3)">示例：<span class="mono">backend-admin/packages/web-ele</span></div>
        <DialogFooter>
          <Button variant="outline" @click="addSubOpen=false">取消</Button>
          <Button @click="confirmAddSub">添加并识别</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <ExpandSubDialog
      :open="expandOpen"
      :sub-name="expandTargetName"
      :children="expandChildren"
      :busy="expanding"
      @update:open="expandOpen = $event"
      @confirm="confirmExpand"
    />

    <SubProjectWizard
      :open="wizardOpen"
      :sub="wizardSub"
      :index="wizardIndex"
      :total="subProjects.length"
      :full-path="wizardFullPath"
      :options="wizardBuildOptions"
      :saving="wizardSaving"
      :err="saveErr"
      :inherited-run-install="project?.buildConfig?.runInstall !== false"
      @save="wizardSave"
      @skip="wizardSkip"
      @close="wizardOpen = false"
    />
<BulkDeployDialog
      :open="bulkOpen"
      :rows="bulkDisplayRows"
      :busy="bulkBusy"
      :install-cmd="(project?.buildConfig?.installCmd || '').trim()"
      @update:open="bulkOpen = $event"
      @start="runBulkDeploy"
    />
  </div>
</template>

<style scoped>
.page-wrap { padding: 22px var(--s-9) 4px; display:flex; flex-direction:column; gap:10px; }
.crumb { display:flex; align-items:center; gap:7px; font-size:10px; letter-spacing:.04em; color:var(--text-tertiary); }
.crumb-back, .crumb-link { border:0; background:transparent; padding:0; font-family:inherit; font-size:10px; color:var(--text-tertiary); cursor:pointer; letter-spacing:inherit; }
.crumb-link:hover { color:var(--text-primary); }
.crumb-sep { color:var(--text-disabled); }
.title-row { display:flex; align-items:center; gap:10px; flex-wrap:wrap; min-height:46px; }
.page-title { font-size:40px; line-height:1.15; font-weight:500; letter-spacing:-.025em; margin:0; color:var(--text-primary); }
.grow { flex:1; }
.detail-meta { display:flex; flex-wrap:wrap; align-items:center; gap:6px; font-size:10.5px; color:var(--text-tertiary); }
.meta-sep { color:var(--text-disabled); }
.saved-ok { font-size:var(--t-xs); color:var(--success); }
.link-danger { border:0; background:transparent; padding:0; font-family:inherit; font-size:var(--t-xs); color:var(--danger); cursor:pointer; }
.link-danger:hover { text-decoration:underline; }
.body { padding: 18px var(--s-9) 24px; }
.detail { display:grid; grid-template-columns:minmax(0,1fr) 328px; gap:24px; align-items:start; }
.detail__col { display:flex; flex-direction:column; gap:20px; min-width:0; }
.detail__col--rail { gap:14px; }
.field { display:flex; flex-direction:column; gap:var(--s-2); }
.field-row { display:grid; grid-template-columns:1fr 1fr; gap:16px; }
.infer-field { display:flex; flex-direction:column; gap:6px; }
.infer-field__label { font-size:var(--t-xs); color:var(--text-secondary); font-weight:500; }
.sec { display:flex; flex-direction:column; gap:10px; }
.sec-card { background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); padding:16px 20px; display:flex; flex-direction:column; gap:14px; }
.sec-card--flush { padding:0; gap:0; overflow:hidden; }
.ident-head { display:flex; align-items:center; gap:12px; }
.ident-title { font-size:17px; font-weight:600; letter-spacing:-.015em; color:var(--text-primary); }
.conf-pill { display:inline-flex; align-items:center; height:20px; padding:0 8px; border-radius:4px; background:var(--accent-weak); border:1px solid var(--accent-border); font-family:var(--font-mono); font-size:9.5px; color:var(--accent); }
.conf-pill--medium { background:var(--warning-weak); border-color:var(--warning-border); color:var(--warning); }
.conf-pill--low { background:var(--bg-inset); border-color:var(--border-default); color:var(--text-tertiary); }
.evidence { display:flex; flex-wrap:wrap; align-items:center; gap:6px; }
.sub-block { display:flex; flex-direction:column; gap:10px; padding:12px 14px; background:var(--bg-inset); border:1px solid var(--border-subtle); border-radius:var(--r-sm); }
.sub-toolbar { display:flex; align-items:center; justify-content:space-between; gap:12px; flex-wrap:wrap; }
.sub-toolbar__label { font-size:var(--t-xs); font-weight:500; color:var(--text-secondary); }
.sub-toolbar__acts { display:flex; align-items:center; gap:12px; flex-wrap:wrap; }
.sub-multi { display:flex; flex-wrap:wrap; gap:6px; }
.sub-tab { display:flex; align-items:center; gap:6px; padding:5px 9px; border-radius:var(--r-sm); border:1px solid var(--border-default); background:var(--bg-surface); color:var(--text-secondary); cursor:pointer; font-size:var(--t-xs); font-family:inherit; }
.sub-tab:hover { border-color:var(--border-strong); color:var(--text-primary); }
.sub-tab--on { background:var(--accent-weak); border-color:var(--accent-border); color:var(--text-primary); }
.sub-tab--danger { border-color:color-mix(in srgb, var(--danger) 55%, transparent); }
.cand { display:flex; align-items:center; gap:10px; font-size:var(--t-sm); }
.cand__path { font-size:var(--t-xs); }
.cand__tag { flex:none; height:16px; padding:0 5px; display:inline-flex; align-items:center; border:1px solid var(--warning-border); border-radius:var(--r-xs); background:var(--warning-weak); color:var(--warning); font-size:9.5px; }
.target-row { display:flex; align-items:center; gap:16px; padding:16px 20px; border-bottom:1px solid var(--border-subtle); }
.target-row:last-child { border-bottom:none; }
.target-row:hover { background:var(--bg-inset); }
.target-main { flex:1; min-width:0; }
.target-title { display:flex; align-items:center; gap:8px; font-size:var(--t-base); font-weight:600; color:var(--text-primary); }
.env-tag { padding:1px 5px; border-radius:3px; background:var(--accent-weak); border:1px solid var(--accent-border); font-family:var(--font-mono); font-size:9px; font-weight:500; color:var(--accent); }
.target-state { font-size:10px; font-weight:500; }
.target-state--ok { color:var(--success); }
.target-state--warn { color:var(--warning); }
.target-state--off { color:var(--text-disabled); }
.target-meta { margin-top:5px; font-size:10.5px; color:var(--text-tertiary); }
.target-cmd { flex:none; max-width:210px; font-size:10px; color:var(--text-disabled); text-align:right; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.target-acts { flex:none; display:flex; align-items:center; gap:10px; }
.target-acts .btn { margin-left:2px; }
.row-del { opacity:0; transition:opacity var(--dur-fast) var(--ease); }
.target-row:hover .row-del { opacity:1; }
.run-head { display:flex; align-items:center; gap:16px; padding:8px 20px; border-bottom:1px solid var(--border-subtle); font-family:var(--font-mono); font-size:9.5px; letter-spacing:.05em; color:var(--text-tertiary); }
.rh--ver { flex:1; } .rh--tgt { width:200px; } .rh--dur { width:80px; } .rh--st { width:90px; } .rh--time { width:100px; }
.run-row { display:flex; align-items:center; gap:16px; padding:11px 20px; border-bottom:1px solid var(--border-subtle); cursor:pointer; }
.run-row:last-child { border-bottom:none; }
.run-row:hover { background:var(--bg-inset); }
.rr { font-size:var(--t-xs); color:var(--text-secondary); }
.rr--ver { flex:1; color:var(--text-primary); font-size:var(--t-sm); }
.rr--tgt { width:200px; }
.rr--dur { width:80px; color:var(--text-tertiary); }
.rr--st { width:90px; }
.rr--time { width:100px; color:var(--text-tertiary); }
.rail-card { background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); padding:16px 18px; display:flex; flex-direction:column; gap:12px; }
.rail-head { display:flex; align-items:center; justify-content:space-between; gap:8px; }
.rail-label { font-family:var(--font-mono); font-size:10px; letter-spacing:.06em; color:var(--text-secondary); }
.rail-label em { font-style:normal; color:var(--text-tertiary); letter-spacing:.02em; }
.rail-meta { font-size:10px; color:var(--text-disabled); }
.rail-note { font-size:10px; line-height:1.6; color:var(--text-disabled); }
.kv { display:flex; align-items:center; justify-content:space-between; gap:12px; font-size:var(--t-xs); color:var(--text-secondary); }
.kv b { font-weight:500; color:var(--text-primary); font-family:var(--font-mono); font-size:var(--t-xs); }
.info-box { padding:12px 14px; border-radius:var(--r-sm); border:1px solid var(--border-default); }
.info-box--accent { background:var(--accent-weak); border-color:var(--accent-border); }
.info-box--danger { background:var(--danger-weak); border-color:var(--danger-border); }
.info-box__k { font-size:9.5px; letter-spacing:.05em; color:var(--accent); margin-bottom:5px; }
.info-box--danger .info-box__k { color:var(--danger); }
.info-box__k span { color:var(--text-tertiary); }
.info-box__d { font-size:10.5px; line-height:1.6; color:var(--text-secondary); }
</style>
