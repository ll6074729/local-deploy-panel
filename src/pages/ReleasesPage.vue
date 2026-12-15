<script setup lang="ts">
import { fmtBytes, fmtTimeShort, envTagMeta } from '@/lib/format'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Button } from '@/components/ui/button'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { useAppStore } from '../stores/app'
import { useConfirmStore } from '../stores/confirm'
import { Checkbox } from '@/components/ui/checkbox'
import PageHeader from '@/components/PageHeader.vue'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { api } from '../lib/api'

const store = useAppStore(); const router = useRouter(); const ask = useConfirmStore()
const projectFilter = ref('__all__'); const targetFilter = ref('__all__'); const envFilter = ref('__all__')
const filtering = computed(() => projectFilter.value !== '__all__' || targetFilter.value !== '__all__' || envFilter.value !== '__all__')
const selected = ref<string[]>([])
const confirmRollback = ref<{ releaseId:string; targetId:string }|null>(null)
const rollbackRelease = computed(() => confirmRollback.value ? store.releaseById[confirmRollback.value.releaseId] : undefined)
const rollbackTarget = computed(() => confirmRollback.value ? store.targetById[confirmRollback.value.targetId] : undefined)
const rollbackCurrent = computed(() => {
  const t = rollbackTarget.value
  return t?.currentReleaseId ? store.releaseById[t.currentReleaseId] : undefined
})

const envLabel = (t?: string) => envTagMeta(t).label
const envOptions = computed(() => {
  const seen: string[] = []
  for (const t of store.targets) {
    const tag = t.envTag
    if (tag && !seen.includes(tag)) seen.push(tag)
  }
  // 固定三个在前，自定义在后
  const presets = ['test', 'preview', 'prod'].filter(p => seen.includes(p))
  return [...presets, ...seen.filter(s => !presets.includes(s))]
})
const rows = computed(() => store.releases.filter(r => {
  const env = store.targetById[r.targetId]?.envTag || ''
  return (projectFilter.value === '__all__' || r.projectId === projectFilter.value) &&
         (targetFilter.value === '__all__' || r.targetId === targetFilter.value) &&
         (envFilter.value === '__all__' || env === envFilter.value)
}))
const totalBytes = computed(() => store.releases.reduce((a,r)=>a+r.sizeBytes,0))
const selectedBytes = computed(() => store.releases.filter(r => selected.value.includes(r.id)).reduce((a,r)=>a+r.sizeBytes,0))
const missing = computed(() => store.releases.filter(r => r.status === 'MISSING'))
const projectCount = computed(() => new Set(store.releases.map(r => r.projectId)).size)
function pName(id:string){ return store.projectById[id]?.name || id }
function tName(id:string){ return store.targetById[id]?.name || id }
function isCurrent(r:any){ return store.targetById[r.targetId]?.currentReleaseId === r.id }
function toggle(r:any) { selected.value = selected.value.includes(r.id) ? selected.value.filter(x => x !== r.id) : [...selected.value, r.id] }
function toggleAll() { selected.value = selected.value.length === rows.value.length ? [] : rows.value.map(r => r.id) }
const isBusy = ref(false)
const refreshing = ref(false)
async function refreshList() { refreshing.value = true; try { await store.refreshReleases() } finally { refreshing.value = false } }
async function cleanupMissing() {
  if (!missing.value.length) return
  if (!await ask.ask({ title: `清理 ${missing.value.length} 个失效版本？`, message: '这些版本的产物已不存在，只删除本地记录，不动远端目录。', danger: false, confirmText: '清理' })) return
  actionErr.value = ''; isBusy.value = true
  try { await api.deleteReleases(missing.value.map(r => r.id)); await store.refreshReleases() }
  catch (e:any) { actionErr.value = String(e?.message || e) }
  finally { isBusy.value = false }
}
async function removeOne(id: string) {
  if (!await ask.ask({ title: '删除这条版本记录？', message: '只删除本地记录，不动远端目录。', danger: true, confirmText: '删除' })) return
  actionErr.value = ''; isBusy.value = true
  try { await api.deleteReleases([id]); selected.value = selected.value.filter(x => x !== id); await store.refreshReleases() }
  catch (e:any) { actionErr.value = String(e?.message || e) }
  finally { isBusy.value = false }
}

