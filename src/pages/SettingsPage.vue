<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { useAppStore } from '../stores/app'
import { useConfirmStore } from '../stores/confirm'
import { api } from '../lib/api'
import type { Settings } from '../types'

const store = useAppStore(); const ask = useConfirmStore()
const s = ref<Settings>({ ...store.settings })
const diag = ref('')
const saving = ref(false)
const saveErr = ref('')
const saveOk = ref(false)

onMounted(async () => { s.value = { ...store.settings }; diag.value = await api.getDiagnostics().catch(() => '') })
async function save() {
  saving.value = true; saveErr.value = ''; saveOk.value = false
  try { s.value = await api.saveSettings(s.value); await store.refreshSettings(); saveOk.value = true; setTimeout(()=>saveOk.value=false, 2000) }
  catch(e:any){ saveErr.value = String(e?.message || e) }
  finally { saving.value=false }
}
async function copyDiag() { await navigator.clipboard.writeText(diag.value || await api.getDiagnostics()) }

// ---- 数据管理 ----
const dataInfo = ref<{ appDir: string; dbBytes: number; releasesBytes: number; logsBytes: number; cachesBytes: number } | null>(null)
const clearing = ref(false)
function fmtBytes(n:number){ if(n<1024) return n+' B'; if(n<1048576) return (n/1024).toFixed(1)+' KB'; if(n<1073741824) return (n/1048576).toFixed(1)+' MB'; return (n/1073741824).toFixed(2)+' GB' }
onMounted(() => { api.getDataInfo().then(d => dataInfo.value = d).catch(() => {}) })
async function openDataDir() { if (dataInfo.value) { try { await api.revealPath(dataInfo.value.appDir) } catch(e:any) { saveErr.value = String(e?.message || e) } } }
async function clearAll() {
  if (!await ask.ask({ title: '清除全部本机数据？', message: '将删除：所有项目/服务器/目标配置、部署与运行记录、本地版本包、部署日志、钥匙串中保存的服务器凭据。\n\n此操作不可恢复，请确认不再需要这些数据。', danger: true, confirmText: '清除全部数据' })) return
  if (!await ask.ask({ title: '再次确认', message: '真的要清除全部数据吗？此操作不可恢复。', danger: true, confirmText: '确认清除' })) return
  clearing.value = true; saveErr.value = ''
  try {
    await api.clearAllData()
    await store.bootstrap()
    dataInfo.value = await api.getDataInfo()
    alert('已清除全部本机数据。')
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
    <div class="toolbar"><div class="toolbar__title">设置</div><div class="row row--gap"><span v-if="saveOk" style="color:var(--success);font-size:var(--t-sm)">已保存</span><span v-if="saveErr" style="color:var(--danger);font-size:var(--t-sm)">{{ saveErr }}</span><button class="btn btn--primary btn--sm" @click="save" :disabled="saving">{{ saving?'保存中…':'保存设置' }}</button></div></div>
    <div class="body"><div class="set-grid">
      <div class="set-nav"><button class="is-on">版本与存储</button><button class="is-on">日志</button><button class="is-on">诊断信息</button></div>
      <div style="display:flex;flex-direction:column;gap:var(--s-4);max-width:720px">
        <div class="card"><div class="card__head"><div class="card__title">版本保留</div></div><div class="card__body" style="padding-top:var(--s-2);padding-bottom:var(--s-2)">
          <div class="set-row"><div><div class="set-row__t">每个项目保留版本数</div><div class="set-row__d">超出后按时间删除最旧版本。</div></div><div class="row row--gap"><input v-model.number="s.keepReleases" class="input mono" style="width:72px;text-align:center" type="number" min="1" max="50"><span class="faint">个</span></div></div>
          <div class="set-row"><div><div class="set-row__t">自动清理</div><div class="set-row__d">关闭后仅提示超出，不自动删除。</div></div><label class="check"><input type="checkbox" v-model="s.autoCleanup"><span class="check__box"></span></label></div>
          <div class="set-row"><div><div class="set-row__t">磁盘占用提醒阈值</div><div class="set-row__d">版本库超过此值时提示清理。</div></div><div class="row row--gap"><input v-model.number="s.diskThresholdGb" class="input mono" style="width:72px;text-align:center" type="number" min="1"><span class="faint">GB</span></div></div>
          <div class="set-row"><div><div class="set-row__t">版本库位置</div><div class="set-row__d mono" style="font-size:var(--t-xs)">{{ s.releaseDir }}</div></div></div>
        </div></div>
        <div class="card"><div class="card__head"><div class="card__title">日志</div></div><div class="card__body" style="padding-top:var(--s-2);padding-bottom:var(--s-2)">
          <div class="set-row"><div><div class="set-row__t">部署日志保留天数</div><div class="set-row__d">过期日志文件自动删除，部署记录仍保留。</div></div><div class="row row--gap"><input v-model.number="s.logKeepDays" class="input mono" style="width:72px;text-align:center" type="number" min="1"><span class="faint">天</span></div></div>
        </div></div>
        <div class="card">
          <div class="card__head"><div class="card__title">数据管理</div><button class="btn btn--secondary btn--sm" @click="openDataDir">打开数据目录</button></div>
          <div class="card__body" style="padding-top:var(--s-2);padding-bottom:var(--s-2)">
            <div class="set-row"><div><div class="set-row__t">数据存储位置</div><div class="set-row__d mono" style="font-size:var(--t-xs)">{{ dataInfo?.appDir || '…' }}</div><div class="set-row__d">卸载或重装应用不会影响此目录，只有你在应用内删除数据（或点下方清除）才会删除。</div></div></div>
            <div class="set-row"><div><div class="set-row__t">占用大小</div><div class="set-row__d" v-if="dataInfo">配置数据库 {{ fmtBytes(dataInfo.dbBytes) }} · 本地版本库 {{ fmtBytes(dataInfo.releasesBytes) }} · 部署日志 {{ fmtBytes(dataInfo.logsBytes) }} · 缓存 {{ fmtBytes(dataInfo.cachesBytes) }}</div></div></div>
            <div class="set-row"><div><div class="set-row__t">清除全部本机数据</div><div class="set-row__d">删除所有配置、记录、版本包、日志和保存的服务器凭据，不可恢复。</div></div><button class="btn btn--danger btn--sm" :disabled="clearing" @click="clearAll">{{ clearing ? '清除中…' : '清除全部数据' }}</button></div>
          </div>
        </div>
        <div class="card">
          <div class="card__head"><div class="card__title">检查更新</div><button class="btn btn--secondary btn--sm" @click="checkUpdate" :disabled="updChecking">{{ updChecking ? '检查中…' : '检查更新' }}</button></div>
          <div class="card__body" style="padding-top:var(--s-2);padding-bottom:var(--s-2)">
            <div class="set-row"><div><div class="set-row__t">当前版本</div><div class="set-row__d mono">v{{ upd?.currentVersion || '0.1.0' }}</div></div></div>
            <div class="set-row" v-if="upd">
              <div>
                <template v-if="upd.hasUpdate">
                  <div class="set-row__t" style="color:var(--accent)">发现新版本 v{{ upd.latestVersion }}</div>
                  <div class="row row--gap" style="margin-top:var(--s-2)">
                    <button
                      v-if="upd.assetUrl"
                      class="btn btn--primary btn--sm"
                      :disabled="updState === 'downloading' || updState === 'installing'"
                      @click="updateInPlace"
                    >{{ updState === 'downloading' ? '下载更新包…' : updState === 'installing' ? '安装中，即将重启…' : updState === 'done' ? '已更新' : '应用内更新' }}</button>
                    <button class="btn btn--secondary btn--sm" @click="openRelease">前往下载页</button>
                  </div>
                  <div class="hint" style="margin-top:var(--s-2)">应用内更新会自动下载、替换并重启{{ isMac ? '（macOS 自动清除隔离标记）' : '（Windows 退出后由安装器接管）' }}。</div>
                  <pre v-if="upd.notes" class="cmd-block" style="white-space:pre-wrap;margin-top:var(--s-2);padding:var(--s-3);font-size:var(--t-2xs);max-height:200px;overflow:auto">{{ upd.notes }}</pre>
                </template>
                <div v-else class="set-row__t" style="color:var(--success)">已是最新版本<template v-if="upd.latestVersion">（v{{ upd.latestVersion }}）</template></div>
              </div>
            </div>
          </div>
        </div>
        <div class="card"><div class="card__head"><div class="card__title">诊断信息</div><button class="btn btn--secondary btn--sm" @click="copyDiag">复制</button></div><div class="card__body"><pre class="cmd-block" style="white-space:pre-wrap;margin:0;padding:var(--s-4);font-size:var(--t-xs)">{{ diag }}</pre></div></div>
        <div class="notice notice--accent"><span class="notice__icon">i</span><div>本工具不上传任何项目信息、路径、凭据或日志。全部数据保存在本机。</div></div>
      </div>
    </div></div>
  </div>
</template>

<style scoped>
.toolbar { position:sticky; top:0; z-index:10; display:flex; align-items:center; justify-content:space-between; gap:var(--s-4); height:52px; padding:0 var(--s-7); border-bottom:1px solid var(--border-subtle); background:color-mix(in srgb, var(--bg-base) 88%, transparent); backdrop-filter:blur(10px); }
.toolbar__title { font-size:var(--t-md); font-weight:600; }
.body { padding: var(--s-6) var(--s-7) var(--s-8); }
</style>
