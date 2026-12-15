<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { fmtMs } from '../lib/format'
import { api } from '../lib/api'
import type { DeployRun, StepKey } from '../types'
import { useAppStore } from '../stores/app'

const props = defineProps<{
  open: boolean
  /** 本次一键部署发起的运行 id 列表 */
  runIds: string[]
}>()

const emit = defineEmits<{
  (e: 'update:open', v: boolean): void
  (e: 'openRun', runId: string): void
}>()

const store = useAppStore()
const activeProject = ref<string>('')
const activeRunId = ref<string>('')
const now = ref(Date.now())
let timer: number | undefined

watch(() => props.open, (v) => {
  if (v) {
    now.value = Date.now()
    if (!timer) timer = window.setInterval(() => { now.value = Date.now() }, 1000)
  } else if (timer) { window.clearInterval(timer); timer = undefined }
})
onUnmounted(() => { if (timer) window.clearInterval(timer) })

const rows = computed(() => props.runIds
  .map(id => store.runs.find(r => r.id === id))
  .filter((r): r is DeployRun => !!r))

const projectTabs = computed(() => {
  const seen: { id: string; name: string }[] = []
  for (const r of rows.value) {
    const name = store.projectById[r.projectId]?.name || '未知项目'
    if (!seen.some(s => s.id === r.projectId)) seen.push({ id: r.projectId, name })
  }
  return seen
})

const visibleRows = computed(() => rows.value.filter(r => r.projectId === activeProject.value))
const activeRun = computed(() => visibleRows.value.find(r => r.id === activeRunId.value) || visibleRows.value[0])

watch([() => props.open, rows], () => {
  if (!props.open) return
  if (!activeProject.value || !projectTabs.value.some(t => t.id === activeProject.value)) {
    activeProject.value = projectTabs.value[0]?.id || ''
  }
  if (!activeRunId.value || !visibleRows.value.some(r => r.id === activeRunId.value)) {
    activeRunId.value = visibleRows.value[0]?.id || ''
  }
}, { immediate: true })

watch(visibleRows, (list) => {
  if (list.length && !list.some(r => r.id === activeRunId.value)) activeRunId.value = list[0].id
})

const ENV_LABEL: Record<string, string> = { prod: '生产', preview: '预览', test: '测试' }
const envLabel = (r?: DeployRun) => ENV_LABEL[store.targetById[r?.targetId || '']?.envTag || ''] || '测试'
const envCls = (r?: DeployRun) => `env--${store.targetById[r?.targetId || '']?.envTag || 'test'}`
const targetName = (r?: DeployRun) => store.targetById[r?.targetId || '']?.name || (r?.targetId || '').slice(-8)
const projectName = (r?: DeployRun) => store.projectById[r?.projectId || '']?.name || ''
const serverLine = (r?: DeployRun) => {
  const t = store.targetById[r?.targetId || '']
  const s = t ? store.serverById[t.serverId] : undefined
  return [s?.host || s?.name, t?.remoteDir].filter(Boolean).join(' · ')
}

const ORDER = ['CREATED','PRECHECK','BUILDING','PACKING','BACKUP','UPLOADING','SWITCHING','POST_ACTION','SUCCESS']
const PCT: Record<string, number> = { CREATED: 2, PRECHECK: 8, BUILDING: 30, PACKING: 46, BACKUP: 55, UPLOADING: 66, SWITCHING: 86, POST_ACTION: 94, SUCCESS: 100 }
const isDone = computed(() => !!activeRun.value && ['SUCCESS','FAILED','ABORTED'].includes(activeRun.value.status))
const pct = computed(() => activeRun.value ? (isDone.value && activeRun.value.status === 'SUCCESS' ? 100 : (PCT[activeRun.value.status] ?? 0)) : 0)
function phaseState(s: 'build'|'transfer'|'switch'): 'success'|'running'|'pending'|'failed' {
  const r = activeRun.value
  if (!r) return 'pending'
  const idx = ORDER.indexOf(r.status)
  const ranges = { build: [1,3], transfer: [4,5], switch: [6,7] }
  const [lo, hi] = ranges[s]
  if (r.status === 'FAILED') {
    const stepMap: Record<string, StepKey> = { build: 'build', transfer: 'upload', switch: 'switch' }
    return r.steps?.[stepMap[s]]?.status === 'failed' ? 'failed' : (idx > hi ? 'success' : 'pending')
  }
  if (idx > hi || r.status === 'SUCCESS') return 'success'
  if (idx >= lo && idx <= hi) return 'running'
  return 'pending'
}

