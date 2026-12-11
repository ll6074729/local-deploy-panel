<script setup lang="ts">
import { fmtBytes, fmtMs, fmtTime, envTagMeta, runStatusMeta } from '@/lib/format'
import { useRunEventsFor } from '../composables/useRunEvents'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { ref, computed, onMounted, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useAppStore } from '../stores/app'
import { useToastStore } from '../stores/toast'
import { useConfirmStore } from '../stores/confirm'
import { api } from '../lib/api'
import type { DeployRun, LdpEvent, StepKey, StepStatus } from '../types'

const route = useRoute(); const router = useRouter(); const store = useAppStore(); const toast = useToastStore(); const ask = useConfirmStore()
const runId = computed(() => route.params.id as string)
const run = ref<DeployRun | null>(null)
const logs = ref<LdpEvent[]>([])
const detailOpen = ref(true)

const stepOrder: StepKey[] = ['precheck','build','pack','backup','upload','switch','postAction','done']
const stepLabels: Record<StepKey,string> = { precheck:'环境预检', build:'构建', pack:'打包', backup:'远端备份', upload:'上传', switch:'切换', postAction:'后置命令', done:'完成' }
const phaseOf: Record<StepKey, 'prep'|'transfer'|'online'> = { precheck:'prep', build:'prep', pack:'prep', backup:'transfer', upload:'transfer', switch:'online', postAction:'online', done:'online' }

function sstatus(k: StepKey): StepStatus { return (run.value?.steps?.[k]?.status as StepStatus) || 'pending' }
function phaseStatus(phase: 'prep'|'transfer'|'online') {
  const keys = stepOrder.filter(k => phaseOf[k]===phase && k!=='done')
  const sts = keys.map(sstatus)
  if (sts.some(s=>s==='failed')) return 'failed'
  if (sts.some(s=>s==='running')) return 'running'
  if (sts.every(s=>s==='success' || s==='skipped')) return 'success'
  if (sts.some(s=>s==='skipped') && sts.every(s=>s==='skipped' || s==='pending' || s==='success')) return 'skipped'
  return 'pending'
}
const phases = computed(() => ([
  { id:'prep' as const, idx:'01', name:'构建', desc: run.value?.type==='rollback' ? '直接取本地版本包，不重新构建' : '本地构建并打包', st: phaseStatus('prep') },
  { id:'transfer' as const, idx:'02', name:'传输', desc:'备份线上，上传新文件', st: phaseStatus('transfer') },
  { id:'online' as const, idx:'03', name:'切换', desc:'切换软链并重启服务', st: phaseStatus('online') },
]))

const project = computed(() => run.value ? store.projectById[run.value.projectId] : null)
const target = computed(() => run.value ? store.targetById[run.value.targetId] : null)
const server = computed(() => target.value ? store.serverById[target.value.serverId] : null)
const release = computed(() => {
  const r = run.value
  if (!r) return null
  return store.releaseById[r.toReleaseId || ''] || store.releaseById[r.releaseId || ''] || null
})
const buildCmd = computed(() => run.value?.type === 'rollback' ? '取本地版本包，不重新构建' : (project.value?.buildConfig?.buildCmd || '本地构建并打包'))
const artifactPath = computed(() => project.value?.buildConfig?.artifactPath || 'dist')
const attemptNo = computed(() => store.runs.filter(r => r.targetId === run.value?.targetId).length)

