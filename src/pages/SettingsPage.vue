<script setup lang="ts">
import PageHeader from '@/components/PageHeader.vue'
import { fmtBytes, platformLabel } from '@/lib/format'
import { Switch } from '@/components/ui/switch'
import { Input } from '@/components/ui/input'
import { Button } from '@/components/ui/button'
import { ref, onMounted, computed } from 'vue'
import { useAppStore } from '../stores/app'
import { useConfirmStore } from '../stores/confirm'
import { useToastStore } from '../stores/toast'
import { api } from '../lib/api'
import type { Settings } from '../types'

const store = useAppStore(); const ask = useConfirmStore(); const toast = useToastStore()

const sections = [
  { id: 'sec-storage', label: '版本与存储' },
  { id: 'sec-logs', label: '日志' },
  { id: 'sec-update', label: '更新' },
  { id: 'sec-data', label: '诊断与数据' },
]
const activeSection = ref('sec-storage')
function jump(id: string) {
  activeSection.value = id
  document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}
const s = ref<Settings>({ ...store.settings })
const diag = ref('')
const saving = ref(false)
const saveErr = ref('')
const saveOk = ref(false)
// 平台文案来自后端（真实 OS / ARCH），不再写死 macOS · Apple Silicon
const platformText = computed(() => platformLabel(store.platform?.os, store.platform?.arch))

onMounted(async () => { s.value = { ...store.settings }; diag.value = await api.getDiagnostics().catch(() => ''); await store.refreshPlatform() })
async function save() {
  saving.value = true; saveErr.value = ''; saveOk.value = false
  try { s.value = await api.saveSettings(s.value); await store.refreshSettings(); saveOk.value = true; setTimeout(()=>saveOk.value=false, 2000) }
  catch(e:any){ saveErr.value = String(e?.message || e) }
  finally { saving.value=false }
}
function resetDefaults() {
  s.value = {
    ...s.value,
    keepReleases: 3,
    logKeepDays: 30,
    diskThresholdGb: 20,
    autoCleanup: true,
  }
  saveOk.value = false
}
async function copyDiag() { await navigator.clipboard.writeText(diag.value || await api.getDiagnostics()) }

// ---- 数据管理 ----
const dataInfo = ref<{ appDir: string; dbBytes: number; releasesBytes: number; logsBytes: number; cachesBytes: number } | null>(null)
const clearing = ref(false)
onMounted(() => { api.getDataInfo().then(d => dataInfo.value = d).catch(() => {}) })
async function openDataDir() { if (dataInfo.value) { try { await api.revealPath(dataInfo.value.appDir) } catch(e:any) { saveErr.value = String(e?.message || e) } } }
async function clearAll() {
  if (!await ask.ask({
    title: '清除全部本机数据？',
    message: '将删除：所有项目/服务器/目标配置、部署与运行记录、本地版本包、部署日志、钥匙串中保存的服务器凭据。\n\n此操作不可恢复，请确认不再需要这些数据。',
    danger: true,
    confirmText: '清除全部数据',
    doubleConfirm: true,
    doubleConfirmMessage: '再次确认：所有配置、记录、版本包、日志与本机保存的凭据都会被永久删除，无法恢复。',
    doubleConfirmText: '确认清除',
    subject: '数据清除',
  })) return
  clearing.value = true; saveErr.value = ''
  try {
    await api.clearAllData()
    await store.bootstrap()
    // 清完重新拉占用信息，避免页面仍显示旧体积
    dataInfo.value = await api.getDataInfo()
    toast.push('success', '已清除全部本机数据')
  } catch (e:any) { saveErr.value = String(e?.message || e) }
  finally { clearing.value = false }
}