const actionErr = ref('')
const actionBusy = ref(false)
async function doRollback() {
  if (!confirmRollback.value) return
  actionErr.value = ''; actionBusy.value = true
  try {
    const run = await api.startRollback(confirmRollback.value.releaseId, confirmRollback.value.targetId)
    confirmRollback.value = null
    await store.refreshRuns(); await store.refreshReleases(); await store.refreshTargets()
    router.push(`/runs/${run.id}`)
  } catch (e:any) { actionErr.value = String(e?.message || e) }
  finally { actionBusy.value = false }
}
async function deleteSelected() {
  if (!selected.value.length) return
  if (!await ask.ask({ title: `删除 ${selected.value.length} 个版本？`, message: '删除后无法回滚到这些版本。', danger: true, confirmText: '删除' })) return
  actionErr.value = ''; actionBusy.value = true
  try {
    await api.deleteReleases(selected.value)
    selected.value = []
    await store.refreshReleases()
  } catch (e:any) { actionErr.value = String(e?.message || e) }
  finally { actionBusy.value = false }
}
</script>

<template>
  <div>
    <div class="body">
      <PageHeader kicker="RELEASES" section="本地版本库" title="版本管理" subtitle="每次成功部署都会把产物存进本地版本库，回滚不重新构建，直接重新上传所选版本包。">
        <template #badge><span class="count-pill">{{ String(store.releases.length).padStart(2, '0') }}</span></template>
        <template #actions>
          <button class="btn btn--ghost btn--sm" :disabled="!missing.length || isBusy" @click="cleanupMissing">清理已失效版本</button>
          <button class="btn btn--outline btn--sm" :disabled="refreshing" @click="refreshList">{{ refreshing ? '刷新中…' : '刷新列表' }}</button>
        </template>
      </PageHeader>
      <Alert v-if="actionErr" variant="destructive" class="mb-4"><AlertDescription>{{ actionErr }}</AlertDescription></Alert>

      <div class="stat-grid">
        <div class="stat-card">
          <div class="stat-card__v"><span class="stat__value">{{ fmtBytes(totalBytes) }}</span></div>
          <div class="stat__label">版本库占用 <span class="faint">/ 阈值 {{ store.settings.diskThresholdGb }} GB</span></div>
        </div>
        <div class="stat-card">
          <div class="stat-card__v"><span class="stat__value">{{ store.releases.length }}</span><span class="stat__unit">个</span></div>
          <div class="stat__label">本地版本 <span class="faint">/ 跨 {{ projectCount }} 个项目</span></div>
        </div>
        <div class="stat-card">
          <div class="stat-card__v"><span class="stat__value">{{ store.settings.keepReleases }}</span><span class="stat__unit">个 / 项目</span></div>
          <div class="stat__label">保留策略 <span class="faint">/ 自动清理{{ store.settings.autoCleanup ? '已开启' : '已关闭' }}</span></div>
        </div>
        <div class="stat-card" :class="{ 'stat-card--danger': missing.length }">
          <div class="stat-card__v"><span class="stat__value">{{ missing.length }}</span><span class="stat__unit">个失效</span></div>
          <div class="stat__label">产物已缺失 <span class="faint">/ 可清理</span></div>
        </div>
      </div>

      <div class="filter-row">
        <div class="filter-row__opts">
          <Select v-model="projectFilter">
            <SelectTrigger class="filter-select"><SelectValue placeholder="全部项目" /></SelectTrigger>
            <SelectContent>
              <SelectItem value="__all__">全部项目</SelectItem>
              <SelectItem v-for="p in store.projects" :key="p.id" :value="p.id">{{ p.name }}</SelectItem>
            </SelectContent>
          </Select>
          <Select v-model="targetFilter">
            <SelectTrigger class="filter-select"><SelectValue placeholder="全部目标" /></SelectTrigger>
            <SelectContent>
              <SelectItem value="__all__">全部目标</SelectItem>
              <SelectItem v-for="t in store.targets" :key="t.id" :value="t.id">{{ t.name }}</SelectItem>
            </SelectContent>
          </Select>
          <Select v-model="envFilter">
            <SelectTrigger class="filter-select"><SelectValue placeholder="全部环境" /></SelectTrigger>
            <SelectContent>
              <SelectItem value="__all__">全部环境</SelectItem>
              <SelectItem v-for="e in envOptions" :key="e" :value="e">{{ envLabel(e) }}</SelectItem>
            </SelectContent>
          </Select>
          <button v-if="filtering" class="btn btn--ghost btn--sm" @click="projectFilter='__all__';targetFilter='__all__';envFilter='__all__'">清除筛选</button>
        </div>
        <span class="filter-row__count mono">{{ rows.length }} / {{ store.releases.length }} 个版本</span>
      </div>

      <div class="list-card">
        <div class="thead">
          <span class="th th--chk"><Checkbox :model-value="rows.length > 0 && selected.length === rows.length" @update:model-value="toggleAll" /></span>
          <span class="th th--ver">版本 / 线上状态</span>
          <span class="th th--proj">项目 · 目标</span>
          <span class="th th--size">大小</span>
          <span class="th th--st">状态</span>
          <span class="th th--time">时间</span>
          <span class="th th--act">操作</span>
        </div>

        <div v-if="!rows.length" class="empty" style="padding:40px 20px">
          <div class="empty__title">暂无版本</div>
          <div class="empty__desc">成功部署后，产物会自动存入本地版本库。</div>
        </div>

        <div v-for="r in rows" :key="r.id" class="tr" :class="{ 'is-current': isCurrent(r) }">
          <span class="td td--chk"><Checkbox :model-value="selected.includes(r.id)" @update:model-value="toggle(r)" /></span>
          <div class="td td--ver">
            <div class="ver-no mono">{{ r.version }}</div>
            <div class="ver-sub">
              <span :class="isCurrent(r) ? 'ver-live' : 'ver-off'">{{ isCurrent(r) ? '当前线上' : '已被替换' }}</span>
              <span class="ver-sub__sep">·</span>
              <span class="ver-dir mono">{{ store.targetById[r.targetId]?.remoteDir || r.artifactPath }}</span>
            </div>
          </div>
          <div class="td td--proj">
            <span class="proj-name">{{ pName(r.projectId) }}</span>
            <span class="proj-sep">›</span>
            <span class="proj-target">{{ tName(r.targetId) }}</span>
            <span class="env-tag mono">{{ envLabel(store.targetById[r.targetId]?.envTag) }}</span>
          </div>
          <span class="td td--size mono">{{ fmtBytes(r.sizeBytes) }}</span>
          <span class="td td--st">
            <span class="status-dot" :class="r.status === 'MISSING' ? 'status-dot--fail' : r.status === 'AVAILABLE' ? 'status-dot--ok' : 'status-dot--off'">{{ r.status === 'MISSING' ? '失效' : r.status === 'AVAILABLE' ? '可用' : '已回滚' }}</span>
          </span>
          <span class="td td--time mono">{{ fmtTimeShort(r.createdAt) }}</span>
          <span class="td td--act">
            <span v-if="isCurrent(r)" class="act-muted">已在线</span>
            <button v-else-if="r.status === 'MISSING'" class="act-link" :disabled="isBusy" @click="removeOne(r.id)">清理记录</button>
            <button v-else-if="r.status !== 'AVAILABLE'" class="act-link" disabled>不可回滚</button>
            <button v-else class="btn btn--soft btn--sm" :disabled="isBusy" @click="confirmRollback={releaseId:r.id,targetId:r.targetId}">回滚到此处</button>
          </span>
        </div>
      </div>

      <div v-if="selected.length" class="selbar">
        <span class="selbar__n mono">{{ selected.length }}</span>
        <span>已选 {{ selected.length }} 个版本</span>
        <span class="selbar__dot">·</span>
        <span>可释放 <b class="mono">{{ fmtBytes(selectedBytes) }}</b></span>
        <span class="grow"></span>
        <button class="btn btn--ghost btn--sm" @click="selected = []">取消选择</button>
        <Button variant="destructive" size='sm' :disabled="isBusy" @click="deleteSelected">删除所选</Button>
      </div>

      <div class="retention">
        <div class="retention__head">
          <span class="rail-label">RETENTION <em>/ 清理规则</em></span>
          <span class="retention__meta">自动清理{{ store.settings.autoCleanup ? '已开启' : '已关闭' }} · 部署成功后执行</span>
        </div>
        <div class="retention__cols">
          <div>
            <div class="retention__t">每个项目保留 {{ store.settings.keepReleases }} 个版本，第 {{ store.settings.keepReleases + 1 }} 个开始删最旧的。</div>
            <div class="retention__d">可在 设置 → 版本与存储 调整</div>
          </div>
          <div>
            <div class="retention__t">产物目录被手动删除时标记为「失效」。</div>
            <div class="retention__d">MISSING 的记录不会参与回滚</div>
          </div>
          <div>
            <div class="retention__t">删除版本只清本地产物，不动远端目录。</div>
            <div class="retention__d">远端清理需手动 ssh 处理</div>
          </div>
        </div>
        <div class="retention__note">手动删除不可撤销，但只影响本地版本库；远端目录线上内容不受影响。</div>
      </div>

      <div class="statusbar">
        <span class="mono">版本库位置 {{ store.settings.releaseDir }}</span>
        <span class="grow"></span>
        <span class="mono">排序：最新在前</span>
      </div>
    </div>

    <Dialog :open="!!confirmRollback" @update:open="(v: boolean) => { if (!v) confirmRollback = null }">
      <DialogContent class="max-w-[560px]">
        <DialogHeader>
          <DialogTitle>回滚版本</DialogTitle>
          <DialogDescription>
            目标 <span class="rb-mono">{{ rollbackRelease ? pName(rollbackRelease.projectId) : '' }} / {{ rollbackTarget?.name || '' }}</span>
            <span class="rb-mono"> {{ rollbackTarget?.remoteDir || '' }}</span>
          </DialogDescription>
        </DialogHeader>
        <div class="rb-flow">
          <div class="rb-node">
            <span class="rb-k">当前线上</span>
            <span class="rb-v rb-mono">{{ rollbackCurrent?.version || '—' }}</span>
          </div>
          <span class="rb-arrow">→</span>
          <div class="rb-node rb-node--to">
            <span class="rb-k">回滚目标</span>
            <span class="rb-v rb-mono">{{ rollbackRelease?.version || '—' }}</span>
          </div>
        </div>
        <p class="rb-desc">将把所选版本重新上传并解压到目标目录，跳过构建。回滚会生成一条新的回滚记录，不覆盖原部署记录；原版本仍保留，可再次回滚回来。</p>
        <div class="rb-warn">回滚会覆盖目标目录中的同名文件；本地版本库与运行记录不受影响。</div>
        <DialogFooter class="rb-foot">
          <span class="rb-foot__hint">回滚不重新构建</span>
          <Button variant="outline" @click="confirmRollback=null" :disabled="actionBusy">取消</Button>
          <Button @click="doRollback" :disabled="actionBusy">{{ actionBusy ? '回滚中…' : '确认回滚' }}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>

