<script setup lang="ts">
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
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

const deletingId = ref('')

// ---- 一键部署（跨项目）----
const bulkOpen = ref(false)
const bulkBusy = ref(false)
const bulkRows = ref<{ id: string; subName: string; name: string; envTag: string; serverLine: string }[]>([])
const monitorOpen = ref(false)
const monitorIds = ref<string[]>([])
const subsCache = ref<Record<string, SubProject[]>>({})

async function openBulkDeploy() {
  bulkBusy.value = true
  try {
    // 收集所有项目的子项目缓存，用于三级合并判断"已配置好"
    const subsMap: Record<string, SubProject[]> = {}
    for (const p of store.projects) {
      try { subsMap[p.id] = await api.listSubProjects(p.id) } catch { subsMap[p.id] = [] }
    }
    subsCache.value = subsMap
    bulkRows.value = store.targets
      .filter(t => t.serverId && t.remoteDir)
      .map(t => {
        const project = store.projectById[t.projectId]
        const sub = (subsMap[t.projectId] || []).find(s => s.id === t.subProjectId) || null
        const merged = mergeBuildConfig(project, sub, t)
        return {
          id: t.id,
          subName: project?.name || '—',
          name: t.name,
          envTag: t.envTag,
          serverLine: `${store.serverById[t.serverId]?.name || '?'} · ${t.remoteDir}`,
          configured: !!(merged.buildCmd || merged.artifactPath),
          _t: t, _project: project, _sub: sub,
        } as any
      })
      .filter(r => r.configured)
      .map(({ id, subName, name, envTag, serverLine }) => ({ id, subName, name, envTag, serverLine }))
    bulkOpen.value = true
  } finally { bulkBusy.value = false }
}

