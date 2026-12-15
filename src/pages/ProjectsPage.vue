<script setup lang="ts">
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Input } from '@/components/ui/input'
import { Button } from '@/components/ui/button'
import { ref, computed, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useAppStore } from '../stores/app'
import { useConfirmStore } from '../stores/confirm'
import { useToastStore } from '../stores/toast'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import BulkDeployDialog from '@/components/BulkDeployDialog.vue'
import DeployMonitorDialog from '@/components/DeployMonitorDialog.vue'
import { mergeBuildConfig } from '@/lib/buildConfig'
import { fmtBytes, fmtTimeShort } from '@/lib/format'
import type { SubProject, Target, DeployRun } from '../types'
import { api } from '../lib/api'
import type { InferResult } from '../types'

const store = useAppStore(); const ask = useConfirmStore(); const toast = useToastStore()
const router = useRouter()
const q = ref('')
const creating = ref(false)
const submitting = ref(false)
const createErr = ref('')
const form = ref({ name: '', rootPath: '' })

const filtered = computed(() => {
  const s = q.value.trim().toLowerCase()
  if (!s) return store.projects
  return store.projects.filter(p => p.name.toLowerCase().includes(s) || p.rootPath.toLowerCase().includes(s))
})

// 历史用过的根目录，下拉可直接选择，也支持手填
const recentRoots = computed(() => {
  const seen: string[] = []
  for (const p of store.projects) {
    if (p.rootPath && !seen.includes(p.rootPath)) seen.push(p.rootPath)
  }
  return seen.slice(0, 8)
})

function targetCount(projectId: string) { return store.targets.filter(t => t.projectId === projectId).length }
function lastRun(projectId: string) { return store.runs.find(r => r.projectId === projectId) }

const GB = 1024 ** 3
const releaseBytes = computed(() => store.releases.reduce((a, r) => a + r.sizeBytes, 0))
const libraryPct = computed(() => Math.min(100, Math.round((releaseBytes.value / (store.settings.diskThresholdGb * GB)) * 100)))
const totals = computed(() => `${store.projects.length} 个项目 · ${store.targets.length} 个目标 · ${store.releases.length} 个版本`)

const stepLabel: Record<string, string> = {
  precheck: '环境预检', build: '构建', pack: '打包', backup: '远端备份',
  upload: '上传', switch: '切换', postAction: '后置命令', done: '完成',
}
const nextHint = computed(() => {
  // 只提示真正失败的运行；用户主动中止（ABORTED）不需要处理，不看错误码推断
  const failed = store.runs.find(r => r.status === 'FAILED')
  if (!failed) return null
  const p = store.projectById[failed.projectId]
  if (!p) return null
  const step = stepLabel[failed.currentStep || ''] || '执行'
  const reason = failed.errorCode ? `（${failed.errorCode}）` : ''
  return {
    projectId: p.id,
    projectName: p.name,
    text: `检查「${p.name}」的部署配置 —— 上次在${step}这一步失败${reason}，没有上线。`,
  }
})
const recentRuns = computed(() => store.runs.slice(0, 4))

const deletingId = ref('')

// ---- 一键部署（跨项目）----
const bulkOpen = ref(false)
const bulkBusy = ref(false)
const bulkRows = ref<{ id: string; subName: string; name: string; envTag: string; serverLine: string }[]>([])
const bulkProjectId = ref('')
const monitorOpen = ref(false)
const monitorIds = ref<string[]>([])

/** 单个项目的一键部署：rows = 该项目（含其子项目）下已配置好的目标 */
async function openProjectBulk(p: { id: string; name: string }) {
  bulkBusy.value = true
  try {
    bulkProjectId.value = p.id
    let subs: SubProject[] = []
    try { subs = await api.listSubProjects(p.id) } catch { subs = [] }
    bulkRows.value = store.targets
      .filter(t => t.projectId === p.id && t.serverId && t.remoteDir)
      .map(t => {
        const sub = subs.find(s => s.id === t.subProjectId) || null
        const merged = mergeBuildConfig(store.projectById[p.id] || ({ id: p.id, name: p.name } as any), sub, t)
        return {
          id: t.id,
          subName: sub ? `${p.name} / ${sub.name}` : p.name,
          name: t.name,
          envTag: t.envTag,
          serverLine: `${store.serverById[t.serverId]?.name || '?'} · ${t.remoteDir}`,
          configured: !!(merged.buildCmd || merged.artifactPath),
          _t: t, _project: p, _sub: sub,
        } as any
      })
      .filter(r => r.configured)
      .map(({ id, subName, name, envTag, serverLine }) => ({ id, subName, name, envTag, serverLine }))
    if (!bulkRows.value.length) {
      toast.push('info', '没有可部署的目标', '先为该项目的子项目配置构建并添加目标。')
      return
    }
    bulkOpen.value = true
  } finally { bulkBusy.value = false }
}