const transferFill = computed(() => {
  const r = activeRun.value
  if (!r) return 0
  const st = phaseState('transfer')
  if (st === 'success') return 100
  if (st !== 'running') return 0
  return Math.max(8, Math.min(100, Math.round(((pct.value - 46) / 40) * 100)))
})

const statusText = computed(() => {
  const r = activeRun.value
  if (!r) return ''
  if (r.status === 'SUCCESS') return '已完成'
  if (r.status === 'FAILED') return '已失败'
  if (r.status === 'ABORTED') return '已中止'
  const map: Record<string, string> = { CREATED: '准备中', PRECHECK: '环境预检', BUILDING: '构建', PACKING: '打包', BACKUP: '远端备份', UPLOADING: '传输', SWITCHING: '解压覆盖', POST_ACTION: '后置命令' }
  return map[r.status] || r.status
})

const elapsedText = computed(() => {
  const r = activeRun.value
  if (!r) return '00:00'
  const ms = (r.finishedAt || now.value) - r.startedAt
  const s = Math.max(0, Math.floor(ms / 1000))
  return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`
})

const stepLabel: Record<StepKey, string> = {
  precheck: '环境预检', build: '安装并构建', pack: '打包产物', backup: '远端备份',
  upload: '上传产物', switch: '解压覆盖远端目录', postAction: '执行后置命令', done: '完成',
}
const termLines = computed(() => {
  const r = activeRun.value
  if (!r) return [] as { t: string; s: string }[]
  const lines: { t: string; s: string }[] = []
  const buildCmd = store.projectById[r.projectId]?.buildConfig?.buildCmd || 'pnpm build'
  lines.push({ t: 'cmd', s: `$ ${buildCmd}` })
  for (const k of ['precheck','build','pack','backup','upload','switch','postAction','done'] as StepKey[]) {
    const st = r.steps?.[k]
    if (!st) continue
    if (st.status === 'success') lines.push({ t: 'ok', s: `✓ ${stepLabel[k]}${st.elapsedMs ? ` · ${fmtMs(st.elapsedMs)}` : ''}${st.message ? ` · ${st.message}` : ''}` })
    else if (st.status === 'running') lines.push({ t: 'run', s: `› ${st.message || stepLabel[k]}…` })
    else if (st.status === 'failed') lines.push({ t: 'err', s: `✕ ${st.message || stepLabel[k]}` })
    else if (st.message) lines.push({ t: 'dim', s: `· ${st.message}` })
  }
  if (r.errorMessage) lines.push({ t: 'err', s: `✕ ${r.errorMessage}` })
  if (r.status === 'SUCCESS') lines.push({ t: 'dim', s: `· ${store.targetById[r.targetId]?.remoteDir || ''} 已更新为新版本` })
  else if (!isDone.value) lines.push({ t: 'dim', s: '· 解压覆盖线上目录期间请勿中断' })
  return lines
})

const progressLine = computed(() => {
  const r = activeRun.value
  if (!r) return ''
  if (r.status === 'SUCCESS') return '全部步骤已完成'
  if (r.status === 'FAILED') return `执行失败${r.errorCode ? ' · ' + r.errorCode : ''}`
  if (r.status === 'ABORTED') return '已中止'
  const step = stepLabel[(r.currentStep || 'build') as StepKey] || '执行'
  return `${step} · ${statusText.value}`
})

const actionErr = ref('')
async function abort() {
  const r = activeRun.value
  if (!r) return
  actionErr.value = ''
  try { await api.abortDeploy(r.id) } catch (e:any) { actionErr.value = String(e?.message || e) }
}
function close() { emit('update:open', false) }
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="max-w-[520px] monitor" :show-close="false">
      <div class="mon-head">
        <div class="mon-head__main">
          <DialogTitle class="mon-title">{{ isDone ? (activeRun?.status === 'SUCCESS' ? '部署完成' : '部署结束') : '正在部署' }}</DialogTitle>
          <DialogDescription class="mon-sub">
            <span class="mon-sub__name">{{ projectName(activeRun) }}</span>
            <span class="env" :class="envCls(activeRun)">{{ envLabel(activeRun) }}</span>
            <span class="mon-sub__host mono">{{ serverLine(activeRun) }}</span>
          </DialogDescription>
        </div>
        <span class="mon-timer mono">{{ elapsedText }}</span>
      </div>

      <div v-if="projectTabs.length > 1" class="mon-tabs">
        <button v-for="t in projectTabs" :key="t.id" class="mon-tab" :class="{ 'is-on': activeProject === t.id }" @click="activeProject = t.id; activeRunId = ''">{{ t.name }}</button>
      </div>

      <div v-if="visibleRows.length > 1" class="mon-runs">
        <button v-for="r in visibleRows" :key="r.id" class="mon-run" :class="{ 'is-on': activeRun?.id === r.id }" @click="activeRunId = r.id">
          <span>{{ targetName(r) }}</span>
          <span class="env" :class="envCls(r)">{{ envLabel(r) }}</span>
        </button>
      </div>

      <div class="mon-phases">
        <span class="mon-phase" :class="`is-${phaseState('build')}`">构建</span>
        <span class="mon-phase__conn" :class="{ 'is-on': phaseState('build') === 'success' }">
          <span v-if="phaseState('build') === 'success'" class="mon-phase__tick">✓</span>
        </span>
        <span class="mon-phase" :class="`is-${phaseState('transfer')}`">传输</span>
        <span class="mon-phase__conn" :class="{ 'is-on': phaseState('transfer') === 'success' }">
          <span class="mon-phase__fill" :style="{ width: transferFill + '%' }"></span>
          <span class="mon-phase__pct mono">{{ pct }}%</span>
        </span>
        <span class="mon-phase" :class="`is-${phaseState('switch')}`">切换</span>
        <span class="mon-phase__end mono">–</span>
      </div>

      <div class="mon-progress">
        <span class="mon-progress__text">{{ progressLine }}</span>
        <span class="mon-progress__pct mono">{{ pct }}%</span>
      </div>

      <div class="mon-term">
        <div v-for="(l,i) in termLines" :key="i" class="mon-line" :class="`mon-line--${l.t}`"><span class="mono">{{ l.s }}</span></div>
        <div v-if="!termLines.length" class="mon-line mon-line--dim"><span class="mono">等待事件…</span></div>
      </div>

      <div v-if="actionErr" class="mon-err">{{ actionErr }}</div>

      <div class="mon-foot">
        <span class="mon-foot__hint">{{ isDone ? '关闭不影响执行结果' : '关闭不影响执行' }}</span>
        <button v-if="!isDone" class="btn btn--outline btn--sm mon-abort" @click="abort">中止部署</button>
        <button class="btn btn--primary btn--sm" @click="close">{{ isDone ? '完成' : '后台运行' }}</button>
      </div>
    </DialogContent>
  </Dialog>
</template>

<style scoped>
.monitor { gap:12px !important; }
.mon-head { display:flex; align-items:flex-start; justify-content:space-between; gap:12px; }
.mon-head__main { display:flex; flex-direction:column; gap:5px; min-width:0; }
.mon-title { font-size:19px; font-weight:600; letter-spacing:-.02em; color:var(--text-primary); }
.mon-sub { display:flex; align-items:center; gap:8px; flex-wrap:wrap; font-size:var(--t-xs); color:var(--text-secondary); }
.mon-sub__name { color:var(--text-primary); font-weight:500; }
.mon-sub__host { font-size:10.5px; color:var(--text-tertiary); }
.mon-timer { font-size:11px; color:var(--text-tertiary); padding-top:3px; }
.env { display:inline-flex; align-items:center; height:18px; padding:0 7px; border-radius:999px; font-size:9.5px; font-weight:600; border:1px solid transparent; }
.env--prod { color:var(--warning); background:var(--warning-weak); border-color:var(--warning-border); }
.env--test { color:var(--accent); background:var(--accent-weak); border-color:var(--accent-border); }
.env--preview { color:var(--info); background:var(--info-weak); border-color:var(--info-border); }
.env--other { color:var(--text-tertiary); background:var(--bg-inset); border-color:var(--border-default); }
.mon-tabs, .mon-runs { display:flex; align-items:center; gap:6px; flex-wrap:wrap; }
.mon-tab { border:0; background:transparent; padding:3px 0; font-family:inherit; font-size:var(--t-xs); color:var(--text-tertiary); cursor:pointer; border-bottom:2px solid transparent; }
.mon-tab.is-on { color:var(--text-primary); border-bottom-color:var(--accent); }
.mon-run { display:inline-flex; align-items:center; gap:6px; padding:3px 8px; border:1px solid var(--border-default); border-radius:var(--r-sm); background:var(--bg-surface); font-size:10.5px; color:var(--text-secondary); cursor:pointer; }
.mon-run.is-on { border-color:var(--accent-border); background:var(--accent-weak); color:var(--text-primary); }
.mon-phases { display:flex; align-items:center; gap:0; padding:2px 0 10px; }
.mon-phase { position:relative; padding:0 2px 6px; font-size:var(--t-xs); color:var(--text-tertiary); white-space:nowrap; }
.mon-phase::after { content:''; position:absolute; left:2px; right:2px; bottom:0; height:2px; border-radius:1px; background:var(--border-subtle); }
.mon-phase.is-running, .mon-phase.is-success { color:var(--text-primary); }
.mon-phase.is-running::after, .mon-phase.is-success::after { background:var(--accent); }
.mon-phase.is-failed { color:var(--danger); }
.mon-phase.is-failed::after { background:var(--danger); }
.mon-phase__conn { position:relative; flex:1; display:flex; align-items:center; justify-content:flex-end; height:2px; margin:0 8px 6px; background:var(--border-subtle); }
.mon-phase__conn.is-on { background:var(--accent); }
.mon-phase__fill { position:absolute; left:0; top:0; height:100%; background:var(--accent); border-radius:1px; transition:width .3s var(--ease); }
.mon-phase__tick { position:absolute; right:-4px; top:50%; transform:translateY(-50%); display:inline-flex; align-items:center; justify-content:center; width:14px; height:14px; border-radius:50%; border:1px solid var(--success-border); background:var(--success-weak); color:var(--success); font-size:8px; }
.mon-phase__pct { position:absolute; right:0; top:-16px; font-size:9.5px; color:var(--text-tertiary); }
.mon-phase__end { margin:0 0 6px 8px; font-size:10px; color:var(--text-tertiary); }
.mon-progress { display:flex; align-items:center; justify-content:space-between; font-size:10.5px; color:var(--text-secondary); }
.mon-progress__pct { color:var(--text-tertiary); }
.mon-term { display:flex; flex-direction:column; gap:5px; padding:14px 18px; border:1px solid var(--border-default); border-radius:10px; background:var(--bg-surface); }
.mon-line { font-size:11.5px; line-height:1.75; color:var(--text-secondary); word-break:break-word; }
.mon-line--cmd { color:var(--accent); }
.mon-line--ok { color:var(--success); }
.mon-line--run { color:var(--text-primary); }
.mon-line--err { color:var(--danger); }
.mon-line--dim { color:var(--text-tertiary); }
.mon-err { font-size:var(--t-xs); color:var(--danger); }
.mon-foot { display:flex; align-items:center; gap:10px; margin-top:4px; }
.mon-foot__hint { margin-right:auto; font-size:10.5px; color:var(--text-tertiary); }
.mon-abort { color:var(--danger); border-color:var(--danger-border); }
.mon-abort:hover { background:var(--danger-weak); }
</style>