// ---- 检查更新（GitHub Releases） ----
const upd = ref<{ currentVersion: string; latestVersion?: string; hasUpdate: boolean; releaseUrl: string; notes?: string; assetUrl?: string; assetName?: string } | null>(null)
const updChecking = ref(false)
const updState = ref<'idle' | 'downloading' | 'installing' | 'done'>('idle')
const isMac = /Macintosh|Mac OS/i.test(navigator.userAgent)
async function checkUpdate() {
  updChecking.value = true; saveErr.value = ''
  try {
    upd.value = await api.checkUpdate()
    if (upd.value.notes) upd.value.notes = upd.value.notes.slice(0, 500)
  } catch (e:any) { saveErr.value = `检查更新失败：${String(e?.message || e)}` }
  finally { updChecking.value = false }
}
async function openRelease() { if (upd.value) { try { await api.openUrl(upd.value.releaseUrl) } catch(e:any) { saveErr.value = String(e?.message || e) } } }

// 应用内更新：下载并替换（macOS 重启生效；Windows 退出后由安装器接管）
async function updateInPlace() {
  if (!upd.value?.assetUrl || !upd.value.assetName) return
  saveErr.value = ''
  updState.value = 'downloading'
  try {
    await api.installUpdate(upd.value.assetUrl, upd.value.assetName)
    updState.value = 'installing'
    // macOS：替换完成后立即重启；Windows：安装器已启动、应用即将退出
    if (/Macintosh|Mac OS/i.test(navigator.userAgent)) {
      window.setTimeout(() => { updState.value = 'done'; api.restartApp().catch(() => {}) }, 800)
    } else {
      updState.value = 'done'
    }
  } catch (e:any) {
    updState.value = 'idle'
    saveErr.value = `应用内更新失败：${String(e?.message || e)}`
  }
}
onMounted(async () => { api.checkUpdate().then(i => upd.value = i).catch(() => {}) })
</script>