function phaseElapsed(phase: 'prep'|'transfer'|'online') {
  const keys = stepOrder.filter(k => phaseOf[k] === phase && k !== 'done')
  const ms = keys.reduce((a, k) => a + (run.value?.steps?.[k]?.elapsedMs || 0), 0)
  return ms ? fmtMs(ms) : ''
}
function phasePct(st: string) { return st === 'success' ? 100 : st === 'running' ? 62 : st === 'failed' ? 100 : 0 }
function phaseCmd(id: 'prep'|'transfer'|'online') { return id === 'prep' ? buildCmd.value : id === 'transfer' ? 'rsync 产物到远端' : '切换软链' }
function phaseFoot(phase: 'prep'|'transfer'|'online', st: string) {
  if (phase === 'prep') {
    const t = phaseElapsed('prep')
    return [t, `产物 ${artifactPath.value}`, release.value ? fmtBytes(release.value.sizeBytes) : ''].filter(Boolean).join(' · ')
  }
  if (phase === 'transfer') {
    if (st === 'pending') return '等待构建完成'
    return [`远端 ${target.value?.remoteDir || ''}`, phaseElapsed('transfer')].filter(Boolean).join(' · ')
  }
  if (st === 'pending') return '等待传输完成'
  if (st === 'success') return `已切到 ${release.value?.version || '新版本'} · ${phaseElapsed('online') || ''}`.trim().replace(/ ·$/, '')
  return phaseElapsed('online') || '切换软链'
}
const nowText = computed(() => {
  const r = run.value
  if (!r) return ''
  if (r.status === 'SUCCESS') return r.type === 'rollback'
    ? `回滚完成，线上已切回 ${release.value?.version || '所选版本'}`
    : `部署完成，线上已是 ${release.value?.version || '新版本'}`
  if (r.status === 'FAILED') return `执行失败 · ${r.errorMessage || r.errorCode || '未知错误'}`
  if (r.status === 'ABORTED') return '已中止'
  return `正在执行「${stepLabels[r.currentStep as StepKey] || '准备'}」${release.value ? `，线上仍是 ${release.value.version}，不影响访问` : ''}`
})
const nowTone = computed(() => run.value?.status === 'FAILED' ? 'fail' : run.value?.status === 'SUCCESS' ? 'ok' : run.value?.status === 'ABORTED' ? 'off' : 'run')

const envInfo = computed(() => {
  const m = envTagMeta(target.value?.envTag)
  return { label: m.fullLabel, cls: m.cls }
})

function statusVariant() {
  return runStatusMeta(run.value?.status, run.value?.type === 'rollback')
}

const actionErr = ref('')
async function load() {
  actionErr.value = ''
  try {
    const r = await api.getRun(runId.value)
    if (r) run.value = r
    else actionErr.value = '未找到该运行记录，可能已被删除。'
  } catch(e:any) { actionErr.value = String(e?.message||e) }
}
async function abort() { if (!run.value) return; actionErr.value=''; try { await api.abortDeploy(run.value.id) } catch(e:any){ actionErr.value = String(e?.message||e) } }
async function removeRunLog(runId: string) {
  if (!await ask.ask({ title: '删除部署日志？', message: '该次运行的日志文件会被删除，运行记录保留。', danger: true, confirmText: '删除日志' })) return
  actionErr.value = ''
  try { await api.deleteRunLog(runId); logs.value = []; toast.push('info', '日志已删除') }
  catch(e:any){ actionErr.value = String(e?.message||e) }
}

function logKey(e: LdpEvent) { return `${e.ts}|${e.log || e.message || ''}` }

async function preloadLogs() {
  if (!run.value) return
  try {
    const hist = await api.getRunLog(runId.value)
    if (!hist.length) return
    const seen = new Set<string>()
    const merged: LdpEvent[] = []
    for (const e of [...hist.filter(x => x.type === 'log' || x.type === 'error'), ...logs.value]) {
      const k = logKey(e)
      if (seen.has(k)) continue
      seen.add(k)
      merged.push(e)
    }
    merged.sort((a, b) => a.ts - b.ts)
    logs.value = merged.slice(-2000)
  } catch { /* 日志文件不存在时忽略 */ }
}

