<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { RouterView, RouterLink, useRoute } from 'vue-router'
import { useAppStore } from './stores/app'
import { useToastStore } from './stores/toast'
import ToastHost from './components/ToastHost.vue'
import ConfirmHost from './components/ConfirmHost.vue'
import { Badge } from '@/components/ui/badge'
import { api } from './lib/api'
import appIcon from '../icons/128x128.png'

const store = useAppStore()
const toast = useToastStore()
const route = useRoute()

// 平台检测：macOS 用自绘标题栏（Overlay 红绿灯），Windows 用系统原生标题栏
const isMac = /Macintosh|Mac OS/i.test(navigator.userAgent)

// 应用版本（动态读取，避免发版时漏改 UI 里的写死版本号）
const appVersion = ref('v0.1.0')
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

let runUnlisten: (() => void) | null = null
onMounted(() => {
  store.bootstrap()
  // 全局部署/回滚结果提示：无论当前在哪个页面都会弹出。
  api.onRunEvent(onRunEvent).then(un => { runUnlisten = un })
  // 启动时检查一次更新（GitHub Releases）
  setTimeout(checkUpdateOnce, 1500)
})

onUnmounted(() => { runUnlisten?.() })

async function openRelease() {
  if (update.value) { try { await api.openUrl(update.value.releaseUrl) } catch { /* 忽略 */ } }
}

const envLabel = (tag?: string) => tag === 'prod' ? '生产环境' : tag === 'preview' ? '预览环境' : '测试环境'

async function onRunEvent(e: { type: string; runId: string; status?: string; message?: string; mode?: string }) {
  if (e.type !== 'result' && e.type !== 'error') return
  // 刷新数据，保证任何页面看到的记录都是最新的。
  store.refreshRuns(); store.refreshReleases(); store.refreshTargets()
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
  if (e.type === 'result' && e.status === 'SUCCESS') {
    toast.push('success', `${verb}成功${env}`, scope, e.runId)
  } else if (e.type === 'error') {
    toast.push('error', `${verb}失败${env}`, e.message || scope, e.runId)
  }
}

const nav = [
  { to: '/projects', label: '项目', icon: '◼' },
  { to: '/servers', label: '服务器', icon: '▦' },
  { to: '/releases', label: '版本管理', icon: '◫' },
  { to: '/settings', label: '设置', icon: '⚙' },
]
</script>

<template>
  <div class="app-shell">
    <header v-if="isMac" class="titlebar" data-tauri-drag-region>
      <!-- 左侧留白给系统红绿灯按钮（位置由 tauri.conf.json 的 trafficLightPosition 决定） -->
      <div class="titlebar__lights-space" data-tauri-drag-region></div>
      <div class="titlebar__name" data-tauri-drag-region>本地部署面板</div>
      <div class="titlebar__tools"><Badge variant="outline">macOS · Apple Silicon</Badge></div>
    </header>
    <div class="app-body">
      <aside class="side">
        <div class="side__brand" data-tauri-drag-region>
          <img :src="appIcon" class="side__logo" alt="本地部署面板" />
          <div>
            <div class="side__name">本地部署面板</div>
            <div class="side__ver">{{ appVersion }} · macOS</div>
          </div>
        </div>
        <div class="side__label"><span>导航</span></div>
        <RouterLink v-for="n in nav" :key="n.to" :to="n.to" class="side__item" :class="{ 'is-on': route.path.startsWith(n.to) }">
          <span style="width:18px;text-align:center;color:var(--text-tertiary)">{{ n.icon }}</span>
          <span>{{ n.label }}</span>
        </RouterLink>
        <div class="side__foot">
          <div class="side__label"><span>状态</span></div>
          <button v-if="update" class="side__item side__update" @click="openRelease" title="点击前往下载">
            <Badge variant="accent" dot>新版本 v{{ update.latestVersion }}</Badge>
          </button>
          <div class="side__item" style="cursor:default">
            <Badge variant="success" dot>本机运行</Badge>
          </div>
        </div>
      </aside>
      <main class="main">
        <RouterView v-if="store.ready || !store.loading" />
        <div v-else class="body"><div class="notice"><span class="notice__icon">…</span><div>正在加载本地数据…</div></div></div>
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
.titlebar__tools { margin-left:auto; display:flex; justify-content:flex-end; }
.app-body { flex:1; min-height:0; display:flex; }
.side { width: var(--sidebar-w); flex:none; background:var(--bg-surface); border-right:1px solid var(--border-subtle); display:flex; flex-direction:column; padding: var(--s-3) 0; }
.side__brand { display:flex; align-items:center; gap:var(--s-2); padding: var(--s-2) var(--s-4) var(--s-4); }
.side__logo { width:26px;height:26px;border-radius:var(--r-sm);flex:none; }
.side__name { font-size:var(--t-base); font-weight:600; }
.side__ver { font-size:var(--t-2xs); color:var(--text-tertiary); }
.side__label { padding: var(--s-3) var(--s-4) var(--s-2); font-size:var(--t-2xs); letter-spacing:.08em; text-transform:uppercase; color:var(--text-disabled); font-weight:600; display:flex; justify-content:space-between; }
.side__item { display:flex; align-items:center; gap:var(--s-3); margin:1px var(--s-2); padding:6px var(--s-3); border-radius:var(--r-sm); font-size:var(--t-base); color:var(--text-secondary); text-decoration:none; }
.side__item:hover { background:var(--bg-hover); color:var(--text-primary); }
.side__item.is-on { background:var(--bg-active); color:var(--text-primary); }
.side__update { border:0; width:calc(100% - var(--s-4)); text-align:left; cursor:pointer; font-family:inherit; }
.side__foot { margin-top:auto; padding-top:var(--s-3); border-top:1px solid var(--border-subtle); }
.main { flex:1; min-width:0; min-height:0; overflow:auto; }
</style>