<template>
  <div>
    <div class="body">
      <PageHeader kicker="SETTINGS" section="本机偏好" title="设置" subtitle="设置只影响本机。部署行为、凭据与日志都留在你的机器上，工具不上传任何数据。">
        <template #actions>
          <span v-if="saveOk" class="saved-pill"><span class="saved-pill__tick">✓</span>已保存</span>
          <span v-if="saveErr" class="saved-err">{{ saveErr }}</span>
          <button class="btn btn--ghost btn--sm" @click="resetDefaults">恢复默认</button>
          <Button size='sm' @click="save" :disabled="saving">{{ saving?'保存中…':'保存设置' }}</Button>
        </template>
      </PageHeader>

      <div class="set-grid">
        <aside class="set-nav">
          <div class="set-nav__label mono">目录</div>
          <button v-for="(n, i) in sections" :key="n.id" :class="{ 'is-on': activeSection === n.id }" @click="jump(n.id)">
            <span class="set-nav__idx mono">{{ String(i + 1).padStart(2, '0') }}</span>{{ n.label }}
          </button>
          <div class="set-nav__note">保存后写入本机数据库（ldp.db），不上传</div>
        </aside>

        <div class="set-main">
          <section class="set-sec" id="sec-storage">
            <div class="set-sec__head">
              <span class="set-sec__n">01</span><span class="set-sec__t">版本与存储</span><span class="sec-head__line"></span>
            </div>
            <div class="set-card">
              <div class="set-row">
                <div class="set-row__main"><div class="set-row__t">每个项目保留版本数</div><div class="set-row__d">超出后按时间删除最旧的一个</div></div>
                <div class="set-row__ctl"><span class="set-unit"><Input class="mono" v-model.number="s.keepReleases" type="number" min="1" max="50" /><span>个</span></span></div>
              </div>
              <div class="set-row">
                <div class="set-row__main"><div class="set-row__t">自动清理</div><div class="set-row__d">关闭后只提示不删除，版本库会一直增长</div></div>
                <div class="set-row__ctl"><Switch v-model="s.autoCleanup" /></div>
              </div>
              <div class="set-row">
                <div class="set-row__main"><div class="set-row__t">磁盘占用提醒阈值</div><div class="set-row__d">超过后在侧栏状态处提醒，不阻断部署</div></div>
                <div class="set-row__ctl"><span class="set-unit"><Input class="mono" v-model.number="s.diskThresholdGb" type="number" min="1" /><span>GB</span></span></div>
              </div>
            </div>
          </section>

          <section class="set-sec" id="sec-logs">
            <div class="set-sec__head">
              <span class="set-sec__n">02</span><span class="set-sec__t">日志</span><span class="sec-head__line"></span>
            </div>
            <div class="set-card">
              <div class="set-row">
                <div class="set-row__main"><div class="set-row__t">部署日志保留天数</div><div class="set-row__d">按天清理 logs，不进版本库</div></div>
                <div class="set-row__ctl"><span class="set-unit"><Input class="mono" v-model.number="s.logKeepDays" type="number" min="1" /><span>天</span></span></div>
              </div>
              <div class="set-row">
                <div class="set-row__main"><div class="set-row__t">日志自动滚动</div><div class="set-row__d">关闭后停在当前位置，避免打断排查</div></div>
                <div class="set-row__ctl"><Switch :model-value="true" disabled /></div>
              </div>
            </div>
          </section>

          <section class="set-sec" id="sec-update">
            <div class="set-sec__head">
              <span class="set-sec__n">03</span><span class="set-sec__t">更新</span><span class="sec-head__line"></span>
            </div>
            <div class="set-card">
              <div class="set-row">
                <div class="set-row__main">
                  <div class="set-row__t">当前版本</div>
                  <div class="set-row__d mono">v{{ upd?.currentVersion || '0.1.0' }}<template v-if="platformText"> · {{ platformText }}</template></div>
                </div>
                <div class="set-row__ctl"><button class="btn btn--outline btn--sm" :disabled="updChecking" @click="checkUpdate">{{ updChecking ? '检查中…' : '检查更新' }}</button></div>
              </div>
              <div class="set-row" v-if="upd">
                <div class="set-row__main" style="flex:1">
                  <template v-if="upd.hasUpdate">
                    <div class="set-row__t" style="color:var(--accent)">发现新版本 v{{ upd.latestVersion }}</div>
                    <div class="set-row__d">可应用内更新，或前往下载页手动安装</div>
                    <div class="row row--gap" style="margin-top:10px">
                      <Button size='sm' v-if="upd.assetUrl" :disabled="updState === 'downloading' || updState === 'installing'" @click="updateInPlace">{{ updState === 'downloading' ? '下载更新包…' : updState === 'installing' ? '安装中，即将重启…' : updState === 'done' ? '已更新' : '应用内更新' }}</Button>
                      <Button variant="secondary" size='sm' @click="openRelease">前往下载页</Button>
                    </div>
                    <div class="hint" style="margin-top:8px">应用内更新会自动下载、替换并重启{{ isMac ? '（macOS 自动清除隔离标记）' : '（Windows 退出后由安装器接管）' }}。</div>
                    <pre v-if="upd.notes" class="cmd-block" style="white-space:pre-wrap;margin-top:8px;padding:10px;font-size:var(--t-2xs);max-height:200px;overflow:auto">{{ upd.notes }}</pre>
                  </template>
                  <template v-else>
                    <div class="set-row__t" style="display:flex;align-items:center;gap:7px;color:var(--success)"><span class="status-dot status-dot--ok"></span>已是最新版本</div>
                    <div class="set-row__d">上次检查 · 刚刚</div>
                  </template>
                </div>
              </div>
            </div>
          </section>

          <section class="set-sec" id="sec-data">
            <div class="set-sec__head">
              <span class="set-sec__n">04</span><span class="set-sec__t">诊断与数据</span><span class="sec-head__line"></span>
            </div>
            <div class="set-card">
              <div class="set-row">
                <div class="set-row__main"><div class="set-row__t">数据存储位置</div><div class="set-row__d mono">{{ dataInfo?.appDir || store.platform?.appDir || '…' }}</div></div>
                <div class="set-row__ctl"><button class="btn btn--outline btn--sm" @click="openDataDir">在文件管理器中打开</button></div>
              </div>
              <div class="set-row">
                <div class="set-row__main"><div class="set-row__t">占用</div></div>
                <div class="set-row__ctl set-usage" v-if="dataInfo">
                  <span>配置 <b class="mono">{{ fmtBytes(dataInfo.dbBytes) }}</b></span>
                  <span class="faint">·</span>
                  <span>版本库 <b class="mono">{{ fmtBytes(dataInfo.releasesBytes) }}</b></span>
                  <span class="faint">·</span>
                  <span>日志 <b class="mono">{{ fmtBytes(dataInfo.logsBytes) }}</b></span>
                  <span class="set-usage__total">合计 <b class="mono">{{ fmtBytes(dataInfo.dbBytes + dataInfo.releasesBytes + dataInfo.logsBytes + dataInfo.cachesBytes) }}</b></span>
                </div>
              </div>
              <div class="set-row">
                <div class="set-row__main"><div class="set-row__t">复制诊断信息</div><div class="set-row__d">版本、系统、路径与最近一次部署摘要，不含任何凭据</div></div>
                <div class="set-row__ctl"><button class="btn btn--soft btn--sm" @click="copyDiag">复制</button></div>
              </div>
              <div class="set-row">
                <div class="set-row__main"><div class="set-row__t">清除全部本机数据</div><div class="set-row__d">删除所有配置、记录、版本包、日志和保存的服务器凭据，不可恢复</div></div>
                <div class="set-row__ctl"><Button variant="destructive" size='sm' :disabled="clearing" @click="clearAll">{{ clearing ? '清除中…' : '清除全部数据' }}</Button></div>
              </div>
            </div>
          </section>

          <div class="set-foot">
            <span>本工具不上传任何项目信息、路径、凭据或日志 · 全部数据保存在本机</span>
            <span class="mono">ldp.db</span>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.body { padding: 26px var(--s-9) 22px; display:flex; flex-direction:column; min-height:100%; }