onMounted(async () => {
  try { await store.bootstrap() } catch { /* 单项失败已在 store 内兜底 */ }
  // 页面级订阅：只处理日志/step；result/error 的数据刷新由全局 handler 负责
  useRunEventsFor(() => runId.value, (e) => {
    if (e.type === 'log') { logs.value.push(e); if (logs.value.length > 2000) logs.value.shift() }
    if (e.type === 'step' && run.value && e.step) {
      run.value.steps = { ...run.value.steps, [e.step]: { status: e.status as StepStatus, elapsedMs: e.elapsedMs, message: e.message } }
      run.value.currentStep = e.step
      if (e.status === 'running') run.value.status = 'RUNNING' as any
    }
    if (e.type === 'result' || e.type === 'error') { load() }
  })
  await load()
  await preloadLogs()
})
watch(runId, async () => { logs.value = []; await load(); await preloadLogs() })
</script>

<template>
  <div v-if="run" class="run">
    <header class="run__head">
      <div class="run__crumb mono">
        <button class="crumb-back" @click="router.push('/releases')">←</button>
        <button class="crumb-link" @click="router.push('/releases')">版本管理</button>
        <span class="crumb-sep">/</span>
        <span class="crumb-run">RUN</span>
        <span class="crumb-id">{{ release?.version || run.id.slice(-12) }}</span>
      </div>
      <div class="run__title-row">
        <h1 class="run__title">
          {{ run.type==='rollback' ? '回滚' : '部署' }}
          <span class="run__title-sep">·</span>
          {{ project?.name || run.projectId }}
          <span class="run__arrow">→</span>
          {{ target?.name || run.targetId }}
        </h1>
        <span class="env" :class="envInfo.cls">{{ envInfo.label }}</span>
        <span class="run-status" :class="`run-status--${run.status.toLowerCase()}`"><i></i>{{ statusVariant().t }}</span>
        <span class="grow"></span>
        <button v-if="!['SUCCESS','FAILED','ABORTED'].includes(run.status)" class="act-danger" @click="abort">中止</button>
        <button v-if="run.logPath" class="act-muted" @click="removeRunLog(run.id)">删除日志</button>
      </div>
      <div class="run__meta mono">
        <span>{{ fmtTime(run.startedAt) }} 开始</span>
        <span class="meta-sep">·</span>
        <span>{{ server?.name || '未知服务器' }}{{ server ? ' · ' + server.host : '' }}</span>
        <template v-if="target?.remoteDir"><span class="meta-sep">·</span><span>{{ target.remoteDir }}</span></template>
        <span class="meta-sep">·</span>
        <span>第 {{ attemptNo }} 次部署</span>
        <template v-if="run.type==='rollback' && run.fromReleaseId"><span class="meta-sep">·</span><span>{{ run.fromReleaseId.slice(-12) }} → {{ run.toReleaseId?.slice(-12) }}</span></template>
      </div>
    </header>

    <div class="run__scroll">
      <div class="phases">
        <div v-for="p in phases" :key="p.id" class="phase-card" :class="`phase-card--${p.st}`">
          <div class="phase-card__head">
            <span class="phase-card__idx mono">{{ p.idx }}</span>
            <span class="phase-card__name">{{ p.name }}</span>
            <span class="phase-card__state mono">
              <template v-if="p.st==='success'">✓</template>
              <template v-else-if="p.st==='failed'">✕</template>
              <template v-else-if="p.st==='running'">{{ phasePct(p.st) }}%</template>
              <template v-else-if="p.st==='skipped'">–</template>
              <template v-else>—</template>
            </span>
          </div>
          <div class="phase-card__cmd mono">{{ phaseCmd(p.id) }}</div>
          <div class="phase-card__bar"><span :style="{ width: phasePct(p.st) + '%' }"></span></div>
          <div class="phase-card__foot mono">{{ phaseFoot(p.id, p.st) }}</div>
        </div>
      </div>

      <div class="nowbar" :class="`nowbar--${nowTone}`">
        <span class="nowbar__text">{{ nowText }}</span>
        <span class="nowbar__state mono">{{ run.status }}</span>
      </div>

      <button class="detail-toggle" :aria-expanded="detailOpen" @click="detailOpen=!detailOpen">
        <span class="detail-toggle__caret">›</span>
        <span>查看执行细节（{{ stepOrder.length }} 步）</span>
        <span class="mono" style="margin-left:auto">排查时用</span>
      </button>

      <div class="detail-panel" :class="{'is-open':detailOpen}">
        <div class="step-chips">
          <div v-for="(k, i) in stepOrder" :key="k" class="step-chip" :class="`step-chip--${sstatus(k)}`">
            <span class="step-chip__n mono">{{ String(i + 1).padStart(2, '0') }}</span>
            <span>{{ stepLabels[k] }}</span>
            <span v-if="run.steps?.[k]?.elapsedMs" class="step-chip__t mono">{{ fmtMs(run.steps[k].elapsedMs) }}</span>
          </div>
        </div>

        <div class="logbox">
          <div v-for="(l,i) in logs" :key="i" class="logline" :class="{'logline--cmd':l.log?.startsWith('$'),'logline--warn':l.level==='warn','logline--err':l.level==='error'}">
            <span class="logline__ts mono">{{ new Date(l.ts).toLocaleTimeString('zh-CN', { hour12: false }) }}</span>
            <span class="logline__msg mono">{{ l.log || l.message }}</span>
          </div>
          <div v-if="!logs.length" class="logline"><span class="logline__ts mono">—</span><span class="logline__msg" style="color:var(--text-tertiary)">等待事件…</span></div>
        </div>
      </div>

      <Alert v-if="actionErr" variant="destructive"><AlertDescription>{{ actionErr }}</AlertDescription></Alert>
    </div>

    <footer class="run__foot">
      <span class="mono">{{ target?.remoteDir }}</span>
      <span class="foot-sep">·</span>
      <span>{{ target?.deployMode==='versioned'?'版本目录模式':'覆盖模式' }}</span>
      <span class="foot-sep">·</span>
      <span>自动保留最近 {{ store.settings.keepReleases }} 个版本</span>
      <span class="grow"></span>
      <span v-if="run.status==='SUCCESS'" class="foot-ok">✓ 完成</span>
      <span v-else-if="run.status==='FAILED'" class="foot-fail">✕ 失败</span>
      <span v-else-if="run.status==='ABORTED'" class="foot-muted">已中止</span>
      <span v-else class="foot-run">进行中…</span>
    </footer>
  </div>
  <div v-else-if="actionErr" class="body">
    <Alert variant="destructive"><AlertDescription>{{ actionErr }}</AlertDescription></Alert>
    <div class="row row--gap" style="margin-top:var(--s-4)">
      <Button size='default' @click="load">重试</Button>
      <Button variant="secondary" size='default' @click="router.push('/projects')">返回项目</Button>
    </div>
  </div>
  <div v-else class="body"><Alert><AlertDescription>加载运行记录…</AlertDescription></Alert></div>