<style scoped>
.body { padding: 26px var(--s-9) 22px; display:flex; flex-direction:column; min-height:100%; }
.grow { flex:1; }
.stat-grid { margin-bottom:16px; }
.stat-card__v { display:flex; align-items:baseline; gap:6px; }
.stat__unit { font-size:var(--t-xs); color:var(--text-tertiary); }
.stat__label { margin-top:3px; font-size:var(--t-2xs); color:var(--text-tertiary); }
.filter-row { display:flex; align-items:center; justify-content:space-between; gap:16px; margin-bottom:10px; }
.filter-row__opts { display:flex; align-items:center; gap:8px; }
.filter-select { height:30px; min-width:118px; font-size:var(--t-xs); background:var(--bg-surface); }
.filter-row__count { font-size:var(--t-2xs); color:var(--text-tertiary); }
.list-card { background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); overflow:hidden; }
.thead { display:flex; align-items:center; gap:12px; padding:8px 20px; border-bottom:1px solid var(--border-subtle); font-family:var(--font-mono); font-size:10px; color:var(--text-tertiary); letter-spacing:.06em; }
.th--chk { width:18px; flex:none; display:flex; align-items:center; }
.th--ver { flex:1; min-width:0; }
.th--proj { width:240px; }
.th--size { width:86px; text-align:right; }
.th--st { width:92px; }
.th--time { width:112px; }
.th--act { width:120px; text-align:right; }
.tr { position:relative; display:flex; align-items:center; gap:12px; padding:14px 20px; border-bottom:1px solid var(--border-subtle); transition:background var(--dur-fast) var(--ease); }
.tr:last-child { border-bottom:none; }
.tr:hover { background:var(--bg-inset); }
.tr.is-current::before { content:""; position:absolute; left:0; top:0; bottom:0; width:2px; background:var(--accent); }
.td { font-size:var(--t-xs); color:var(--text-secondary); }
.td--chk { width:18px; flex:none; display:flex; align-items:center; }
.td--ver { flex:1; min-width:0; }
.ver-no { font-size:var(--t-sm); color:var(--text-primary); letter-spacing:-.01em; }
.ver-sub { display:flex; align-items:center; gap:6px; margin-top:4px; min-width:0; font-size:var(--t-2xs); }
.ver-live { color:var(--accent); }
.ver-off { color:var(--text-tertiary); }
.ver-sub__sep { color:var(--text-disabled); }
.ver-dir { color:var(--text-tertiary); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.td--proj { width:240px; display:flex; align-items:center; gap:5px; min-width:0; }
.proj-name { color:var(--text-primary); white-space:nowrap; }
.proj-sep { color:var(--text-disabled); }
.proj-target { color:var(--text-secondary); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.env-tag { margin-left:2px; padding:1px 4px; border-radius:3px; background:var(--bg-inset); font-size:9.5px; color:var(--text-tertiary); flex:none; }
.td--size { width:86px; text-align:right; font-size:var(--t-2xs); color:var(--text-secondary); }
.td--st { width:92px; }
.td--time { width:112px; font-size:var(--t-2xs); color:var(--text-tertiary); }
.td--act { width:120px; display:flex; justify-content:flex-end; }
.act-muted { font-size:var(--t-2xs); color:var(--text-disabled); }
.act-link { border:0; background:transparent; padding:0; font-family:inherit; font-size:var(--t-xs); color:var(--text-tertiary); cursor:pointer; }
.act-link:hover { color:var(--danger); }
.selbar { display:flex; align-items:center; gap:8px; margin-top:12px; padding:10px 16px; border:1px solid var(--accent-border); border-radius:var(--r-md); background:var(--accent-weak); font-size:var(--t-xs); color:var(--text-secondary); }
.selbar__n { display:inline-flex; align-items:center; justify-content:center; width:22px; height:22px; border-radius:4px; background:var(--bg-surface); border:1px solid var(--accent-border); color:var(--accent); font-size:var(--t-2xs); }
.selbar__dot { color:var(--text-disabled); }
.retention { margin-top:16px; padding:16px 20px; background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); }
.retention__head { display:flex; align-items:center; justify-content:space-between; }
.rail-label { font-family:var(--font-mono); font-size:10px; letter-spacing:.06em; color:var(--text-secondary); }
.rail-label em { font-style:normal; color:var(--text-tertiary); }
.retention__meta { font-size:var(--t-2xs); color:var(--text-tertiary); }
.retention__cols { display:grid; grid-template-columns:1.1fr 1fr 1fr; gap:24px; margin-top:16px; }
.retention__t { font-size:var(--t-xs); line-height:1.55; color:var(--text-secondary); }
.retention__d { margin-top:4px; font-size:var(--t-2xs); color:var(--text-tertiary); }
.retention__note { margin-top:14px; padding-top:12px; border-top:1px solid var(--border-subtle); font-size:var(--t-2xs); color:var(--text-disabled); }
.statusbar { display:flex; align-items:center; gap:var(--s-2); margin-top:auto; padding-top:20px; font-size:var(--t-2xs); color:var(--text-disabled); }

/* 回滚确认弹窗 */
.rb-mono { font-family:var(--font-mono); font-size:10.5px; color:var(--text-tertiary); }
.rb-flow { display:flex; align-items:stretch; gap:10px; }
.rb-node { flex:1; display:flex; flex-direction:column; gap:5px; padding:12px 14px; border:1px solid var(--border-subtle); border-radius:var(--r-sm); background:var(--bg-inset); }
.rb-node--to { border-color:var(--accent-border); background:color-mix(in srgb, var(--accent) 5%, var(--bg-surface)); }
.rb-k { font-size:10px; color:var(--text-tertiary); }
.rb-v { font-size:var(--t-sm); color:var(--text-primary); }
.rb-node--to .rb-v { color:var(--accent); }
.rb-arrow { display:flex; align-items:center; color:var(--accent); font-size:16px; }
.rb-desc { margin:0; font-size:var(--t-xs); line-height:1.65; color:var(--text-secondary); }
.rb-warn { padding:10px 13px; border:1px solid var(--warning-border); border-radius:var(--r-sm); background:var(--warning-weak); font-size:10.5px; line-height:1.6; color:var(--warning); }
.rb-foot { display:flex; align-items:center; gap:10px; }
.rb-foot__hint { margin-right:auto; font-size:10.5px; color:var(--text-tertiary); }
</style>