async function runBulkDeploy(ids: string[]) {
  if (!ids.length) return
  const prodNames = ids
    .map(id => store.targetById[id])
    .filter((t): t is Target => !!t && t.envTag === 'prod')
    .map(t => `${store.projectById[t.projectId]?.name || ''} / ${t.name}`)
  let msg = `将依次发起 ${ids.length} 个部署任务（并行执行、各自弹结果提示）。`
  if (prodNames.length) msg += `\n\n其中【生产环境】：${prodNames.join('、')}，请确认。`
  if (!await ask.ask({ title: '开始一键部署？', message: msg, danger: prodNames.length > 0, confirmText: '开始部署' })) return
  bulkBusy.value = true
  try {
    const runs: DeployRun[] = []
    for (const tid of ids) {
      const t = store.targetById[tid]
      if (!t) continue
      const run = await api.startDeploy(t.projectId, tid)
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
let inferTimer: number | undefined
watch(() => form.value.rootPath, (v) => {
  rootInfer.value = null
  window.clearTimeout(inferTimer)
  const path = v.trim()
  if (!path) return
  inferTimer = window.setTimeout(async () => {
    inferringRoot.value = true
    try { rootInfer.value = await api.inferProject(path) }
    catch { rootInfer.value = null }
    finally { inferringRoot.value = false }
  }, 400)
})

const rootCandidates = computed(() => rootInfer.value?.candidates || [])
function rootCandFullPath(c: { path: string }) {
  return `${form.value.rootPath.replace(/\/+$/, '')}/${c.path}`
}
function pickRootCandidate(c: { path: string }) {
  form.value.rootPath = rootCandFullPath(c)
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
    <div class="toolbar">
      <div class="toolbar__title">项目 <Badge>{{ store.projects.length }}</Badge></div>
      <div class="row row--gap">
        <div class="search"><span style="color:var(--text-disabled)">⌕</span><input v-model="q" placeholder="搜索项目名或路径" /></div>
        <Button variant="secondary" size='sm' :disabled="bulkBusy || !store.targets.length" @click="openBulkDeploy">⚡ 一键部署</Button>
        <Button size='sm' @click="openCreate">+ 新建项目</Button>
      </div>
    </div>

    <div class="body">
      <div class="flow-hint" style="margin-bottom:var(--s-5)">
        <span class="flow-hint__step"><span class="flow-hint__n">1</span><span>选文件夹，自动识别类型</span></span>
        <span class="flow-hint__sep">→</span>
        <span class="flow-hint__step"><span class="flow-hint__n">2</span><span>填服务器和目录</span></span>
        <span class="flow-hint__sep">→</span>
        <span class="flow-hint__step"><span class="flow-hint__n">3</span><span>点部署，看三阶段进度</span></span>
      </div>

      <Dialog :open="creating" @update:open="creating = $event">
        <DialogContent class="max-w-[560px]">
          <DialogHeader>
            <DialogTitle>新建项目</DialogTitle>
            <DialogDescription>选择根目录后自动识别技术栈和构建命令。</DialogDescription>
          </DialogHeader>
          <div>
            <Alert v-if="createErr" variant="destructive" class="mb-4"><AlertDescription>{{ createErr }}</AlertDescription></Alert>
            <label class="field"><span class="label">项目名称（可选）</span><Input v-model="form.name" placeholder="留空则用目录名" /></label>
            <label class="field" style="margin-top:var(--s-4)"><span class="label">项目根目录</span>
              <div class="row row--gap">
                <Input class="grow mono" v-model="form.rootPath" list="recent-roots" placeholder="/path/to/project，可下拉选择或手填" />
                <datalist id="recent-roots">
                  <option v-for="r in recentRoots" :key="r" :value="r">{{ r }}</option>
                </datalist>
                <Button variant="secondary" size='default' @click="pickDir">浏览…</Button>
              </div>
              <span v-if="recentRoots.length" class="hint">下拉可选择之前用过的目录</span>
            </label>
            <div v-if="inferringRoot" class="hint">识别中…</div>
            <div v-else-if="rootInfer && rootInfer.layout !== 'single' && rootCandidates.length" class="subprojects">
              <div class="label" style="font-size:var(--t-sm);font-weight:500">
                {{ rootInfer.layout === 'monorepo' ? '这是一个 Monorepo，包含以下子包' : '该目录下有多个独立项目' }}
                · 共 {{ rootCandidates.length }} 个
              </div>
              <div v-for="c in rootCandidates" :key="c.path" class="cand">
                <span class="stack" :class="`stack--${c.stack}`">{{ c.stack }}</span>
                <span class="cand__path mono">{{ c.path }}</span>
                <span class="faint" style="font-size:var(--t-2xs)">{{ c.manifest }}</span>
                <span class="grow"></span>
                <Button variant="secondary" size='sm' @click="pickRootCandidate(c)">选这个</Button>
              </div>
              <span class="hint">点「选这个」会把根目录切换到该子目录并重新识别；monorepo 也可不选，直接用根目录构建命令（如 turbo run build）。</span>
            </div>
            <div v-else-if="rootInfer" class="row row--gap" style="flex-wrap:wrap">
              <span class="faint">识别为</span>
              <span class="stack" :class="`stack--${rootInfer.stack}`">{{ rootInfer.stack }}</span>
              <span class="faint" v-for="e in rootInfer.evidence" :key="e">· {{ e }}</span>
            </div>
          </div>
          <DialogFooter>
            <Button variant="outline" @click="creating=false">取消</Button>
            <Button @click="createProject" :disabled="submitting || !form.rootPath.trim()">{{ submitting ? '创建中…' : '创建并识别' }}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <BulkDeployDialog
        :open="bulkOpen"
        :rows="bulkRows"
        :busy="bulkBusy"
        @update:open="bulkOpen = $event"
        @start="runBulkDeploy"
      />
      <DeployMonitorDialog
        :open="monitorOpen"
        :run-ids="monitorIds"
        @update:open="monitorOpen = $event"
        @open-run="openRun"
      />

      <div v-if="filtered.length === 0" class="empty">
        <div class="empty__icon">◼</div>
        <div class="empty__title">还没有项目</div>
        <div class="empty__desc">新建一个项目，LDP 会自动识别技术栈并推断构建命令。</div>
        <Button size='default' @click="openCreate">+ 新建项目</Button>
      </div>

      <div v-else class="proj-list">
        <div v-for="p in filtered" :key="p.id" class="proj" @click="router.push(`/projects/${p.id}`)">
          <div class="proj__type" :class="`proj__type--${p.stackType}`">{{ p.stackType === 'unknown' ? '?' : p.stackType.toUpperCase() }}</div>
          <div class="proj__info">
            <div class="proj__name">{{ p.name }} <span class="stack" :class="`stack--${p.stackType}`">{{ p.stackType }}</span></div>
            <div class="proj__path">{{ p.rootPath }}</div>
          </div>
          <div class="proj__meta">
            <div class="proj__stat"><b>{{ targetCount(p.id) }}</b><span>目标</span></div>
            <div class="proj__stat"><b>{{ lastRun(p.id)?.status === 'SUCCESS' ? '成功' : (lastRun(p.id)?.status ?? '—') }}</b><span>最近部署</span></div>
          </div>
          <div class="proj__go">
            <Button variant="destructive" size='sm' :disabled="deletingId===p.id" @click.stop="deleteProject(p)">{{ deletingId===p.id ? '删除中…' : '删除' }}</Button>
            <Button variant="secondary" size='sm' @click.stop="router.push(`/projects/${p.id}`)">进入</Button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.body { padding: var(--s-6) var(--s-7) var(--s-8); }
.search { display:flex; align-items:center; gap:var(--s-2); height:30px; padding:0 var(--s-3); background:var(--bg-inset); border:1px solid var(--border-default); border-radius:var(--r-sm); width:240px; }
.search input { border:none; background:transparent; outline:none; color:var(--text-primary); font-size:var(--t-sm); width:100%; }
.proj-list { display:flex; flex-direction:column; gap:var(--s-2); }
.proj { display:flex; align-items:center; gap:var(--s-4); padding:var(--s-4) var(--s-4) var(--s-4) var(--s-5); background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); cursor:pointer; }
.proj:hover { border-color:var(--border-strong); background:var(--bg-elevated); }
.proj__type { width:42px;height:42px;flex:none;display:grid;place-items:center;border-radius:var(--r-sm);background:var(--bg-inset);border:1px solid var(--border-default);font-family:var(--font-mono);font-size:9.5px;font-weight:700; }
.proj__type--vue{color:var(--stack-vue);border-color:color-mix(in srgb,var(--stack-vue) 30%,transparent)} .proj__type--node{color:var(--stack-node);border-color:color-mix(in srgb,var(--stack-node) 30%,transparent)} .proj__type--php{color:var(--stack-php);border-color:color-mix(in srgb,var(--stack-php) 30%,transparent)} .proj__type--java{color:var(--stack-java);border-color:color-mix(in srgb,var(--stack-java) 30%,transparent)}
.proj__info { flex:1; min-width:0; } .proj__name { font-size:var(--t-md); font-weight:500; display:flex; align-items:center; gap:var(--s-3); } .proj__path { font-family:var(--font-mono); font-size:var(--t-xs); color:var(--text-tertiary); margin-top:3px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.proj__meta { display:flex; gap:var(--s-5); } .proj__stat { text-align:right; } .proj__stat b{display:block;font-family:var(--font-mono);font-size:var(--t-base);font-weight:500} .proj__stat span{font-size:var(--t-2xs);color:var(--text-tertiary)}
.field { display:flex; flex-direction:column; gap:var(--s-2); }
.subprojects { display:flex; flex-direction:column; gap:var(--s-2); padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px dashed var(--border-default); border-radius:var(--r-sm); }
.cand { display:flex; align-items:center; gap:var(--s-3); font-size:var(--t-sm); }
.cand__path { font-size:var(--t-xs); }
</style>
