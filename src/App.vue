<script setup lang="ts">
import { envTagMeta, platformLabel } from '@/lib/format'
import { useRunEvents } from './composables/useRunEvents'
import { computed, onMounted, ref } from 'vue'
import { RouterView, RouterLink, useRoute } from 'vue-router'
import { useAppStore } from './stores/app'
import { useToastStore } from './stores/toast'
import ToastHost from './components/ToastHost.vue'
import ConfirmHost from './components/ConfirmHost.vue'
import { Badge } from '@/components/ui/badge'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { api } from './lib/api'
import appIcon from '../icons/128x128.png'

const store = useAppStore()
const toast = useToastStore()
const route = useRoute()

// 平台检测：macOS 用自绘标题栏（Overlay 红绿灯），Windows 用系统原生标题栏
const isMac = /Macintosh|Mac OS/i.test(navigator.userAgent)

// 应用版本（动态读取，避免发版时漏改 UI 里的写死版本号）
const appVersion = ref('v0.1.0')
// 平台文案来自后端（macOS / Windows / Linux + 架构），不再写死
const platformText = computed(() => platformLabel(store.platform?.os, store.platform?.arch))

// ---- 明暗主题 ----
const theme = ref<'dark' | 'light'>(
  (typeof localStorage !== 'undefined' && localStorage.getItem('ldp-theme')) === 'dark' ? 'dark' : 'light',
)
function applyTheme() {
  if (theme.value === 'light') document.documentElement.setAttribute('data-theme', 'light')
  else document.documentElement.removeAttribute('data-theme')
  try { localStorage.setItem('ldp-theme', theme.value) } catch { /* 忽略 */ }
}
function toggleTheme() { theme.value = theme.value === 'dark' ? 'light' : 'dark'; applyTheme() }
applyTheme()

onMounted(() => {
  import('@tauri-apps/api/app').then(m => m.getVersion()).then(v => { if (v) appVersion.value = `v${v}` }).catch(() => {})
})

// ---- 更新检查（利用 GitHub Releases） ----
const update = ref<{ latestVersion?: string; releaseUrl: string } | null>(null)
async function checkUpdateOnce() {
  try {
    const info = await api.checkUpdate()
    if (info.hasUpdate) {
      update.value = { latestVersion: info.latestVersion, releaseUrl: info.releaseUrl }
      toast.push('info', `发现新版本 v${info.latestVersion}`, '前往侧栏或设置页下载', undefined)
    }
  } catch { /* 无网络或仓库暂无版本时静默 */ }
}

// 全局部署/回滚结果提示：无论当前在哪个页面都会弹出（useRunEvents 单例订阅）
useRunEvents((e) => { void onRunEvent(e) })

onMounted(() => {
  store.bootstrap()
  // 启动时检查一次更新（GitHub Releases）
  setTimeout(checkUpdateOnce, 1500)
})

async function openRelease() {
  if (update.value) { try { await api.openUrl(update.value.releaseUrl) } catch { /* 忽略 */ } }
}

const envLabel = (tag?: string) => envTagMeta(tag).fullLabel

async function onRunEvent(e: { type: string; runId: string; status?: string; message?: string; mode?: string }) {
  if (e.type !== 'result' && e.type !== 'error') return
  // 刷新数据，保证任何页面看到的记录都是最新的。
  store.invalidate(['runs','releases','targets'])
  let run = store.runs.find(r => r.id === e.runId)
  if (!run) {
    try { await store.refreshRuns(); run = store.runs.find(r => r.id === e.runId) } catch { /* 忽略 */ }
  }
  const projectName = run ? store.projectById[run.projectId]?.name : undefined
  const target = run ? store.targetById[run.targetId] : undefined
  const scope = [projectName, target?.name].filter(Boolean).join(' · ') || '部署任务'
  const env = target ? `（${envLabel(target.envTag)}）` : ''
  const isRollback = (e.mode || run?.type) === 'rollback'
  const verb = isRollback ? '回滚' : '部署'
  // 状态以运行状态为准：ABORTED 是用户主动中止，不是失败
  if (e.type === 'result' && e.status === 'SUCCESS') {
    toast.push('success', `${verb}成功${env}`, scope, e.runId)
  } else if (e.type === 'error' && e.status === 'ABORTED') {
    toast.push('info', `${verb}已中止`, scope, e.runId)
  } else if (e.type === 'error') {
    toast.push('error', `${verb}失败${env}`, e.message || scope, e.runId)
  }
}

const nav = [
  { to: '/projects', label: '项目' },
  { to: '/servers', label: '服务器' },
  { to: '/releases', label: '版本管理' },
  { to: '/settings', label: '设置' },
]
</script>