async function runBulkDeploy(ids: string[], opts: { sharedInstall?: boolean } = {}) {
  if (!ids.length) return
  const prodNames = ids
    .map(id => store.targetById[id])
    .filter((t): t is Target => !!t && t.envTag === 'prod')
    .map(t => `${store.projectById[t.projectId]?.name || ''} / ${t.name}`)
  const installCmd = (store.projectById[bulkProjectId.value]?.buildConfig?.installCmd || '').trim()
  const shared = !!opts.sharedInstall && !!installCmd && ids.length > 1 && !!bulkProjectId.value
  let warns: string[] = []
  try {
    const ws = await api.checkBuildCommands(bulkProjectId.value, ids)
    warns = ws.map(w => `· ${w.targetName}：${w.message}`)
  } catch { warns = [] }
  let msg = `将依次发起 ${ids.length} 个部署任务（并行执行、各自弹结果提示）。`
  if (installCmd) msg += shared
    ? `\n\n安装：仓库共享安装一次（${installCmd}），各目标只构建。`
    : '\n\n安装：每个目标各自执行安装（可在目标里单独跳过）。'
  if (prodNames.length) msg += `\n\n其中【生产环境】：${prodNames.join('、')}，请确认。`
  if (warns.length) msg += `\n\n⚠ 构建命令预检：\n${warns.join('\n')}`
  if (!await ask.ask({ title: '开始一键部署？', message: msg, danger: prodNames.length > 0, confirmText: '开始部署' })) return
  bulkBusy.value = true
  try {
    if (shared) {
      toast.push('info', '正在共享安装', `${installCmd} · 执行期间请勿关闭窗口`)
      try { await api.runSharedInstall(bulkProjectId.value) }
      catch (e:any) {
        toast.push('error', '共享安装失败', `${String(e?.message || e)}\n未发起任何部署。`)
        return
      }
    }
    const runs: DeployRun[] = []
    for (const tid of ids) {
      const t = store.targetById[tid]
      if (!t) continue
      const run = await api.startDeploy(t.projectId, tid, shared ? { skipInstall: true } : undefined)
      runs.push(run)
    }
    await store.refreshRuns()
    bulkOpen.value = false
    monitorIds.value = runs.map(r => r.id)
    monitorOpen.value = true
  } catch (e:any) { toast.push('error', '发起失败', String(e?.message || e)) }
  finally { bulkBusy.value = false }
}

function openRun(runId: string) {
  monitorOpen.value = false
  router.push(`/runs/${runId}`)
}
async function deleteProject(p: { id: string; name: string }) {
  const n = targetCount(p.id)
  if (!await ask.ask({ title: `删除项目「${p.name}」？`, message: `将同时删除：${n} 个目标及其全部部署记录、本地版本包、运行日志。\n服务器与凭据不受影响。\n此操作不可恢复！`, danger: true, confirmText: '删除', doubleConfirm: true, subject: '项目' })) return
  deletingId.value = p.id
  try {
    await api.deleteProject(p.id)
    await store.refreshAfterCascadeDelete()
    deletingId.value = ''
  } catch (e:any) { toast.push('error', '删除失败', String(e?.message || e)); deletingId.value = '' }
}

async function pickDir() {
  createErr.value = ''
  try {
    const p = await api.pickDirectory()
    if (p) form.value.rootPath = p
  } catch (e:any) { createErr.value = String(e?.message || e) }
}

