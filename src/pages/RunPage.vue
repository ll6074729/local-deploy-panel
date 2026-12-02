<script setup lang="ts">
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { ref, computed, onMounted, onUnmounted, watch } from 'vue'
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
const detailOpen = ref(false)
let unlisten: (() => void) | null = null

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
  { id:'prep', idx:'1', name:'准备', desc: run.value?.type==='rollback' ? '直接取本地版本包，不重新构建' : '本地构建并打包', st: phaseStatus('prep') },
  { id:'transfer', idx:'2', name:'传输', desc:'备份线上，上传新文件', st: phaseStatus('transfer') },
  { id:'online', idx:'3', name:'上线', desc:'切换版本并重启服务', st: phaseStatus('online') },
]))

const project = computed(() => run.value ? store.projectById[run.value.projectId] : null)
const target = computed(() => run.value ? store.targetById[run.value.targetId] : null)
const server = computed(() => target.value ? store.serverById[target.value.serverId] : null)

const envInfo = computed(() => {
  const tag = (target.value?.envTag || '').toLowerCase()
  if (['prod', 'production', 'live'].includes(tag)) return { label: '生产环境', cls: 'env--prod' }
  if (['preview'].includes(tag)) return { label: '预览环境', cls: 'env--preview' }
  if (['test', 'testing', 'dev', 'develop'].includes(tag)) return { label: '测试环境', cls: 'env--test' }
  if (['stage', 'staging'].includes(tag)) return { label: '预发布环境', cls: 'env--stage' }
  return tag ? { label: tag, cls: 'env--other' } : { label: '未标注环境', cls: 'env--other' }
})

function fmtMs(ms?: number) { if(ms==null) return ''; const s=ms/1000; return s<60?`${s.toFixed(1)}s`:`${Math.floor(s/60)}m ${Math.round(s%60)}s` }
function statusVariant() {
  const s = run.value?.status
  if (s === 'SUCCESS') return { t: run.value?.type === 'rollback' ? '已回滚' : '已成功', variant: 'success' as const }
  if (s === 'FAILED') return { t: '已失败', variant: 'destructive' as const }
  if (s === 'ABORTED') return { t: '已中止', variant: 'warning' as const }
  return { t: '进行中', variant: 'accent' as const }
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
  unlisten = await api.onRunEvent((e) => {
    if (e.runId !== runId.value) return
    if (e.type === 'log') { logs.value.push(e); if (logs.value.length > 2000) logs.value.shift() }
    if (e.type === 'step' && run.value && e.step) {
      run.value.steps = { ...run.value.steps, [e.step]: { status: e.status as StepStatus, elapsedMs: e.elapsedMs, message: e.message } }
      run.value.currentStep = e.step
      if (e.status === 'running') run.value.status = 'RUNNING' as any
    }
    if (e.type === 'result' || e.type === 'error') { load(); store.refreshRuns(); store.refreshReleases(); store.refreshTargets() }
  })
  await load()
  await preloadLogs()
})
onUnmounted(() => { unlisten?.() })
watch(runId, async () => { logs.value = []; await load(); await preloadLogs() })
</script>