<template>
  <div class="app-shell">
    <header v-if="isMac" class="titlebar" data-tauri-drag-region>
      <!-- 左侧留白给系统红绿灯按钮（位置由 tauri.conf.json 的 trafficLightPosition 决定） -->
      <div class="titlebar__lights-space" data-tauri-drag-region></div>
      <div class="titlebar__name" data-tauri-drag-region>本地部署面板</div>
      <div class="titlebar__tools">
        <button class="theme-btn" :title="theme === 'dark' ? '切换到浅色' : '切换到深色'" @click="toggleTheme">{{ theme === 'dark' ? '☀' : '☾' }}</button>
        <span v-if="platformText" class="titlebar__meta mono">{{ platformText }}</span>
      </div>
    </header>
    <div class="app-body">
      <aside class="side">
        <div class="side__brand" data-tauri-drag-region>
          <img :src="appIcon" class="side__logo" alt="本地部署面板" />
          <div>
            <div class="side__name">本地部署面板</div>
            <div class="side__ver">{{ appVersion }} · 本机</div>
          </div>
        </div>
        <div class="side__label"><span>导航</span></div>
        <RouterLink v-for="(n, i) in nav" :key="n.to" :to="n.to" class="side__item" :class="{ 'is-on': route.path.startsWith(n.to) }">
          <span class="side__idx">{{ String(i + 1).padStart(2, '0') }}</span>
          <span>{{ n.label }}</span>
        </RouterLink>
        <div class="side__foot">
          <button v-if="update" class="side__update" @click="openRelease" title="点击前往下载">
            <Badge variant="accent" dot>新版本 v{{ update.latestVersion }}</Badge>
          </button>
          <div class="side__status">
            <span class="side__pulse"></span>
            <span class="side__status-label">运行中</span>
            <span class="side__status-meta mono">本机</span>
          </div>
          <div class="side__note">数据只在本机 · 不上传</div>
        </div>
      </aside>
      <main class="main">
        <RouterView v-if="store.ready || !store.loading" />
        <div v-else class="body"><Alert><AlertDescription>正在加载本地数据…</AlertDescription></Alert></div>
      </main>
    </div>
    <ToastHost />
    <ConfirmHost />
  </div>
</template>

<style scoped>
.app-shell { display:flex; flex-direction:column; height:100vh; background:var(--bg-base); color:var(--text-primary); }
/* 全宽标题栏：红绿灯（最左）+ 应用名 + 右侧徽标 */
.titlebar { height:var(--titlebar-h); flex:none; display:flex; align-items:center; gap:var(--s-3); padding:0 var(--s-4); background:var(--bg-surface); border-bottom:1px solid var(--border-subtle); }
.titlebar__lights-space { flex:none; width:66px; }
.titlebar__name { font-size:var(--t-sm); font-weight:600; color:var(--text-primary); }
.titlebar__tools { margin-left:auto; display:flex; align-items:center; gap:var(--s-3); justify-content:flex-end; }
.titlebar__meta { font-family:var(--font-mono); font-size:var(--t-2xs); letter-spacing:.04em; color:var(--text-tertiary); }
.theme-btn { width:22px; height:22px; border-radius:var(--r-sm); border:1px solid transparent; background:transparent; color:var(--text-tertiary); font-size:12px; line-height:1; cursor:pointer; display:grid; place-items:center; }
.theme-btn:hover { color:var(--text-primary); border-color:var(--border-default); background:var(--bg-hover); }
.app-body { flex:1; min-height:0; display:flex; }
.side { width: var(--sidebar-w); flex:none; background:var(--bg-surface); border-right:1px solid var(--border-subtle); display:flex; flex-direction:column; padding: var(--s-3) 0; }
.side__brand { display:flex; align-items:center; gap:var(--s-2); padding: var(--s-2) var(--s-4) var(--s-4); }
.side__logo { width:26px;height:26px;border-radius:var(--r-sm);flex:none; }
.side__name { font-size:var(--t-base); font-weight:600; }
.side__ver { font-size:var(--t-2xs); color:var(--text-tertiary); }
.side__label { padding: var(--s-3) var(--s-4) var(--s-2); font-size:var(--t-2xs); letter-spacing:.08em; text-transform:uppercase; color:var(--text-disabled); font-weight:600; display:flex; justify-content:space-between; }
.side__item { display:flex; align-items:center; gap:10px; height:30px; margin:1px var(--s-2); padding:0 var(--s-3); border-radius:var(--r-sm); font-size:var(--t-base); color:var(--text-secondary); text-decoration:none; transition:background var(--dur-fast) var(--ease), color var(--dur-fast) var(--ease); }
.side__item:hover { background:var(--bg-hover); color:var(--text-primary); }
.side__item.is-on { background:var(--accent-weak); color:var(--text-primary); }
.side__idx { width:18px; font-family:var(--font-mono); font-size:var(--t-2xs); color:var(--text-tertiary); }
.side__item.is-on .side__idx { color:var(--accent); }
.side__update { border:0; display:flex; align-items:center; margin:0 var(--s-2) var(--s-2); padding:4px var(--s-3); background:transparent; text-align:left; cursor:pointer; font-family:inherit; border-radius:var(--r-sm); }
.side__update:hover { background:var(--bg-hover); }
.side__foot { margin-top:auto; padding:var(--s-3) var(--s-4) 0; border-top:1px solid var(--border-subtle); display:flex; flex-direction:column; gap:4px; }
.side__status { display:flex; align-items:center; gap:7px; font-size:var(--t-sm); color:var(--text-secondary); }
.side__pulse { width:6px; height:6px; border-radius:50%; background:var(--success); box-shadow:0 0 0 3px var(--success-weak); flex:none; }
.side__status-label { color:var(--text-primary); }
.side__status-meta { margin-left:auto; font-size:var(--t-2xs); color:var(--text-tertiary); }
.side__note { font-size:var(--t-2xs); color:var(--text-disabled); padding-left:13px; }
.main { flex:1; min-width:0; min-height:0; overflow:auto; }
</style>