// 输入根目录后即时识别；若是多项目/monorepo，提示选择子目录
const rootInfer = ref<InferResult | null>(null)
const inferringRoot = ref(false)
// 记住最近的 monorepo/multi 识别结果：选中某个子应用后列表仍然保留，可随时切换或回到整个仓库
const monoContext = ref<{ root: string; infer: InferResult } | null>(null)
const pathKey = (p: string) => p.trim().replace(/\/+$/, '')
function isUnder(path: string, root: string) {
  const p = pathKey(path); const r = pathKey(root)
  return !!p && (p === r || p.startsWith(r + '/'))
}
let inferTimer: number | undefined
watch(() => form.value.rootPath, (v) => {
  rootInfer.value = null
  window.clearTimeout(inferTimer)
  const path = v.trim()
  if (!path) { monoContext.value = null; return }
  inferTimer = window.setTimeout(async () => {
    inferringRoot.value = true
    try {
      const inf = await api.inferProject(path)
      rootInfer.value = inf
      if (inf.layout === 'monorepo' || inf.layout === 'multi') monoContext.value = { root: path, infer: inf }
      else if (!monoContext.value || !isUnder(path, monoContext.value.root)) monoContext.value = null
    } catch { rootInfer.value = null }
    finally { inferringRoot.value = false }
  }, 400)
})

const monoInfer = computed(() => {
  if (!monoContext.value) return null
  // 路径已不在该 workspace 下（正在手输新目录）时立即收起旧列表
  return isUnder(form.value.rootPath, monoContext.value.root) ? monoContext.value.infer : null
})
const rootCandidates = computed(() => monoInfer.value?.candidates || [])
const appCandidates = computed(() => rootCandidates.value.filter(c => c.kind !== 'root'))
const rootCandidate = computed(() => rootCandidates.value.find(c => c.kind === 'root') || null)
const isRootSelected = computed(() => !!monoContext.value && pathKey(form.value.rootPath) === pathKey(monoContext.value.root))
/** 选中子应用后单独识别出的结果（用于展示所选应用的构建命令） */
const selectedAppInfer = computed(() => (rootInfer.value && rootInfer.value.layout === 'single' ? rootInfer.value : null))
const ignoredCounts = computed(() => monoInfer.value?.counts || null)
const isMonorepo = computed(() => monoInfer.value?.layout === 'monorepo')
const candidatesTitle = computed(() => {
  if (monoInfer.value && monoInfer.value.layout !== 'monorepo') return '该目录下有多个独立项目'
  if (ignoredCounts.value?.apps === 0) return '这是一个 Monorepo · 未识别出可部署应用，已列出共享库'
  return '这是一个 Monorepo · 可部署应用'
})
const ignoredHint = computed(() => {
  const c = ignoredCounts.value
  if (!isMonorepo.value || !c || !c.workspaceMembers) return ''
  if (c.apps === 0) return `共 ${c.workspaceMembers} 个 workspace 包；未识别出可部署应用，已列出 ${c.libraries} 个共享库供手动选择。`
  return `共 ${c.workspaceMembers} 个 workspace 包，已隐藏 ${c.libraries} 个共享库、${c.tools} 个工具包。`
})
const stackTitleOf = (s?: string) => ({ vue: 'Vue 3 + Vite', node: 'Node.js', php: 'PHP', java: 'Java', unknown: '待确认' } as Record<string, string>)[s || 'unknown'] || '待确认'
function rootCandFullPath(c: { path: string }) {
  const base = monoContext.value?.root || form.value.rootPath
  return `${pathKey(base)}/${c.path}`
}
function isCandSelected(c: { path: string }) {
  return pathKey(form.value.rootPath) === rootCandFullPath(c)
}
function pickRootCandidate(c: { path: string }) {
  form.value.rootPath = rootCandFullPath(c)
}
/** 用整个仓库（根目录）构建：回到识别时的根目录 */
function useRootCandidate() {
  if (monoContext.value?.root) form.value.rootPath = monoContext.value.root
}

function openCreate() {
  createErr.value = ''
  creating.value = true
}

async function createProject() {
  if (!form.value.rootPath.trim()) { createErr.value = '请先选择项目根目录'; return }
  submitting.value = true
  createErr.value = ''
  try {
    const rootPath = form.value.rootPath.trim()
    const name = form.value.name.trim() || rootPath.split('/').filter(Boolean).pop() || '未命名项目'
    const project = await api.saveProject({
      name, rootPath, stackType: 'unknown',
      buildConfig: { installCmd: '', buildCmd: '', artifactPath: '', packageManager: '' },
      depStrategy: 'remote', toolPaths: {}, inferResult: undefined
    })
    await store.refreshProjects()
    creating.value = false
    form.value = { name:'', rootPath:'' }
    await router.push(`/projects/${project.id}`)
  } catch (e:any) {
    createErr.value = String(e?.message || e)
  } finally { submitting.value = false }
}
</script>