.set-grid { align-items:start; }
.set-main { display:flex; flex-direction:column; gap:28px; max-width:820px; }
.set-nav__label { padding:0 8px 10px; font-size:10px; letter-spacing:.08em; color:var(--text-disabled); text-transform:uppercase; }
.set-nav__note { padding:16px 8px 0; font-size:var(--t-2xs); line-height:1.5; color:var(--text-disabled); }
.set-unit { display:flex; align-items:center; gap:7px; }
.set-unit .input { width:72px; height:32px; text-align:center; }
.set-unit input::-webkit-outer-spin-button,
.set-unit input::-webkit-inner-spin-button { -webkit-appearance:none; margin:0; }
.set-unit input[type=number] { -moz-appearance:textfield; appearance:textfield; }
.set-unit span { font-size:var(--t-xs); color:var(--text-tertiary); }
.set-usage { gap:10px; font-size:var(--t-xs); color:var(--text-tertiary); }
.set-usage b { font-weight:500; color:var(--text-secondary); }
.set-usage__total { margin-left:8px; color:var(--text-secondary); }
.saved-pill { display:inline-flex; align-items:center; gap:5px; height:22px; padding:0 9px; border:1px solid var(--success-border); border-radius:5px; background:var(--success-weak); font-size:var(--t-xs); color:var(--success); }
.saved-pill__tick { font-size:10px; }
.saved-err { font-size:var(--t-xs); color:var(--danger); }
.set-foot { display:flex; align-items:center; justify-content:space-between; gap:var(--s-4); margin-top:auto; padding-top:20px; font-size:var(--t-2xs); color:var(--text-disabled); }
</style>
