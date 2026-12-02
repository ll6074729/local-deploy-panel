<script setup lang="ts">
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Input } from '@/components/ui/input'
import { Checkbox } from '@/components/ui/checkbox'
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

// ---- 子项目 ----
const subProjects = ref<SubProject[]>([])
const selectedSubId = ref('')
const selectedSub = computed(() => subProjects.value.find(s => s.id === selectedSubId.value) || null)
const hasSubs = computed(() => subProjects.value.length > 0)
const subFullPath = computed(() => {
  const base = (project.value?.rootPath || '').replace(/\/+$/, '')
  return selectedSub.value ? `${base}/${selectedSub.value.path}` : base
})
// 当前编辑的构建配置：有子项目时绑定子项目，否则绑定项目根
const bf = computed(() => (hasSubs.value ? selectedSub.value?.buildConfig : project.value?.buildConfig) as TargetBuildConfig | undefined)

const serverOptions = computed(() => store.servers)
const serverName = (sid: string) => store.serverById[sid]?.name || sid

const envLabel = (t?: string) => !t ? '测试' : t === 'prod' ? '生产' : t === 'preview' ? '预览' : t === 'test' ? '测试' : t
const envVariant = (t?: string) => t === 'prod' ? 'warning' : t === 'preview' ? 'info' : t === 'test' ? 'success' : 'secondary'

const buildOptions = ref<BuildOption[]>([])
const loadingBuildOptions = ref(false)
const targetsInView = computed(() => hasSubs.value ? targets.value.filter(t => t.subProjectId === selectedSubId.value) : targets.value)

// 历史项目根目录，供下拉选择；也可手填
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
    subProjects.value = await api.listSubProjects(id.value)
    // 多项目/monorepo 目录：自动同步子项目列表
    if (project.value && (infer.value?.layout || 'single') !== 'single' && !subProjects.value.length) {
      try {
        subProjects.value = await api.syncSubProjects(id.value)
        await store.refreshProjects()
      } catch { /* 忽略 */ }
    }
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

function pickProjectBuild(cmd: string) {
  if (!project.value || !cmd) return
  project.value.buildConfig.buildCmd = cmd
  const opt = buildOptions.value.find(o => o.cmd === cmd)
  if (opt?.artifactPath && !project.value.buildConfig.artifactPath?.trim()) {
    project.value.buildConfig.artifactPath = opt.artifactPath
  }
}

function pickTargetBuild(cmd: string) {
  editBuild.value.buildCmd = cmd
}

const layout = computed(() => infer.value?.layout || 'single')
const candidates = computed(() => infer.value?.candidates || [])