<template>
  <div>
    <div class="body">
      <div class="page-head">
        <div class="eyebrow"><span class="eyebrow__k">PROJECTS</span><span class="eyebrow__line"></span><span class="eyebrow__d">本机项目库</span></div>
        <div class="title-row">
          <h1 class="page-title">项目</h1>
          <span class="count-pill">{{ String(store.projects.length).padStart(2, '0') }}</span>
          <span class="grow"></span>
          <Button size='sm' @click="openCreate">+ 新建项目</Button>
        </div>
        <p class="page-sub">选一个本地文件夹，LDP 自动识别技术栈、推断构建命令，再把产物推到服务器。</p>
        <div class="flow-hint">
          <span class="flow-hint__step"><span class="flow-hint__n">01</span><span>选文件夹，自动识别类型</span></span>
          <span class="flow-hint__sep"></span>
          <span class="flow-hint__step"><span class="flow-hint__n">02</span><span>填服务器和远端目录</span></span>
          <span class="flow-hint__sep"></span>
          <span class="flow-hint__step"><span class="flow-hint__n">03</span><span>点部署，看三阶段进度</span></span>
        </div>
      </div>

      <Dialog :open="creating" @update:open="creating = $event">
        <DialogContent class="max-w-[600px] flex max-h-[80vh] flex-col">
          <DialogHeader class="shrink-0">
            <DialogTitle>新建项目</DialogTitle>
            <DialogDescription>选一个本地文件夹。LDP 读取清单文件识别技术栈，并推断构建命令与产物目录。</DialogDescription>
          </DialogHeader>
          <div class="create-form create-form--body">
            <Alert v-if="createErr" variant="destructive"><AlertDescription>{{ createErr }}</AlertDescription></Alert>
            <label class="field"><span class="label">项目名称（可选）</span>
              <div class="name-wrap">
                <Input v-model="form.name" />
                <span v-if="!form.name" class="name-hint">留空则用文件夹名</span>
              </div>
            </label>
            <label class="field"><span class="label">项目根目录</span>
              <div class="row row--gap">
                <Input class="grow mono" v-model="form.rootPath" list="recent-roots" placeholder="/path/to/project，可下拉选择或手填" />
                <datalist id="recent-roots">
                  <option v-for="r in recentRoots" :key="r" :value="r">{{ r }}</option>
                </datalist>
                <Button variant="outline" size='default' @click="pickDir">浏览…</Button>
              </div>
            </label>

            <div v-if="inferringRoot && !monoInfer" class="hint">识别中…</div>

            <div v-else-if="monoInfer && rootCandidates.length" class="subprojects">
              <div class="subprojects__title">
                {{ candidatesTitle }} · 共 {{ appCandidates.length }} 个
                <span v-if="inferringRoot" class="faint" style="font-size:var(--t-2xs)">· 识别中…</span>
              </div>
              <div v-for="c in appCandidates" :key="c.path" class="cand">
                <span class="stack" :class="`stack--${c.stack}`">{{ c.stack }}</span>
                <span class="cand__path mono">{{ c.path }}</span>
                <span v-if="c.runtime === 'server'" class="cand__tag">服务端</span>
                <span class="faint" style="font-size:var(--t-2xs)">{{ c.manifest }}</span>
                <span class="grow"></span>
                <span v-if="isCandSelected(c)" class="cand__selected">已选择</span>
                <button v-else type="button" class="link" @click="pickRootCandidate(c)">选这个</button>
              </div>
              <div v-if="rootCandidate" class="cand cand--root">
                <span class="stack">ROOT</span>
                <span class="cand__path mono">整个仓库</span>
                <span class="faint cand__reason">{{ rootCandidate.reason }}</span>
                <span class="grow"></span>
                <button type="button" class="link" :disabled="isRootSelected" @click="useRootCandidate">
                  {{ isRootSelected ? '当前使用' : '用整个仓库' }}
                </button>
              </div>
              <div v-if="selectedAppInfer" class="infer-cmd">
                <span class="faint" style="font-size:var(--t-2xs)">所选应用</span>
                <span class="mono">{{ selectedAppInfer.buildCmd?.value || '—' }}</span>
                <span class="infer-cmd__arrow">→</span>
                <span class="mono">{{ selectedAppInfer.artifactPath?.value || '—' }}/</span>
              </div>
              <span v-if="ignoredHint" class="hint">{{ ignoredHint }}</span>
              <span class="hint">点「选这个」把根目录切换到该应用并重新识别；不选则直接用当前根目录构建。</span>
            </div>
            <div v-else-if="rootInfer && rootInfer.layout === 'monorepo'" class="hint">
              这是一个 monorepo，但没有识别出可部署应用；可直接用根目录构建，或手动填写具体子目录。
            </div>

            <div v-else-if="rootInfer" class="infer-card">
              <div class="infer-card__head">
                <span class="infer-card__k">识别结果</span>
                <span v-if="rootInfer.confidence" class="conf-pill" :class="`conf-pill--${rootInfer.confidence}`">
                  {{ rootInfer.confidence === 'high' ? '高置信度' : rootInfer.confidence === 'medium' ? '中置信度' : '低置信度' }} · {{ rootInfer.evidence.length }} 项证据
                </span>
              </div>
              <div class="infer-card__title">{{ stackTitleOf(rootInfer.stack) }}</div>
              <div v-if="rootInfer.evidence.length" class="evidence">
                <span v-for="e in rootInfer.evidence" :key="e" class="src-tag mono">{{ e }}</span>
              </div>
              <div v-if="rootInfer.buildCmd?.value || rootInfer.artifactPath?.value" class="infer-cmd">
                <span class="mono">{{ rootInfer.buildCmd?.value || '—' }}</span>
                <span class="infer-cmd__arrow">→</span>
                <span class="mono">{{ rootInfer.artifactPath?.value || '—' }}/</span>
              </div>
              <div v-else-if="recentRoots.length" class="hint">下拉可选择之前用过的目录</div>
            </div>
          </div>
          <DialogFooter class="create-foot shrink-0">
            <span class="hint create-foot__hint">不会修改磁盘上的任何文件</span>
            <Button variant="outline" @click="creating=false">取消</Button>
            <Button @click="createProject" :disabled="submitting || !form.rootPath.trim()">{{ submitting ? '创建中…' : '创建并识别' }}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <BulkDeployDialog
        :open="bulkOpen"
        :rows="bulkRows"
        :busy="bulkBusy"
        :install-cmd="(store.projectById[bulkProjectId]?.buildConfig?.installCmd || '').trim()"
        @update:open="bulkOpen = $event"
        @start="runBulkDeploy"
      />
      <DeployMonitorDialog
        :open="monitorOpen"
        :run-ids="monitorIds"
        @update:open="monitorOpen = $event"
        @open-run="openRun"
      />

      <div class="list-toolbar">
        <div class="search"><span class="search__icon">⌕</span><input v-model="q" placeholder="搜索项目名或路径" /></div>
        <span class="list-stats mono">{{ totals }}</span>
      </div>

      <div v-if="filtered.length === 0" class="empty">
        <div class="empty__icon">◼</div>
        <div class="empty__title">还没有项目</div>
        <div class="empty__desc">新建一个项目，LDP 会自动识别技术栈并推断构建命令。</div>
        <Button size='default' @click="openCreate">+ 新建项目</Button>
      </div>

      <div v-else class="list-card">
        <div class="thead">
          <span class="th th--main">项目 / 路径</span>
          <span class="th th--n">目标</span>
          <span class="th th--t">最近部署</span>
          <span class="th th--a">操作</span>
        </div>
        <div v-for="p in filtered" :key="p.id" class="tr" @click="router.push(`/projects/${p.id}`)">
          <div class="td-main">
            <span class="stack" :class="`stack--${p.stackType}`">{{ p.stackType === 'unknown' ? '?' : p.stackType.toUpperCase() }}</span>
            <div class="td-info">
              <div class="td-name">{{ p.name }}</div>
              <div class="td-path mono">{{ p.rootPath }}</div>
            </div>
          </div>
          <span class="td-n mono">{{ targetCount(p.id) }} 个</span>
          <span class="td-t mono">
            <span class="dot" :class="lastRun(p.id)?.status === 'SUCCESS' ? 'dot--ok' : lastRun(p.id)?.status === 'FAILED' ? 'dot--fail' : 'dot--idle'"></span>
            {{ lastRun(p.id)?.startedAt ? fmtTimeShort(lastRun(p.id)!.startedAt) : '未部署' }}
          </span>
          <div class="td-a" @click.stop>
            <button class="btn btn--ghost btn--sm row-del" :disabled="deletingId===p.id" @click="deleteProject(p)">删除</button>
            <button class="btn btn--soft btn--sm" :disabled="bulkBusy" @click="openProjectBulk(p)">一键部署</button>
            <button class="btn btn--ghost btn--sm row-enter" @click="router.push(`/projects/${p.id}`)">进入 <span class="row-enter__arrow">›</span></button>
          </div>
        </div>
      </div>

      <div class="bottom-grid">
        <div class="rail-card rail-card--lib">
          <div class="rail-head">
            <span class="rail-label">LIBRARY <em>/ 本地版本库</em></span>
            <span class="rail-more mono">{{ fmtBytes(releaseBytes) }} / {{ store.settings.diskThresholdGb }} GB</span>
          </div>
          <div class="rail-stats">
            <div><div class="rail-v mono">{{ String(store.releases.length).padStart(2, '0') }}</div><div class="rail-k">本地版本</div></div>
            <div><div class="rail-v mono">{{ fmtBytes(releaseBytes) }}</div><div class="rail-k">磁盘占用</div></div>
            <div><div class="rail-v mono">{{ store.settings.keepReleases }} 个</div><div class="rail-k">每项目保留</div></div>
          </div>
          <div class="rail-meter"><span :style="{ width: libraryPct + '%' }"></span></div>
          <div class="rail-note">
            <span>{{ store.settings.autoCleanup ? `自动清理已开启 · 超过 ${store.settings.keepReleases} 个的旧版本会在部署后移除` : '自动清理已关闭 · 超出后仅提示' }}</span>
            <button class="rail-link" @click="router.push('/settings')">设置 ›</button>
          </div>
        </div>

        <div class="rail-card rail-card--log">
          <div class="rail-head">
            <span class="rail-label">LOG <em>/ 最近部署</em></span>
            <button class="rail-link" @click="router.push('/releases')">全部 ›</button>
          </div>
          <div v-if="!recentRuns.length" class="rail-empty">暂无部署记录</div>
          <div v-for="r in recentRuns" :key="r.id" class="rail-run" @click="router.push(`/runs/${r.id}`)">
            <span class="rail-run__dot" :class="r.status==='SUCCESS'?'is-ok':r.status==='FAILED'?'is-fail':'is-run'"></span>
            <span class="rail-run__name">{{ store.projectById[r.projectId]?.name || '项目' }}<span class="faint"> · {{ store.targetById[r.targetId]?.name || '目标' }}</span></span>
            <span class="rail-run__time mono">{{ fmtTimeShort(r.startedAt).split(' ')[1] }}</span>
          </div>
        </div>
      </div>

      <div v-if="nextHint" class="next-strip" @click="router.push(`/projects/${nextHint.projectId}`)">
        <span class="next-strip__k mono">NEXT</span>
        <span class="next-strip__text">{{ nextHint.text }}</span>
        <span class="next-strip__go">前往处理 <span class="row-enter__arrow">›</span></span>
      </div>

      <div class="statusbar">
        <span class="mono">数据保存在 {{ store.platform?.appDir || '本机数据目录' }}</span>
        <span class="grow"></span>
        <span class="mono">最后扫描 {{ fmtTimeShort(Date.now()) }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.body { padding: 26px var(--s-9) 22px; display: flex; flex-direction: column; min-height: 100%; }
.list-toolbar { display:flex; align-items:center; justify-content:space-between; gap:var(--s-4); margin-bottom:16px; }
.search { display:flex; align-items:center; gap:8px; height:38px; padding:0 12px; background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); width:400px; }
.search:focus-within { border-color:var(--accent-border); box-shadow:0 0 0 3px var(--accent-weak); }
.search__icon { color:var(--text-disabled); font-size:14px; flex:none; }
.search input { border:none; background:transparent; outline:none; color:var(--text-primary); font-size:var(--t-sm); width:100%; }
.search input::placeholder { color:var(--text-tertiary); }
.list-stats { font-size:var(--t-xs); color:var(--text-tertiary); }
.statusbar { display:flex; align-items:center; gap:var(--s-2); margin-top:auto; padding-top:22px; font-size:var(--t-2xs); color:var(--text-disabled); }
.mono { font-family: var(--font-mono); }
.grow { flex:1; }
.page-head { display:flex; flex-direction:column; gap:10px; margin-bottom:22px; }
.eyebrow { display:flex; align-items:center; gap:10px; font-family:var(--font-mono); font-size:var(--t-2xs); letter-spacing:.06em; }
.eyebrow__k { color:var(--accent); font-weight:500; }
.eyebrow__line { width:24px; height:1px; background:var(--accent); opacity:.5; }
.eyebrow__d { color:var(--text-tertiary); }
.title-row { display:flex; align-items:center; gap:12px; min-height:46px; }
.page-title { font-size:40px; line-height:1.15; font-weight:500; letter-spacing:-.025em; margin:0; color:var(--text-primary); }
.page-sub { margin:0; font-size:12.5px; line-height:1.55; color:var(--text-secondary); }
.list-card { background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); overflow:hidden; }
.thead { display:flex; align-items:center; gap:var(--s-4); padding:7px var(--s-5); border-bottom:1px solid var(--border-subtle); font-family:var(--font-mono); font-size:10px; color:var(--text-tertiary); letter-spacing:.06em; }
.th--main { flex:1; } .th--n { width:82px; } .th--t { width:150px; } .th--a { width:196px; text-align:right; }
.tr { display:flex; align-items:center; gap:var(--s-4); padding:16px var(--s-5); border-bottom:1px solid var(--border-subtle); cursor:pointer; transition:background var(--dur-fast) var(--ease); }
.tr:last-child { border-bottom:none; }
.tr:hover { background:var(--bg-inset); }
.td-main { flex:1; min-width:0; display:flex; align-items:center; gap:12px; }
.td-info { min-width:0; }
.td-name { font-size:var(--t-md); font-weight:500; color:var(--text-primary); }
.td-path { font-size:var(--t-2xs); color:var(--text-tertiary); margin-top:3px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.td-n { width:82px; font-size:var(--t-xs); color:var(--text-secondary); }
.td-t { width:150px; font-size:var(--t-xs); color:var(--text-secondary); display:flex; align-items:center; gap:7px; }
.td-a { width:196px; display:flex; align-items:center; justify-content:flex-end; gap:4px; }
.row-del { opacity:0; transition:opacity var(--dur-fast) var(--ease); }
.tr:hover .row-del { opacity:1; }
.row-enter { color:var(--text-secondary); }
.row-enter__arrow { color:var(--text-tertiary); margin-left:2px; }
.dot { width:6px; height:6px; border-radius:50%; flex:none; }
.dot--ok { background:var(--success); } .dot--fail { background:var(--danger); } .dot--idle { background:var(--text-disabled); }
.bottom-grid { display:grid; grid-template-columns:minmax(0,1fr) 296px; gap:16px; margin-top:16px; align-items:stretch; }
.rail-card { background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); padding:16px 20px; }
.rail-head { display:flex; align-items:center; justify-content:space-between; gap:var(--s-3); }
.rail-label { font-family:var(--font-mono); font-size:10px; letter-spacing:.06em; color:var(--text-secondary); }
.rail-label em { font-style:normal; color:var(--text-tertiary); letter-spacing:.02em; }
.rail-more { font-size:10px; color:var(--text-tertiary); }
.rail-stats { display:grid; grid-template-columns:repeat(3, 1fr); gap:var(--s-3); margin-top:14px; }
.rail-v { font-size:20px; line-height:1.2; letter-spacing:-.01em; color:var(--text-primary); }
.rail-k { margin-top:3px; font-size:var(--t-2xs); color:var(--text-tertiary); }
.rail-meter { height:3px; margin-top:14px; border-radius:2px; background:var(--bg-inset); overflow:hidden; }
.rail-meter span { display:block; height:100%; border-radius:2px; background:var(--accent); transition:width .4s var(--ease); }
.rail-note { display:flex; align-items:center; gap:var(--s-3); margin-top:12px; font-size:var(--t-2xs); color:var(--text-tertiary); }
.rail-link { margin-left:auto; flex:none; border:0; background:transparent; padding:0; font-family:inherit; font-size:var(--t-2xs); color:var(--accent); cursor:pointer; white-space:nowrap; }
.rail-link:hover { color:var(--accent-hover); }
.rail-card--log { display:flex; flex-direction:column; gap:2px; }
.rail-card--log .rail-head { margin-bottom:8px; }
.rail-card--log .rail-link { margin-left:auto; }
.rail-run { display:flex; align-items:center; gap:9px; padding:5px 0; font-size:var(--t-xs); cursor:pointer; border-radius:var(--r-xs); }
.rail-run:hover .rail-run__name { color:var(--text-primary); }
.rail-run__dot { width:5px; height:5px; border-radius:50%; flex:none; }
.rail-run__dot.is-ok { background:var(--success); } .rail-run__dot.is-fail { background:var(--danger); } .rail-run__dot.is-run { background:var(--accent); }
.rail-run__name { flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; color:var(--text-secondary); }
.rail-run__time { font-size:var(--t-2xs); color:var(--text-tertiary); }
.rail-empty { padding:12px 0; font-size:var(--t-xs); color:var(--text-tertiary); }
.next-strip { display:flex; align-items:center; gap:16px; margin-top:16px; padding:14px 20px; border:1px solid var(--accent-border); border-radius:var(--r-md); background:var(--accent-weak); cursor:pointer; }
.next-strip:hover { border-color:var(--accent); }
.next-strip__k { flex:none; font-size:10px; font-weight:600; letter-spacing:.08em; color:var(--accent); }
.next-strip__text { flex:1; min-width:0; font-size:var(--t-sm); color:var(--text-secondary); }
.next-strip__go { flex:none; display:flex; align-items:center; gap:2px; font-size:var(--t-xs); color:var(--accent); }
.field { display:flex; flex-direction:column; gap:var(--s-2); }
.subprojects { display:flex; flex-direction:column; gap:var(--s-2); padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px dashed var(--border-default); border-radius:var(--r-sm); flex:0 1 auto; min-height:0; overflow-y:auto; overscroll-behavior:contain; }
.cand { display:flex; align-items:center; gap:var(--s-3); font-size:var(--t-sm); }
.cand__path { font-size:var(--t-xs); }
.cand__tag { flex:none; height:16px; padding:0 5px; display:inline-flex; align-items:center; border:1px solid var(--warning-border); border-radius:var(--r-xs); background:var(--warning-weak); color:var(--warning); font-size:9.5px; }
.cand--root { margin-top:2px; padding-top:var(--s-2); border-top:1px dashed var(--border-default); }
.cand__reason { font-size:var(--t-2xs); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; max-width:220px; }
.cand__selected { flex:none; font-size:var(--t-2xs); color:var(--accent); }