</template>

<style scoped>
.run { display:flex; flex-direction:column; height:100%; background:var(--bg-base); }
.run__head { flex:none; padding:18px var(--s-9) 0; }
.run__crumb { display:flex; align-items:center; gap:7px; font-size:10px; letter-spacing:.04em; color:var(--text-tertiary); }
.crumb-back, .crumb-link { border:0; background:transparent; padding:0; font-family:inherit; font-size:10px; color:var(--text-tertiary); cursor:pointer; letter-spacing:inherit; }
.crumb-link:hover { color:var(--text-primary); }
.crumb-sep { color:var(--text-disabled); }
.crumb-run { color:var(--text-secondary); }
.crumb-id { color:var(--text-tertiary); }
.run__title-row { display:flex; align-items:center; gap:10px; margin-top:12px; flex-wrap:wrap; }
.run__title { font-size:28px; line-height:1.2; font-weight:500; letter-spacing:-.025em; color:var(--text-primary); margin:0; display:flex; align-items:baseline; gap:7px; flex-wrap:wrap; }
.run__title-sep { color:var(--text-disabled); font-weight:400; }
.run__arrow { color:var(--accent); font-size:22px; }
.run-status { display:inline-flex; align-items:center; gap:5px; height:20px; padding:0 8px; border-radius:999px; font-size:10px; font-weight:600; border:1px solid var(--border-default); background:var(--bg-inset); color:var(--text-secondary); }
.run-status i { width:5px; height:5px; border-radius:50%; background:var(--text-tertiary); }
.run-status--success { color:var(--success); background:var(--success-weak); border-color:var(--success-border); }
.run-status--success i { background:var(--success); }
.run-status--failed { color:var(--danger); background:var(--danger-weak); border-color:var(--danger-border); }
.run-status--failed i { background:var(--danger); }
.run-status--running { color:var(--accent); background:var(--accent-weak); border-color:var(--accent-border); }
.run-status--running i { background:var(--accent); }
.grow { flex:1; }
.env { display:inline-flex; align-items:center; height:20px; padding:0 8px; border-radius:999px; font-size:10px; font-weight:600; border:1px solid transparent; letter-spacing:.02em; }
.env--prod { color:var(--danger); background:var(--danger-weak); border-color:var(--danger-border); }
.env--test { color:var(--accent); background:color-mix(in srgb, var(--accent) 12%, transparent); border-color:color-mix(in srgb, var(--accent) 32%, transparent); }
.env--stage { color:var(--warning); background:var(--warning-weak); border-color:var(--warning-border); }
.env--preview { color:var(--info); background:var(--info-weak); border-color:var(--info-border); }
.env--other { color:var(--text-tertiary); background:var(--bg-inset); border-color:var(--border-default); }
.act-danger { border:0; background:transparent; padding:0; font-family:inherit; font-size:var(--t-xs); color:var(--danger); cursor:pointer; }
.act-danger:hover { color:var(--danger); text-decoration:underline; }
.act-muted { border:0; background:transparent; padding:0; font-family:inherit; font-size:var(--t-xs); color:var(--text-tertiary); cursor:pointer; }
.act-muted:hover { color:var(--text-primary); }
.run__meta { display:flex; flex-wrap:wrap; align-items:center; gap:6px; margin-top:8px; font-size:10.5px; color:var(--text-tertiary); }
.meta-sep { color:var(--text-disabled); }
.run__scroll { flex:1; min-height:0; overflow:auto; padding:22px var(--s-9) 26px; display:flex; flex-direction:column; gap:16px; }
.phases { display:grid; grid-template-columns:repeat(3, minmax(0,1fr)); gap:16px; }
.phase-card { display:flex; flex-direction:column; padding:14px 18px 13px; border:1px solid var(--border-default); border-radius:var(--r-md); background:var(--bg-surface); }
.phase-card--running { border-color:var(--accent-border); background:color-mix(in srgb, var(--accent) 2%, var(--bg-surface)); box-shadow:0 0 0 1px var(--accent-border) inset; }
.phase-card--pending { background:var(--bg-inset); }
.phase-card--pending .phase-card__cmd,
.phase-card--pending .phase-card__name { color:var(--text-tertiary); }
.phase-card--pending .phase-card__bar span { background:transparent; }
.phase-card--failed { border-color:var(--danger-border); }
.phase-card__head { display:flex; align-items:center; gap:8px; }
.phase-card__idx { font-size:10px; color:var(--text-tertiary); }
.phase-card__name { font-size:var(--t-xs); font-weight:500; color:var(--text-secondary); }
.phase-card__state { margin-left:auto; font-size:11px; color:var(--accent); }
.phase-card--success .phase-card__state { color:var(--success); }
.phase-card--failed .phase-card__state { color:var(--danger); }
.phase-card--pending .phase-card__state { color:var(--text-disabled); }
.phase-card__cmd { margin-top:12px; font-size:11.5px; color:var(--text-primary); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.phase-card__bar { height:3px; margin-top:12px; border-radius:2px; background:var(--bg-inset); overflow:hidden; }
.phase-card__bar span { display:block; height:100%; border-radius:2px; background:var(--accent); transition:width .3s var(--ease); }
.phase-card--success .phase-card__bar span { background:var(--success); }
.phase-card--failed .phase-card__bar span { background:var(--danger); }
.phase-card__foot { margin-top:10px; font-size:10px; color:var(--text-tertiary); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.nowbar { display:flex; align-items:center; gap:12px; padding:12px 16px; border:1px solid var(--border-default); border-left:2px solid var(--accent); border-radius:var(--r-sm); background:var(--bg-surface); font-size:var(--t-sm); color:var(--text-secondary); }
.nowbar--ok { border-left-color:var(--success); }
.nowbar--fail { border-left-color:var(--danger); }
.nowbar--off { border-left-color:var(--text-disabled); }
.nowbar__text { flex:1; min-width:0; }
.nowbar__state { flex:none; font-size:10px; letter-spacing:.04em; color:var(--text-tertiary); }
.detail-toggle { display:flex; align-items:center; gap:8px; border:0; background:transparent; padding:0; font-family:inherit; font-size:var(--t-xs); color:var(--text-secondary); cursor:pointer; }
.detail-toggle__caret { color:var(--text-tertiary); transition:transform var(--dur-fast) var(--ease); display:inline-block; }
.detail-toggle[aria-expanded="true"] .detail-toggle__caret { transform:rotate(90deg); }
.detail-toggle .mono { color:var(--text-disabled); }
.detail-panel { display:none; }
.detail-panel.is-open { display:flex; flex-direction:column; gap:12px; }
.step-chips { display:flex; flex-wrap:wrap; gap:6px; }
.step-chip { display:inline-flex; align-items:center; gap:6px; height:24px; padding:0 9px; border:1px solid var(--border-subtle); border-radius:var(--r-sm); background:var(--bg-surface); font-size:10.5px; color:var(--text-tertiary); }
.step-chip__n { font-size:9.5px; color:var(--text-disabled); }
.step-chip__t { font-size:9.5px; color:var(--text-disabled); }
.step-chip--success { border-color:var(--success-border); color:var(--text-secondary); }
.step-chip--success .step-chip__n { color:var(--success); }
.step-chip--running { border-color:var(--accent-border); background:var(--accent-weak); color:var(--text-primary); }
.step-chip--running .step-chip__n { color:var(--accent); }
.step-chip--failed { border-color:var(--danger-border); color:var(--danger); }
.step-chip--skipped { opacity:.6; }
.logbox { padding:18px 24px; border:1px solid var(--border-default); border-radius:var(--r-md); background:var(--bg-inset); }
.logline { display:flex; flex-direction:column; gap:1px; padding:5px 0; }
.logline__ts { font-size:9.5px; color:var(--text-disabled); }
.logline__msg { font-size:11px; line-height:1.7; color:var(--text-secondary); white-space:pre-wrap; word-break:break-word; }
.logline--cmd .logline__msg { color:var(--accent); }
.logline--warn .logline__msg { color:var(--warning); }
.logline--err .logline__msg { color:var(--danger); }
.run__foot { flex:none; display:flex; align-items:center; gap:7px; padding:10px var(--s-9); border-top:1px solid var(--border-subtle); background:var(--bg-surface); font-size:10px; color:var(--text-tertiary); }
.foot-sep { color:var(--text-disabled); }
.foot-ok { color:var(--success); }
.foot-fail { color:var(--danger); }
.foot-muted { color:var(--text-tertiary); }
.foot-run { color:var(--accent); }
</style>