<template>
  <div v-if="run" class="run">
    <div class="run__head">
      <div>
        <div class="run__title">
          <Button variant="ghost" size='sm' @click="router.back()">←</Button>
          <span>{{ run.type==='rollback' ? '回滚' : '部署' }} · {{ project?.name || run.projectId }} <span class="faint">→</span> {{ target?.name || run.targetId }}</span>
          <span class="env" :class="envInfo.cls">{{ envInfo.label }}</span>
          <span v-if="run.type==='rollback'" class="optag optag--rollback">回滚</span>
          <Badge :variant="statusVariant().variant" dot>{{ statusVariant().t }}</Badge>
        </div>
        <div class="run__sub">
          <span>项目：{{ project?.name || run.projectId }}</span>
          <span> · </span>
          <span>{{ server?.name || '未知服务器' }}{{ server ? ' · ' + server.host : '' }}</span>
          <template v-if="target?.remoteDir"> · <span class="mono">{{ target.remoteDir }}</span></template>
          <template v-if="run.type==='rollback'"> · <span class="mono">{{ run.fromReleaseId?.slice(-12) }}</span> → <span class="mono">{{ run.toReleaseId?.slice(-12) }}</span></template>
        </div>
      </div>
      <div class="row row--gap">
        <Button variant="secondary" size='sm' v-if="!['SUCCESS','FAILED','ABORTED'].includes(run.status)" @click="abort">中止</Button>
        <Button variant="ghost" size='sm' v-if="run.logPath" @click="removeRunLog(run.id)">删除日志</Button>
      </div>
    </div>

    <div class="run__steps">
      <div class="phases">
        <template v-for="(p,i) in phases" :key="p.id">
          <div class="phase-arrow" v-if="i>0">›</div>
          <div class="phase" :class="{'phase--done':p.st==='success','phase--running':p.st==='running','phase--failed':p.st==='failed','phase--skipped':p.st==='skipped'}">
            <div class="phase__head"><span class="phase__idx">{{ p.st==='success'?'✓':p.st==='failed'?'✕':p.st==='skipped'?'–':p.idx }}</span><span class="phase__name">{{ p.name }}</span></div>
            <div class="phase__desc">{{ p.desc }}</div>
            <div class="phase__bar"><span :style="{width: p.st==='success'? '100%': p.st==='running'?'55%':'0'}"></span></div>
          </div>
        </template>
      </div>
      <div class="nowbar">
        <span class="nowbar__dot" :class="{'nowbar__dot--ok':run.status==='SUCCESS','nowbar__dot--fail':run.status==='FAILED'||run.status==='ABORTED'}"></span>
        <span v-if="run.status==='SUCCESS'">{{ run.type==='rollback' ? `已从 ${run.fromReleaseId} 切回 ${run.toReleaseId}` : '部署完成，线上已是新版本' }}</span>
        <span v-else-if="run.status==='FAILED'" style="color:var(--danger)">执行失败 · {{ run.errorMessage || run.errorCode }}</span>
        <span v-else-if="run.status==='ABORTED'">已中止</span>
        <span v-else>正在执行 {{ stepLabels[run.currentStep as StepKey] || '…' }}</span>
        <div class="nowbar__tail"><span class="faint mono">{{ run.errorCode || '' }}</span></div>
      </div>
      <button class="detail-toggle" :aria-expanded="detailOpen" @click="detailOpen=!detailOpen"><span class="detail-toggle__caret">▶</span><span>查看执行细节（8 步）</span><span class="mono" style="margin-left:auto">排查时用</span></button>
      <div class="detail-panel" :class="{'is-open':detailOpen}">
        <div class="stepper">
          <div v-for="k in stepOrder" :key="k" class="step" :class="{'step--done':sstatus(k)==='success','step--running':sstatus(k)==='running','step--failed':sstatus(k)==='failed','step--skipped':sstatus(k)==='skipped'}">
            <div class="step__node">{{ sstatus(k)==='success'?'✓':sstatus(k)==='failed'?'✕':sstatus(k)==='skipped'?'–':(stepOrder.indexOf(k)+1) }}</div>
            <div class="step__label">{{ stepLabels[k] }}</div>
            <div class="step__time">{{ fmtMs(run.steps?.[k]?.elapsedMs) }}</div>
          </div>
        </div>
      </div>
    </div>

    <div class="run__body">
      <Alert v-if="actionErr" variant="destructive"><AlertDescription>{{ actionErr }}</AlertDescription></Alert>
      <div class="log grow" style="min-height:0">
        <div class="log__bar"><div class="row row--gap"><span>技术日志</span><span class="faint" style="font-size:var(--t-2xs)">实时事件流</span></div><span class="faint">{{ logs.length }} 行</span></div>
        <div class="log__body">
          <div v-for="(l,i) in logs" :key="i" class="log__line" :class="{'log__line--cmd':l.log?.startsWith('$'),'log__line--warn':l.level==='warn','log__line--err':l.level==='error'}">
            <span class="log__ln">{{ i+1 }}</span>
            <span class="log__ts">{{ new Date(l.ts).toLocaleTimeString() }}</span>
            <span class="log__msg">{{ l.log || l.message }}</span>
          </div>
          <div v-if="!logs.length" class="log__line"><span class="log__ln">—</span><span class="log__ts"></span><span class="log__msg" style="color:var(--text-tertiary)">等待事件…</span></div>
        </div>
      </div>
    </div>

    <div class="run__foot">
      <div class="row row--gap"><span class="mono">{{ target?.remoteDir }}</span><span>·</span><span>{{ target?.deployMode==='versioned'?'版本目录模式':'覆盖模式' }}</span></div>
      <div class="row row--gap"><span v-if="run.status==='SUCCESS'" style="color:var(--success)">✓ 完成</span><span v-else-if="run.status==='FAILED'" style="color:var(--danger)">✕ 失败</span><span v-else>进行中…</span></div>
    </div>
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
.run { display:flex; flex-direction:column; height:100%; }
.run__head { flex:none; display:flex; align-items:center; justify-content:space-between; gap:var(--s-4); padding:var(--s-4) var(--s-6); border-bottom:1px solid var(--border-subtle); background:var(--bg-surface); }
.run__title { font-size:var(--t-lg); font-weight:600; display:flex; align-items:center; gap:var(--s-3); flex-wrap:wrap; }
.env { display:inline-flex; align-items:center; height:20px; padding:0 8px; border-radius:999px; font-size:11px; font-weight:600; border:1px solid transparent; letter-spacing:.02em; }
.env--prod { color:var(--danger); background:var(--danger-weak); border-color:var(--danger-border); }
.env--test { color:var(--accent); background:color-mix(in srgb, var(--accent) 12%, transparent); border-color:color-mix(in srgb, var(--accent) 32%, transparent); }
.env--stage { color:var(--warning); background:var(--warning-weak); border-color:var(--warning-border); }
.env--preview { color:var(--info); background:var(--info-weak); border-color:var(--info-border); }
.env--other { color:var(--text-tertiary); background:var(--bg-inset); border-color:var(--border-default); }
.run__sub { font-size:var(--t-sm); color:var(--text-tertiary); margin-top:2px; font-family:var(--font-mono); }
.run__steps { flex:none; border-bottom:1px solid var(--border-subtle); background:var(--bg-surface); }
.run__body { flex:1; min-height:0; overflow:auto; padding:var(--s-5) var(--s-6); display:flex; flex-direction:column; gap:var(--s-4); }
.run__foot { flex:none; display:flex; align-items:center; justify-content:space-between; padding:var(--s-3) var(--s-6); border-top:1px solid var(--border-subtle); background:var(--bg-surface); font-size:var(--t-xs); color:var(--text-tertiary); }
</style>