/* 新建项目弹窗 */
.create-form { display:flex; flex-direction:column; gap:16px; }
.create-form--body { flex:1 1 auto; min-height:0; overflow:hidden; padding-right:4px; }
.create-form--body > .field { flex:none; }
.create-form .label, .create-form .field .label { font-size:var(--t-xs); color:var(--text-secondary); font-weight:500; }
.create-form .row--gap { display:flex; gap:8px; align-items:center; }
.create-form .grow { flex:1; }
.name-wrap { position:relative; }
.name-wrap :deep(input) { padding-right:110px; }
.name-hint { position:absolute; right:10px; top:50%; transform:translateY(-50%); font-size:10px; color:var(--text-disabled); pointer-events:none; }
.subprojects__title { font-size:var(--t-xs); font-weight:500; color:var(--text-secondary); }
.infer-card { display:flex; flex-direction:column; gap:10px; padding:14px 16px; border:1px solid var(--accent-border); border-radius:var(--r-sm); background:color-mix(in srgb, var(--accent) 5%, var(--bg-surface)); }
.infer-card__head { display:flex; align-items:center; justify-content:space-between; gap:10px; }
.infer-card__k { font-size:var(--t-xs); font-weight:500; color:var(--accent); }
.infer-card__title { font-size:15px; font-weight:600; letter-spacing:-.01em; color:var(--text-primary); }
.conf-pill { display:inline-flex; align-items:center; height:20px; padding:0 8px; border-radius:4px; background:var(--accent-weak); border:1px solid var(--accent-border); font-family:var(--font-mono); font-size:9.5px; color:var(--accent); }
.conf-pill--medium { background:var(--warning-weak); border-color:var(--warning-border); color:var(--warning); }
.conf-pill--low { background:var(--bg-inset); border-color:var(--border-default); color:var(--text-tertiary); }
.evidence { display:flex; flex-wrap:wrap; gap:6px; }
.infer-cmd { display:flex; align-items:center; gap:10px; padding:9px 12px; border:1px solid var(--border-subtle); border-radius:var(--r-sm); background:var(--bg-surface); font-size:11.5px; color:var(--text-primary); }
.infer-cmd__arrow { color:var(--text-disabled); }
.link { border:0; background:transparent; padding:0; font-family:inherit; font-size:var(--t-xs); color:var(--accent); cursor:pointer; }
.link:disabled { color:var(--text-disabled); cursor:default; }
.create-foot { display:flex; align-items:center; gap:10px; }
.create-foot__hint { margin-right:auto; }
</style>