// ---- 子项目管理 ----
const syncSubs = ref(false)
async function syncSubProjects() {
  if (!project.value) return
  if (!await ask.ask({ title: '重新扫描子项目？', message: '将把子项目列表与磁盘实际状态对齐：\n· 独立项目会登记/更新\n· 已不存在的子项目会被移除（含其目标与记录）', danger: true, confirmText: '重新扫描' })) return
  syncSubs.value = true
  saveErr.value = ''
  try {
    subProjects.value = await api.syncSubProjects(project.value.id)
    if (subProjects.value.length && !subProjects.value.some(s => s.id === selectedSubId.value)) {
      selectedSubId.value = subProjects.value[0].id
    }
    await store.refreshProjects()
    await loadBuildOptions()
    toast.push('success', '子项目已同步', `共 ${subProjects.value.length} 个`)
  } catch (e:any) { saveErr.value = String(e?.message || e) }
  finally { syncSubs.value = false }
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

function wizardPickBuild(cmd: string) {
  const s = wizardSub.value
  if (!s || !cmd) return
  s.buildConfig.buildCmd = cmd
  const opt = wizardBuildOptions.value.find(o => o.cmd === cmd)
  if (opt?.artifactPath && !s.buildConfig.artifactPath?.trim()) {
    s.buildConfig.artifactPath = opt.artifactPath
  }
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
    if (!s.buildConfig.runInstall) s.buildConfig.runInstall = true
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

// 展开工作区子项目为其内部子包
async function expandSub() {
  const sub = selectedSub.value
  if (!project.value || !sub) return
  const n = targets.value.filter(t => t.subProjectId === sub.id).length
  let msg = `将把「${sub.name}」展开为其内部子包（第一层），并删除它自身的配置项。`
  if (n) msg += `\n注意：它名下已有 ${n} 个目标会被一并删除。`
  if (!await ask.ask({ title: '展开为内部子包？', message: msg, danger: true, confirmText: '展开' })) return
  saveErr.value = ''
  try {
    subProjects.value = await api.expandSubProject(sub.id)
    selectedSubId.value = subProjects.value[0]?.id || ''
    await store.refreshTargets(); await store.refreshRuns(); await store.refreshReleases()
    toast.push('success', '已展开子包', `共 ${subProjects.value.length} 个子项目`)
  } catch (e:any) { saveErr.value = String(e?.message || e) }
}

// ---- 一键部署：弹窗选择要部署的目标 ----
const bulkOpen = ref(false)
const bulkSelected = ref<string[]>([])
const bulkBusy = ref(false)
const bulkRows = computed(() => [...targets.value].sort((a, b) => (a.subProjectId || '').localeCompare(b.subProjectId || '')))
function bulkSubName(tid: string) {
  const t = targets.value.find(x => x.id === tid)
  return t ? (subProjects.value.find(s => s.id === t.subProjectId)?.name || '—') : ''
}
function toggleBulk(tid: string) {
  bulkSelected.value = bulkSelected.value.includes(tid)
    ? bulkSelected.value.filter(x => x !== tid)
    : [...bulkSelected.value, tid]
}
function toggleAllBulk() {
  bulkSelected.value = bulkSelected.value.length === bulkRows.value.length ? [] : bulkRows.value.map(t => t.id)
}
function openBulkDeploy() {
  bulkSelected.value = bulkRows.value.map(t => t.id)
  bulkOpen.value = true
}
async function runBulkDeploy() {
  if (!project.value || !bulkSelected.value.length) return
  const prodNames = bulkSelected.value
    .map(id => targets.value.find(t => t.id === id))
    .filter((t): t is Target => !!t && t.envTag === 'prod')
    .map(t => t.name)
  let msg = `将依次发起 ${bulkSelected.value.length} 个部署任务（并行执行、各自弹结果提示）。`
  if (prodNames.length) msg += `\n\n其中【生产环境】：${prodNames.join('、')}，请确认。`
  if (!await ask.ask({ title: '开始一键部署？', message: msg, danger: prodNames.length > 0, confirmText: '开始部署' })) return
  bulkBusy.value = true
  saveErr.value = ''
  try {
    let firstRunId = ''
    for (const tid of bulkSelected.value) {
      const run = await api.startDeploy(project.value.id, tid)
      if (!firstRunId) firstRunId = run.id
    }
    await store.refreshRuns()
    bulkOpen.value = false
    toast.push('success', `已发起 ${bulkSelected.value.length} 个部署`, '结果会逐个弹提示')
    if (firstRunId) router.push(`/runs/${firstRunId}`)
  } catch (e:any) { saveErr.value = String(e?.message || e) }
  finally { bulkBusy.value = false }
}

// ---- 删除运行日志 / 运行记录 ----
async function removeRunLog(runId: string) {
  if (!await ask.ask({ title: '删除部署日志？', message: '该次运行的日志文件会被删除，运行记录保留。', danger: true, confirmText: '删除日志' })) return
  try {
    await api.deleteRunLog(runId)
    toast.push('info', '日志已删除')
  } catch (e:any) { saveErr.value = String(e?.message || e) }
}
async function removeRun(runId: string) {
  if (!await ask.ask({ title: '删除运行记录？', message: '将删除该条记录及其日志文件。', danger: true, confirmText: '删除' })) return
  if (!await ask.ask({ title: '再次确认', message: '真的要删除该运行记录吗？此操作不可恢复。', danger: true, confirmText: '确认删除' })) return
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
  if (!project.value) return
  const rel = addSubPathInput.value.trim().replace(/^\/+|\/+$/g, '')
  if (!rel) { saveErr.value = '请输入子目录相对路径'; return }
  const path = rel
  addSubOpen.value = false
  saveErr.value = ''
  try {
    const full = `${project.value.rootPath.replace(/\/+$/, '')}/${path}`
    const inf = await api.inferProject(full)
    await api.saveSubProject({
      projectId: project.value.id, path, name: path.split('/').filter(Boolean).pop() || path,
      stackType: inf.stack,
      buildConfig: {
        installCmd: inf.installCmd?.value || '', buildCmd: inf.buildCmd?.value || '',
        artifactPath: inf.artifactPath?.value || '', packageManager: inf.packageManager?.value,
        runInstall: true,
      },
      inferResult: inf,
    })
    await load()
    toast.push('success', '子项目已添加', path)
  } catch (e:any) { saveErr.value = String(e?.message || e) }
}

async function removeSub(id: string) {
  const sub = subProjects.value.find(s => s.id === id)
  if (!await ask.ask({ title: '删除子项目？', message: `将删除「${sub?.name || id}」及其名下的目标、版本包与运行记录。\n服务器不受影响。`, danger: true, confirmText: '删除' })) return
  if (!await ask.ask({ title: '再次确认', message: '真的要删除该子项目吗？此操作不可恢复。', danger: true, confirmText: '确认删除' })) return
  try {
    await api.deleteSubProject(id)
    if (selectedSubId.value === id) selectedSubId.value = ''
    await load()
    toast.push('info', '子项目已删除')
  } catch (e:any) { saveErr.value = String(e?.message || e) }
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
    sub.buildConfig.runInstall = sub.buildConfig.runInstall ?? true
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
    const saved = await api.saveSubProject(sub)
    const idx = subProjects.value.findIndex(s => s.id === saved.id)
    if (idx >= 0) subProjects.value[idx] = { ...saved }
    savedOk.value = true
    toast.push('success', '子项目已保存', saved.name)
    window.clearTimeout(savedTimer)
    savedTimer = window.setTimeout(() => savedOk.value = false, 2000)
  } catch (e:any) { saveErr.value = String(e?.message || e) }
  finally { saving.value = false }
}

const inheritedBuild = computed(() => {
  const p = project.value
  return {
    runInstall: p?.buildConfig?.runInstall !== false,
    installCmd: p?.buildConfig?.installCmd?.trim() || '',
    buildCmd: p?.buildConfig?.buildCmd?.trim() || '',
    artifactPath: p?.buildConfig?.artifactPath?.trim() || '',
  }
})

const editingEffective = computed(() => {
  const tb = editBuild.value
  const mode = tb.installMode || 'inherit'
  return {
    runInstall: mode === 'run' ? true : mode === 'skip' ? false : inheritedBuild.value.runInstall,
    installCmd: tb.installCmd?.trim() || inheritedBuild.value.installCmd,
    buildCmd: tb.buildCmd?.trim() || inheritedBuild.value.buildCmd,
    artifactPath: tb.artifactPath?.trim() || inheritedBuild.value.artifactPath,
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
const ENV_PRESETS = ['test', 'preview', 'prod'] as const
const envCustom = ref(false)
const envSelectValue = computed(() => {
  const t = editingTarget.value
  if (!t) return 'test'
  const tag = t.envTag ?? ''
  return envCustom.value ? '__custom__' : (ENV_PRESETS as readonly string[]).includes(tag) ? tag : '__custom__'
})
function onEnvSelect(v: string) {
  const t = editingTarget.value
  if (!t) return
  const tag = t.envTag ?? ''
  if (v === '__custom__') {
    envCustom.value = true
    if ((ENV_PRESETS as readonly string[]).includes(tag)) t.envTag = ''
  } else {
    envCustom.value = false
    t.envTag = v
  }
}

function openTarget(t?: Target) {
  targetErr.value = ''
  editingTarget.value = t ? {
    ...t,
    postCommands: t.postCommands.map(c => ({...c})),
    buildConfig: { installMode: 'inherit', installCmd: '', buildCmd: '', artifactPath: '', ...(t.buildConfig || {}) },
    backupLocation: t.backupLocation ?? '',
  } : {
    projectId: id.value, serverId: store.servers[0]?.id || '', name: '', remoteDir: '',
    deployMode: 'versioned', envTag: 'test', postCommands: [],
    buildConfig: { installMode: 'inherit', installCmd: '', buildCmd: '', artifactPath: '' },
    backupLocation: '', subProjectId: hasSubs.value ? selectedSubId.value : null,
  }
  envCustom.value = !!t && !(ENV_PRESETS as readonly string[]).includes(t.envTag)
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
  if (!await ask.ask({ title: '删除目标？', message: `将删除「${tg?.name || tid}」及其部署记录、本地版本包与运行日志。\n服务器不受影响。`, danger: true, confirmText: '删除' })) return
  if (!await ask.ask({ title: '再次确认', message: '真的要删除该目标吗？此操作不可恢复。', danger: true, confirmText: '确认删除' })) return
  try { await api.deleteTarget(tid); await load(); await store.refreshTargets(); await store.refreshRuns(); await store.refreshReleases() }
  catch (e:any) { saveErr.value = String(e?.message || e) }
}

async function deployTarget(tid: string) {
  if (!project.value) return
  saveErr.value = ''
  // 部署前先保存，确保“执行过的命令”就是记住的命令。
  try {
    project.value = await api.saveProject(project.value)
    await store.refreshProjects()
  } catch (e:any) {
    saveErr.value = `保存项目失败：${String(e?.message || e)}`
    return
  }
  const t = targets.value.find(x => x.id === tid)
  if (t?.envTag === 'prod') {
    const tb = t.buildConfig || {}
    const buildCmd = tb.buildCmd?.trim() || project.value.buildConfig.buildCmd?.trim() || '未配置'
    const artifact = tb.artifactPath?.trim() || project.value.buildConfig.artifactPath?.trim() || '未配置'
    const installMode = tb.installMode || 'inherit'
    const runInstall = installMode === 'run' ? true : installMode === 'skip' ? false : project.value.buildConfig.runInstall !== false
    const install = project.value.buildConfig.installCmd?.trim()
    const installText = !install ? '无' : runInstall ? install : `跳过（${install}）`
    const subLine = selectedSub.value ? `子项目：${selectedSub.value.name}\n` : ''
    if (!await ask.ask({ title: '即将部署到【生产环境】', message: `项目：${project.value.name}\n${subLine}目标：${t.name}\n目录：${t.remoteDir}\n\n安装：${installText}\n构建：${buildCmd}\n产物：${artifact}`, danger: true, confirmText: '确认部署' })) return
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
    preview.value = await api.previewCommands(project.value, selectedSub.value, editingTarget.value)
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

const recordsTab = ref<'runs' | 'files'>('runs')
const recordsRows = computed(() => recordsTab.value === 'runs' ? recordsRuns.value : recordsReleases.value)

function runVariant(s?: string) {
  if (s === 'SUCCESS') return 'success' as const
  if (s === 'FAILED') return 'destructive' as const
  if (s === 'ABORTED') return 'warning' as const
  return 'accent' as const
}
function runStatus(s?: string) {
  if (s === 'SUCCESS') return { t: '成功', c: 'badge--success' }
  if (s === 'FAILED') return { t: '失败', c: 'badge--danger' }
  if (s === 'ABORTED') return { t: '已中止', c: 'badge--warning' }
  if (s === 'CREATED' || s === 'RUNNING') return { t: '进行中', c: 'badge--accent badge--dot' }
  return { t: s || '-', c: '' }
}
function fmtTime(ts?: number) {
  if (!ts) return '-'
  const d = new Date(ts)
  const pad = (x:number) => String(x).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth()+1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`
}
function fmtBytes(n:number){ if(n<1024) return n+' B'; if(n<1048576) return (n/1024).toFixed(1)+' KB'; if(n<1073741824) return (n/1048576).toFixed(1)+' MB'; return (n/1073741824).toFixed(2)+' GB' }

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
    await store.refreshRuns(); await store.refreshReleases(); await store.refreshTargets()
    router.push(`/runs/${run.id}`)
  } catch (e:any) { recordsErr.value = String(e?.message || e) }
}
function goRun(id: string) { router.push(`/runs/${id}`) }

async function deleteThisProject() {
  if (!project.value) return
  const n = targets.value.length
  if (!await ask.ask({ title: `删除项目「${project.value.name}」？`, message: `将同时删除：${subProjects.value.length} 个子项目、${n} 个目标及其全部部署记录、本地版本包、运行日志。\n服务器与凭据不受影响。\n此操作不可恢复！`, danger: true, confirmText: '删除' })) return
  if (!await ask.ask({ title: '再次确认', message: '真的要删除该项目吗？此操作不可恢复。', danger: true, confirmText: '确认删除' })) return
  try {
    await api.deleteProject(project.value.id)
    await store.refreshProjects(); await store.refreshTargets(); await store.refreshRuns(); await store.refreshReleases()
    toast.push('info', '项目已删除', project.value.name)
    router.push('/projects')
  } catch (e:any) { saveErr.value = String(e?.message || e) }
}

function addPostCmd() {
  const t = editingTarget.value
  if (!t) return
  const list = t.postCommands ? [...t.postCommands] : []
  list.push({ id: crypto.randomUUID(), cmd: '', ignoreError: false, timeoutSec: 60 })
  t.postCommands = list
}
function removePostCmd(i: number) {
  const t = editingTarget.value
  if (!t?.postCommands) return
  t.postCommands = t.postCommands.filter((_, idx) => idx !== i)
}
</script>

<template>
  <div v-if="project">
    <div class="toolbar">
      <div class="toolbar__title">
        <Button variant="ghost" size='sm' @click="router.push('/projects')">← 项目</Button>
        <span>{{ project.name }}</span>
        <span class="stack" :class="`stack--${project.stackType}`">{{ project.stackType }}</span>
      </div>
      <div class="row row--gap">
        <span v-if="savedOk" class="saved-ok">已保存 ✓</span>
        <Button variant="secondary" size='sm' @click="showPreview">预览命令</Button>
        <Button size='sm' v-if="targetsInView.length" @click="openBulkDeploy">⚡ 一键部署</Button>
        <Button size='sm' @click="saveCurrent" :disabled="saving">{{ saving ? '保存中…' : '保存' }}</Button>
        <Button variant="destructive" size='sm' @click="deleteThisProject">删除项目</Button>
      </div>
    </div>

    <div class="body detail">
      <div class="detail__col">
        <Alert v-if="loadErr" variant="destructive"><AlertDescription>{{ loadErr }}</AlertDescription></Alert>
        <Alert v-if="saveErr" variant="destructive"><AlertDescription>{{ saveErr }}</AlertDescription></Alert>
        <div class="card">
          <div class="card__head">
            <div class="card__title">
              <template v-if="hasSubs">子项目构建配置 · {{ selectedSub?.name }} <span class="stack" :class="`stack--${selectedSub?.stackType}`">{{ selectedSub?.stackType }}</span></template>
              <template v-else>识别结果 <span v-if="infer" class="conf" :class="infer.confidence==='high'?'conf--high':infer.confidence==='medium'?'conf--mid':'conf--low'">{{ infer.confidence === 'high' ? '高置信度' : infer.confidence === 'medium' ? '中置信度' : '低置信度' }}</span></template>
            </div>
            <Button variant="secondary" size='sm' @click="hasSubs ? reinferSub() : runInfer()" :disabled="inferring">{{ inferring ? '识别中…' : '重新识别' }}</Button>
          </div>
          <div class="card__body" style="display:flex;flex-direction:column;gap:var(--s-4)">
            <div v-if="infer" class="row row--gap" style="flex-wrap:wrap">
              <span v-for="e in infer.evidence" :key="e" class="src-tag">{{ e }}</span>
              <span v-if="!infer.evidence.length" class="faint">未命中特征文件，请手动配置。</span>
            </div>
            <div v-if="hasSubs" class="subprojects">
              <div class="row row--between">
                <div class="infer-field__label">子项目（{{ subProjects.length }}）</div>
                <div class="row row--gap">
                  <Button variant="ghost" size='sm' @click="openAddSub">+ 添加</Button>
                  <Button variant="ghost" size='sm' @click="syncSubProjects" :disabled="syncSubs">{{ syncSubs ? '扫描中…' : '重新扫描' }}</Button>
                  <Button variant="secondary" size='sm' v-if="selectedSub?.inferResult?.layout && selectedSub.inferResult.layout !== 'single'" @click="expandSub">展开子包</Button>
                  <Button variant="destructive" size='sm' v-if="selectedSub" @click="removeSub(selectedSub.id)">删除</Button>
                </div>
              </div>
              <div class="row row--gap" style="flex-wrap:wrap">
                <button
                  v-for="s in subProjects" :key="s.id"
                  class="sub-tab" :class="{ 'sub-tab--on': s.id === selectedSubId }"
                  @click="selectedSubId = s.id; loadBuildOptions()"
                >
                  <span class="stack" :class="`stack--${s.stackType}`">{{ s.stackType }}</span>
                  {{ s.name }}
                  <span class="faint mono" style="font-size:var(--t-2xs)">{{ s.path }}</span>
                </button>
              </div>
              <div class="hint">子项目路径：<span class="mono">{{ selectedSub?.path }}</span> · 每个子项目有独立的构建配置与目标，右上角可删除。</div>
            </div>
            <div v-else-if="layout !== 'single' && candidates.length" class="subprojects">
              <div class="infer-field__label">
                {{ layout === 'monorepo' ? 'Monorepo 子包' : '该目录下的独立项目' }} · 共 {{ candidates.length }} 个
              </div>
              <div v-for="c in candidates" :key="c.path" class="cand">
                <span class="stack" :class="`stack--${c.stack}`">{{ c.stack }}</span>
                <span class="cand__path mono">{{ c.path }}</span>
                <span class="faint" style="font-size:var(--t-2xs)">{{ c.manifest }} · 产物 {{ c.artifactPath || '—' }}</span>
                <span class="grow"></span>
              </div>
              <Button size='sm' style="align-self:flex-start" @click="syncSubProjects" :disabled="syncSubs">{{ syncSubs ? '生成中…' : '生成子项目' }}</Button>
              <span class="hint">点「生成子项目」把这些子目录登记为子项目，每个子项目可独立配置构建命令并挂载自己的部署目标。monorepo 也可不生成，直接用根目录构建命令（如 turbo run build）。</span>
            </div>
            <div v-if="bf" class="field-row">
              <template v-if="!hasSubs">
                <label class="infer-field"><div class="infer-field__label">技术栈</div>
                  <Select v-model="project.stackType">
  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="vue">vue</SelectItem>
      <SelectItem value="node">node</SelectItem>
      <SelectItem value="php">php</SelectItem>
      <SelectItem value="java">java</SelectItem>
      <SelectItem value="unknown">unknown</SelectItem>
  </SelectContent>
</Select>
                </label>
              </template>
              <label class="infer-field"><div class="infer-field__label">包管理器</div><Input class="mono" v-model="bf.packageManager" placeholder="npm / pnpm / yarn / maven..." /></label>
              <div class="infer-field" style="grid-column:1/-1">
                <Checkbox v-model="bf.runInstall">执行安装命令</Checkbox>
                <span class="hint">本地依赖已安装时可关闭，部署时会跳过安装步骤（命令仍保留）。</span>
              </div>
              <label class="infer-field" style="grid-column:1/-1"><div class="infer-field__label">安装命令</div><Input class="mono" v-model="bf.installCmd" :disabled="bf.runInstall === false" placeholder="如 pnpm install --frozen-lockfile" /></label>
              <label class="infer-field" style="grid-column:1/-1">
                <div class="infer-field__label">构建命令</div>
                <Select :model-value="bf.buildCmd || ''" @update:model-value="pickProjectBuild">
  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="">{{ loadingBuildOptions ? '读取配置中…' : '从配置文件选择命令…' }}</SelectItem>
      <SelectItem v-for="o in buildOptions" :key="o.cmd" :value="o.cmd">{{ o.label }}（{{ o.source }}）</SelectItem>
      <SelectItem v-if="bf.buildCmd && !buildOptions.some(o => o.cmd === bf!.buildCmd)" :value="bf.buildCmd">自定义 / 已失效：{{ bf.buildCmd }}</SelectItem>
  </SelectContent>
</Select>
                <Input class="mono" v-model="bf.buildCmd" placeholder="选择后仍可手动修改，如 pnpm build" />
              </label>
              <label class="infer-field"><div class="infer-field__label">产物路径</div><Input class="mono" v-model="bf.artifactPath" placeholder="dist / build / target..." /></label>
              <template v-if="!hasSubs">
                <label class="infer-field"><div class="infer-field__label">依赖策略</div>
                  <Select v-model="project.depStrategy">
  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="remote">远端安装</SelectItem>
      <SelectItem value="local">本地随包上传</SelectItem>
  </SelectContent>
</Select>
                </label>
              </template>
            </div>
            <Alert v-if="infer?.warnings?.length"><AlertDescription><div v-for="w in infer.warnings" :key="w">{{ w }}</div></AlertDescription></Alert>
            <div v-if="preview" class="cmd-block"><div v-for="(c,i) in preview" :key="i" class="cmd-block__row"><span class="cmd-block__cwd">{{ i+1 }}</span><span class="cmd-block__cmd grow">{{ c }}</span></div></div>
          </div>
        </div>

        <div class="card">
          <div class="card__head"><div class="card__title">目标{{ hasSubs && selectedSub ? ` · ${selectedSub.name}` : '' }} <Badge>{{ targetsInView.length }}</Badge></div><Button variant="secondary" size='sm' @click="openTarget()">+ 添加目标</Button></div>
          <div class="card__body" style="display:flex;flex-direction:column;gap:var(--s-2)">
            <div v-if="!targetsInView.length" class="empty" style="padding:var(--s-6)"><div class="empty__title">还没有目标</div><div class="empty__desc">先在「服务器」页配好主机，再在这里只填目录。</div></div>
            <div v-for="t in targetsInView" :key="t.id" class="target">
              <div class="target__main">
                <div class="target__name">{{ t.name }} <Badge :variant="envVariant(t.envTag)">{{ envLabel(t.envTag) }}</Badge></div>
                <div class="target__addr">{{ serverName(t.serverId) }} · <span class="mono">{{ t.remoteDir }}</span> · {{ t.deployMode==='versioned'?'版本目录':'覆盖' }}</div>
                <div v-if="t.buildConfig?.buildCmd || t.buildConfig?.artifactPath" class="target__addr">
                  构建：<span class="mono">{{ t.buildConfig?.buildCmd || '继承项目' }}</span>
                  · 产物：<span class="mono">{{ t.buildConfig?.artifactPath || '继承项目' }}</span>
                </div>
              </div>
              <div class="row row--gap">
                <Button variant="ghost" size='sm' @click="openRecords(t)">记录</Button>
                <Button variant="ghost" size='sm' @click="openTarget(t)">编辑</Button>
                <Button variant="ghost" size='sm' @click="removeTarget(t.id)">删除</Button>
                <Button size='sm' @click="deployTarget(t.id)">部署</Button>
              </div>
            </div>
          </div>
        </div>
      </div>

      <div class="detail__col">
        <div class="card">
          <div class="card__head"><div class="card__title">项目信息</div></div>
          <div class="card__body" style="display:flex;flex-direction:column;gap:var(--s-3)">
            <label class="field"><span class="label">名称</span><Input v-model="project.name" /></label>
            <label class="field"><span class="label">根目录</span>
              <div class="row row--gap">
                <Input class="mono grow" v-model="project.rootPath" list="recent-roots-detail" />
                <datalist id="recent-roots-detail">
                  <option v-for="r in recentRoots" :key="r" :value="r">{{ r }}</option>
                </datalist>
                <Button variant="secondary" size='sm' @click="browseRoot">浏览…</Button>
              </div>
            </label>
            <div class="hint">版本备份位置在「目标」设置里按目标选择（本地版本库 / 线上目标目录）。路径、命令、版本号等技术数据使用等宽字体显示。</div>
          </div>
        </div>
      </div>
    </div>

    <div v-if="showTargetDrawer && editingTarget" class="drawer-host">
      <div class="scrim" @click="showTargetDrawer=false"></div>
      <div class="drawer">
        <div class="drawer__head">
          <div><div class="drawer__title">{{ editingTarget.id ? '编辑目标' : '添加目标' }}</div><div class="hint">只选服务器 + 填目录。主机和凭据在「服务器」页集中管理。</div></div>
          <Button variant="ghost" size='icon-sm' @click="showTargetDrawer=false">✕</Button>
        </div>
        <div class="drawer__body" style="display:flex;flex-direction:column;gap:var(--s-4)">
          <Alert v-if="targetErr" variant="destructive"><AlertDescription>{{ targetErr }}</AlertDescription></Alert>
          <label class="field"><span class="label">服务器</span>
            <Select v-model="editingTarget.serverId">
  <SelectTrigger class="w-full"><SelectValue placeholder="选择服务器" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="" disabled>选择服务器</SelectItem>
      <SelectItem v-for="s in serverOptions" :key="s.id" :value="s.id">{{ s.name }} · {{ s.host }}:{{ s.port }}</SelectItem>
  </SelectContent>
</Select>
            <span class="hint" v-if="!serverOptions.length">还没有服务器，先去 <router-link to="/servers" style="color:var(--accent)">服务器页</router-link> 新建。</span>
          </label>
          <label class="field"><span class="label">远端目录</span><Input class="mono" v-model="editingTarget.remoteDir" placeholder="/www/site-a" /></label>
          <label class="field"><span class="label">目标名称</span><Input v-model="editingTarget.name" placeholder="留空自动生成" /></label>
          <div class="field-row">
            <label class="field"><span class="label">环境标签</span>
              <div class="row row--gap">
                <Select :model-value="envSelectValue" @update:model-value="onEnvSelect">
  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="test">测试</SelectItem>
      <SelectItem value="preview">预览</SelectItem>
      <SelectItem value="prod">生产</SelectItem>
      <SelectItem value="__custom__">自定义…</SelectItem>
  </SelectContent>
</Select>
                <Input v-if="envCustom" v-model="editingTarget.envTag" style="min-width:0" placeholder="如 staging / uat" />
              </div>
            </label>
            <label class="field"><span class="label">备份位置</span>
              <Select v-model="editingTarget.backupLocation">
  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="">继承项目（{{ project.backupLocation === 'remote' ? '线上目标目录' : '本地版本库' }}）</SelectItem>
      <SelectItem value="local">本地版本库</SelectItem>
      <SelectItem value="remote">线上目标目录</SelectItem>
  </SelectContent>
</Select>
            </label>
          </div>
          <div class="hint">部署方式：产物直接解压到你填写的目标目录，不生成 releases / current 等额外目录；版本备份存到上面选择的本地版本库或线上目录。</div>
          <Alert v-if="editingTarget.envTag==='prod'"><AlertDescription>生产目标部署前会要求二次确认，并显示目标、目录和将执行的构建配置与后置命令。</AlertDescription></Alert>

          <div class="build-override">
            <div class="row row--between">
              <span class="label">构建配置（留空继承项目）</span>
              <Button variant="ghost" size='sm' @click="previewTarget">预览生效命令</Button>
            </div>
            <label class="field" style="margin-top:var(--s-2)"><span class="label">安装</span>
              <Select v-model="editBuild.installMode">
  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="inherit">继承项目（{{ inheritedBuild.runInstall ? '执行' : '跳过' }}）</SelectItem>
      <SelectItem value="run">执行安装</SelectItem>
      <SelectItem value="skip">跳过安装</SelectItem>
  </SelectContent>
</Select>
            </label>
            <label class="field" style="margin-top:var(--s-2)"><span class="label">安装命令</span>
              <Input class="mono" v-model="editBuild.installCmd" :placeholder="inheritedBuild.installCmd || '继承项目（未配置）'" />
            </label>
            <label class="field" style="margin-top:var(--s-2)"><span class="label">构建命令</span>
              <Select :model-value="editBuild.buildCmd || ''" @update:model-value="pickTargetBuild">
  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="">继承项目（{{ inheritedBuild.buildCmd || '未配置' }}）</SelectItem>
      <SelectItem v-for="o in buildOptions" :key="o.cmd" :value="o.cmd">{{ o.label }}（{{ o.source }}）</SelectItem>
      <SelectItem v-if="editBuild.buildCmd && !buildOptions.some(o => o.cmd === editBuild.buildCmd)" :value="editBuild.buildCmd">自定义 / 已失效：{{ editBuild.buildCmd }}</SelectItem>
  </SelectContent>
</Select>
              <Input class="mono" v-model="editBuild.buildCmd" :placeholder="inheritedBuild.buildCmd || '继承项目（未配置）'" />
            </label>
            <label class="field" style="margin-top:var(--s-2)"><span class="label">产物路径</span>
              <Input class="mono" v-model="editBuild.artifactPath" :placeholder="inheritedBuild.artifactPath || '继承项目（如 dist）'" />
            </label>
            <div class="hint" style="margin-top:var(--s-2)">当前生效：<span class="mono">{{ effectiveText }}</span></div>
          </div>

          <div class="field">
            <div class="row row--between"><span class="label">后置命令</span><Button variant="ghost" size='sm' @click="addPostCmd">+ 添加</Button></div>
            <div v-for="(c,i) in editingTarget.postCommands" :key="c.id" style="display:grid;grid-template-columns:1fr auto auto auto;gap:var(--s-2);margin-top:var(--s-2);align-items:center">
              <Input class="mono" v-model="c.cmd" placeholder="pm2 restart app" />
              <Input class="mono" v-model.number="c.timeoutSec" style="width:76px" type="number" min="1" />
              <Checkbox v-model="c.ignoreError" class="scale-90">忽略失败</Checkbox>
              <Button variant="ghost" size='sm' @click="removePostCmd(i)">删</Button>
            </div>
          </div>
        </div>
        <div class="drawer__foot">
          <Button variant="ghost" size='default' @click="showTargetDrawer=false">取消</Button>
          <Button size='default' class="grow" @click="saveTarget" :disabled="savingTarget || !editingTarget.serverId || !editingTarget.remoteDir">{{ savingTarget ? '保存中…' : '保存目标' }}</Button>
        </div>
      </div>
    </div>

    <Dialog :open="!!recordsTarget" @update:open="(v: boolean) => { if (!v) recordsTarget = null }">
      <DialogContent class="max-w-[760px] max-h-[80vh] flex flex-col gap-2 p-5">
        <DialogHeader>
          <DialogTitle class="flex items-center justify-between">
            <span>记录 · {{ recordsTarget?.name }} <Badge :variant="envVariant(recordsTarget?.envTag)">{{ envLabel(recordsTarget?.envTag) }}</Badge></span>
            <span class="row row--gap">
              <Button :variant="recordsTab==='runs' ? 'default' : 'secondary'" size='sm' @click="recordsTab='runs'">部署记录 {{ recordsRuns.length }}</Button>
              <Button :variant="recordsTab==='files' ? 'default' : 'secondary'" size='sm' @click="recordsTab='files'">本地版本包 {{ recordsReleases.length }}</Button>
            </span>
          </DialogTitle>
          <DialogDescription><span class="mono">{{ serverName(recordsTarget?.serverId || '') }} · {{ recordsTarget?.remoteDir }}</span></DialogDescription>
        </DialogHeader>
        <div style="overflow:auto;padding-bottom:var(--s-5)">
          <Alert v-if="recordsErr" variant="destructive"><AlertDescription>{{ recordsErr }}</AlertDescription></Alert>
          <div v-if="recordsLoading" class="faint" style="padding:var(--s-4)">加载中…</div>
          <div v-else-if="!recordsRows.length" class="empty" style="padding:var(--s-6)">
            <div class="empty__title">{{ recordsTab==='runs' ? '还没有部署记录' : '还没有本地版本包' }}</div>
            <div class="empty__desc">{{ recordsTab==='runs' ? '首次部署后会在这里看到每次部署/回滚的记录。' : '部署成功后，打包文件会按 日期/项目/环境 存入本地。' }}</div>
          </div>

          <Table>
            <TableHeader><TableRow><TableHead>时间</TableHead><TableHead>类型</TableHead><TableHead>状态</TableHead><TableHead>版本</TableHead><TableHead>说明</TableHead><TableHead></TableHead></TableRow></TableHeader>
            <TableBody>
              <TableRow v-for="r in recordsRuns" :key="r.id">
                <TableCell class="mono" style="font-size:var(--t-sm)">{{ fmtTime(r.startedAt) }}</TableCell>
                <TableCell><Badge :variant="r.type==='rollback' ? 'warning' : 'secondary'">{{ r.type==='rollback'?'回滚':'部署' }}</Badge></TableCell>
                <TableCell><Badge :variant="runVariant(r.status)">{{ runStatus(r.status).t }}</Badge></TableCell>
                <TableCell class="mono" style="font-size:var(--t-sm)">{{ store.releaseById[r.toReleaseId || r.releaseId || '']?.version || '-' }}</TableCell>
                <TableCell style="max-width:200px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap" :title="r.errorMessage || ''">{{ r.errorMessage || (r.steps?.done?.status==='success' ? '部署完成' : '-') }}</TableCell>
                <TableCell class="col-r" style="white-space:nowrap">
                  <Button variant="ghost" size='sm' @click="goRun(r.id)">查看</Button>
                  <Button variant="ghost" size='sm' @click="removeRunLog(r.id)">删日志</Button>
                  <Button variant="ghost" size='sm' @click="removeRun(r.id)">删记录</Button>
                </TableCell>              </TableRow>
            </TableBody>
          </Table>

          <Table>
            <TableHeader><TableRow><TableHead>版本</TableHead><TableHead class="col-r">大小</TableHead><TableHead>打包时间</TableHead><TableHead>位置</TableHead><TableHead>存放路径</TableHead><TableHead></TableHead></TableRow></TableHeader>
            <TableBody>
              <TableRow v-for="r in recordsReleases" :key="r.id">
                <TableCell class="mono cell-strong" style="font-size:var(--t-sm)">
                  {{ r.version }}
                  <div v-if="store.targetById[r.targetId]?.currentReleaseId === r.id" class="ver-live" style="margin-top:3px">当前线上</div>
                </TableCell>
                <TableCell class="col-r mono num" style="font-size:var(--t-sm)">{{ fmtBytes(r.sizeBytes) }}</TableCell>
                <TableCell class="mono" style="font-size:var(--t-sm)">{{ fmtTime(r.createdAt) }}</TableCell>
                <TableCell><Badge :variant="(r.location || 'local')==='remote' ? 'info' : 'secondary'">{{ (r.location || 'local')==='remote'?'线上':'本地' }}</Badge></TableCell>
                <TableCell><div class="mono rec-path" :title="r.artifactPath">{{ r.artifactPath }}</div></TableCell>
                <TableCell class="col-r" style="white-space:nowrap">
                  <Button variant="ghost" size='sm' :disabled="store.targetById[r.targetId]?.currentReleaseId === r.id || r.status !== 'AVAILABLE'"
                    @click="rollbackTo(r)">{{ store.targetById[r.targetId]?.currentReleaseId === r.id ? '已在线' : '回滚到此处' }}</Button>
                  <Button variant="ghost" size='sm' v-if="(r.location || 'local') !== 'remote'" @click="reveal(r)">文件位置</Button>
                </TableCell>
              </TableRow>
            </TableBody>
          </Table>
        </div>
      </DialogContent>
    </Dialog>

    <div v-if="addSubOpen" class="overlay" @click.self="addSubOpen=false">
      <div class="dialog" style="max-width:520px">
        <div class="dialog__head"><div>
          <div class="dialog__title">添加子项目</div>
          <div class="faint" style="font-size:var(--t-xs);margin-top:4px">输入相对项目根目录的路径（可包含多级），保存时会自动识别技术栈与构建命令。</div>
        </div><Button variant="ghost" size='icon-sm' @click="addSubOpen=false">✕</Button></div>
        <div class="dialog__body">
          <label class="field"><span class="label">子目录相对路径</span>
            <Input class="mono" v-model="addSubPathInput" placeholder="如 backend-admin/packages/web 或 love-api" @keydown.enter="confirmAddSub" />
          </label>
          <div class="hint" style="margin-top:var(--s-3)">示例：<span class="mono">backend-admin/packages/web-ele</span></div>
        </div>
        <DialogFooter>
          <Button variant="outline" @click="addSubOpen=false">取消</Button>
          <Button @click="confirmAddSub">添加并识别</Button>
        </DialogFooter>
      </div>
    </div>

    <div v-if="wizardOpen && wizardSub" class="overlay" @click.self="wizardOpen=false">
      <div class="dialog" style="max-width:600px">
        <div class="dialog__head"><div>
          <div class="dialog__title">配置子项目 {{ wizardIndex + 1 }}/{{ subProjects.length }} · {{ wizardSub.name }} <span class="stack" :class="`stack--${wizardSub.stackType}`">{{ wizardSub.stackType }}</span></div>
          <div class="faint" style="font-size:var(--t-xs);margin-top:4px"><span class="mono">{{ wizardFullPath }}</span></div>
        </div><Button variant="ghost" size='icon-sm' @click="wizardOpen=false">✕</Button></div>
        <div class="dialog__body">
          <Alert v-if="saveErr" variant="destructive" class="mb-4"><AlertDescription>{{ saveErr }}</AlertDescription></Alert>
          <label class="field"><span class="label">安装命令（本地依赖已装好可留空）</span>
            <Input class="mono" v-model="wizardSub.buildConfig.installCmd" placeholder="如 pnpm install --frozen-lockfile" />
          </label>
          <label class="field" style="margin-top:var(--s-4)"><span class="label">构建命令</span>
            <Select :model-value="wizardSub.buildConfig.buildCmd || ''" @update:model-value="wizardPickBuild">
  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="">手动填写 / 从配置选择…</SelectItem>
      <SelectItem v-for="o in wizardBuildOptions" :key="o.cmd" :value="o.cmd">{{ o.label }}（{{ o.source }}）</SelectItem>
      <SelectItem v-if="wizardSub.buildConfig.buildCmd && !wizardBuildOptions.some(o => o.cmd === wizardSub!.buildConfig.buildCmd)" :value="wizardSub.buildConfig.buildCmd">自定义 / 已失效：{{ wizardSub.buildConfig.buildCmd }}</SelectItem>
  </SelectContent>
</Select>
            <Input class="mono" v-model="wizardSub.buildConfig.buildCmd" style="margin-top:var(--s-2)" placeholder="如 pnpm run build" />
          </label>
          <label class="field" style="margin-top:var(--s-4)"><span class="label">产物路径</span>
            <Input class="mono" v-model="wizardSub.buildConfig.artifactPath" placeholder="dist / build / target..." />
          </label>
          <div class="hint" style="margin-top:var(--s-3)">配置会在保存后记住；后续可随时在详情页修改。</div>
        </div>
        <DialogFooter class="justify-start">
          <Button variant="ghost" @click="wizardSkip">跳过此子项目</Button>
          <span class="grow"></span>
          <Button variant="secondary" @click="wizardSave(false)" :disabled="wizardSaving">{{ wizardSaving ? '保存中…' : '仅保存' }}</Button>
          <Button @click="wizardSave(true)" :disabled="wizardSaving">{{ wizardSaving ? '保存中…' : '保存并配置下一个' }}</Button>
        </DialogFooter>
      </div>
    </div>

    <div v-if="bulkOpen" class="overlay" @click.self="bulkOpen=false">
      <div class="dialog" style="max-width:640px;display:flex;flex-direction:column;max-height:80vh">
        <div class="dialog__head"><div>
          <div class="dialog__title">⚡ 一键部署</div>
          <div class="faint" style="font-size:var(--t-xs);margin-top:4px">勾选要部署的目标，多个任务并行执行、结果逐个弹提示。</div>
        </div><Button variant="ghost" size='icon-sm' @click="bulkOpen=false">✕</Button></div>
        <div class="dialog__body" style="overflow:auto">
          <div class="row row--between" style="margin-bottom:var(--s-2)">
            <span class="label">已选 {{ bulkSelected.length }} / {{ bulkRows.length }}</span>
            <Button variant="ghost" size='sm' @click="toggleAllBulk">{{ bulkSelected.length === bulkRows.length ? '全不选' : '全选' }}</Button>
          </div>
          <div v-for="t in bulkRows" :key="t.id" class="target" style="cursor:pointer" @click="toggleBulk(t.id)">
            <Checkbox :model-value="bulkSelected.includes(t.id)" @update:model-value="toggleBulk(t.id)" @click.stop />
            <div class="target__main">
              <div class="target__name">{{ bulkSubName(t.id) }} <span class="faint">/</span> {{ t.name }} <Badge :variant="envVariant(t.envTag)">{{ envLabel(t.envTag) }}</Badge></div>
              <div class="target__addr">{{ serverName(t.serverId) }} · <span class="mono">{{ t.remoteDir }}</span></div>
            </div>
          </div>
          <div v-if="!bulkRows.length" class="empty" style="padding:var(--s-6)"><div class="empty__title">还没有可部署的目标</div><div class="empty__desc">先为子项目添加部署目标。</div></div>
        </div>
        <DialogFooter>
          <Button variant="outline" @click="bulkOpen=false">取消</Button>
          <Button class="grow" :disabled="bulkBusy || !bulkSelected.length" @click="runBulkDeploy">{{ bulkBusy ? '发起中…' : `开始部署（${bulkSelected.length}）` }}</Button>
        </DialogFooter>
      </div>
    </div>
  </div>
</template>

<style scoped>
.toolbar { position:sticky; top:0; z-index:10; display:flex; align-items:center; justify-content:space-between; gap:var(--s-4); height:52px; padding:0 var(--s-7); border-bottom:1px solid var(--border-subtle); background:color-mix(in srgb, var(--bg-base) 88%, transparent); backdrop-filter:blur(10px); }
.toolbar__title { font-size:var(--t-md); font-weight:600; display:flex; align-items:center; gap:var(--s-3); }
.body { padding: var(--s-6) var(--s-7) var(--s-8); }
.detail { display:grid; grid-template-columns:minmax(0,1fr) 360px; gap:var(--s-5); align-items:start; }
.detail__col { display:flex; flex-direction:column; gap:var(--s-4); }
.field { display:flex; flex-direction:column; gap:var(--s-2); }
.field-row { display:grid; grid-template-columns:1fr 1fr; gap:var(--s-4); }
.infer-field { display:flex; flex-direction:column; gap:var(--s-2); }
.infer-field__label { font-size:var(--t-sm); color:var(--text-secondary); font-weight:500; }
.target { display:flex; align-items:center; gap:var(--s-3); padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px solid var(--border-subtle); border-radius:var(--r-sm); }
.target__main { flex:1; min-width:0; }
.target__name { font-size:var(--t-base); font-weight:500; display:flex; align-items:center; gap:var(--s-2); }
.target__addr { font-family:var(--font-mono); font-size:var(--t-2xs); color:var(--text-tertiary); margin-top:2px; }
.build-override { display:flex; flex-direction:column; padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px solid var(--border-subtle); border-radius:var(--r-sm); }
.subprojects { display:flex; flex-direction:column; gap:var(--s-2); padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px dashed var(--border-default); border-radius:var(--r-sm); }
.sub-tab { display:flex; align-items:center; gap:var(--s-2); padding:5px var(--s-3); border-radius:var(--r-sm); border:1px solid var(--border-default); background:var(--bg-base); color:var(--text-secondary); cursor:pointer; font-size:var(--t-sm); font-family:inherit; }
.sub-tab:hover { border-color:var(--border-strong); color:var(--text-primary); }
.sub-tab--on { background:var(--bg-active); border-color:var(--accent-border); color:var(--text-primary); }
.cand { display:flex; align-items:center; gap:var(--s-3); font-size:var(--t-sm); }
.cand__path { font-size:var(--t-xs); }
.saved-ok { color:var(--success); font-size:var(--t-sm); font-weight:500; }
.rec-path { font-size:var(--t-2xs); color:var(--text-tertiary); max-width:280px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.ver-live { font-size:var(--t-2xs); color:var(--success); }
</style>
