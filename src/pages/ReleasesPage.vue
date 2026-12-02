<script setup lang="ts">
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Button } from '@/components/ui/button'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { useAppStore } from '../stores/app'
import { useConfirmStore } from '../stores/confirm'
import { Checkbox } from '@/components/ui/checkbox'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { api } from '../lib/api'

const store = useAppStore(); const router = useRouter(); const ask = useConfirmStore()
const projectFilter = ref(''); const targetFilter = ref(''); const envFilter = ref('')
const selected = ref<string[]>([])
const confirmRollback = ref<{ releaseId:string; targetId:string }|null>(null)

const envLabel = (t?: string) => !t ? '测试' : t === 'prod' ? '生产' : t === 'preview' ? '预览' : t === 'test' ? '测试' : t
const envVariant = (t?: string) => t === 'prod' ? 'warning' : t === 'preview' ? 'info' : t === 'test' ? 'success' : 'secondary'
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
  return (!projectFilter.value || r.projectId === projectFilter.value) &&
         (!targetFilter.value || r.targetId === targetFilter.value) &&
         (!envFilter.value || env === envFilter.value)
}))
const totalBytes = computed(() => store.releases.reduce((a,r)=>a+r.sizeBytes,0))
function fmtBytes(n:number){ if(n<1024) return n+' B'; if(n<1048576) return (n/1024).toFixed(1)+' KB'; if(n<1073741824) return (n/1048576).toFixed(1)+' MB'; return (n/1073741824).toFixed(2)+' GB' }
function fmtTime(ts:number){ const d=new Date(ts); const pad=(x:number)=>String(x).padStart(2,'0'); return `${d.getMonth()+1}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}` }
function pName(id:string){ return store.projectById[id]?.name || id }
function tName(id:string){ return store.targetById[id]?.name || id }
function isCurrent(r:any){ return store.targetById[r.targetId]?.currentReleaseId === r.id }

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
    <div class="toolbar">
      <div class="toolbar__title">版本管理 <Badge>{{ store.releases.length }}</Badge></div>
      <div class="row row--gap">
        <Button variant="destructive" size='sm' :disabled="actionBusy || !selected.length" @click="deleteSelected">删除所选</Button>
      </div>
    </div>
    <div class="body">
      <Alert v-if="actionErr" variant="destructive" class="mb-4"><AlertDescription>{{ actionErr }}</AlertDescription></Alert>
      <div class="stat-grid">
        <div class="stat-card"><div class="stat__label">版本库占用</div><div class="stat-card__v"><span class="stat__value">{{ fmtBytes(totalBytes) }}</span></div></div>
        <div class="stat-card"><div class="stat__label">本地版本数</div><div class="stat-card__v"><span class="stat__value">{{ store.releases.length }}</span><span class="stat__unit">个</span></div></div>
        <div class="stat-card"><div class="stat__label">保留策略</div><div class="stat-card__v"><span class="stat__value">{{ store.settings.keepReleases }}</span><span class="stat__unit">个 / 项目</span></div></div>
      </div>

      <div class="card mt-4">
        <div class="card__head">
          <div class="card__title">全部版本</div>
          <div class="row row--gap">
            <Select v-model="projectFilter">
  <SelectTrigger class="w-full" style="width:140px;height:28px;font-size:var(--t-sm)"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="">全部项目</SelectItem>
      <SelectItem v-for="p in store.projects" :key="p.id" :value="p.id">{{ p.name }}</SelectItem>
  </SelectContent>
</Select>
            <Select v-model="targetFilter">
  <SelectTrigger class="w-full" style="width:160px;height:28px;font-size:var(--t-sm)"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="">全部目标</SelectItem>
      <SelectItem v-for="t in store.targets" :key="t.id" :value="t.id">{{ t.name }}</SelectItem>
  </SelectContent>
</Select>
            <Select v-model="envFilter">
  <SelectTrigger class="w-full" style="width:110px;height:28px;font-size:var(--t-sm)"><SelectValue placeholder="" /></SelectTrigger>
  <SelectContent>
      <SelectItem value="">全部环境</SelectItem>
      <SelectItem v-for="e in envOptions" :key="e" :value="e">{{ envLabel(e) }}</SelectItem>
  </SelectContent>
</Select>
            <Button variant="ghost" size='sm' v-if="projectFilter || targetFilter || envFilter" @click="projectFilter='';targetFilter='';envFilter=''">清除筛选</Button>
          </div>
        </div>
        <div style="overflow:auto">
          <Table>
            <TableHeader><TableRow><TableHead style="width:36px"></TableHead><TableHead>版本 · 线上状态</TableHead><TableHead>项目 / 目标</TableHead><TableHead class="col-r">大小</TableHead><TableHead>状态</TableHead><TableHead class="col-r">时间</TableHead><TableHead style="width:160px"></TableHead></TableRow></TableHeader>
            <TableBody>
              <TableRow v-for="r in rows" :key="r.id">
                <TableCell><Checkbox :model-value="selected.includes(r.id)" @update:model-value="selected.includes(r.id) ? selected = selected.filter(x => x !== r.id) : selected.push(r.id)" /></TableCell>
                <TableCell class="cell-strong">
                  <div class="mono" style="font-size:var(--t-sm)">{{ r.version }}</div>
                  <div class="ver-live" :class="isCurrent(r)?'':'ver-live--off'" style="margin-top:3px">{{ isCurrent(r)?'当前线上':'已被替换' }}</div>
                </TableCell>
                <TableCell>
                  <div>{{ pName(r.projectId) }} <span class="faint">/</span> {{ tName(r.targetId) }} <Badge :variant="envVariant(store.targetById[r.targetId]?.envTag)" style="margin-left:4px">{{ envLabel(store.targetById[r.targetId]?.envTag) }}</Badge></div>
                  <div class="mono ver-path" :title="r.artifactPath">{{ r.artifactPath }}</div>
                </TableCell>
                <TableCell class="col-r mono num" style="font-size:var(--t-sm)">{{ fmtBytes(r.sizeBytes) }}</TableCell>
                <TableCell><Badge :variant="r.status==='AVAILABLE' ? 'success' : r.status==='MISSING' ? 'destructive' : 'secondary'">{{ r.status }}</Badge> <Badge :variant="(r.location||'local')==='remote' ? 'info' : 'secondary'">{{ (r.location||'local')==='remote'?'线上':'本地' }}</Badge></TableCell>
                <TableCell class="col-r mono num" style="font-size:var(--t-sm)">{{ fmtTime(r.createdAt) }}</TableCell>
                <TableCell class="col-r">
                  <Button variant="ghost" size='sm' :disabled="isCurrent(r) || r.status!=='AVAILABLE'" @click="confirmRollback={releaseId:r.id,targetId:r.targetId}">{{ isCurrent(r)?'已在线':'回滚到此处' }}</Button>
                </TableCell>
              </TableRow>
              <TableRow v-if="!rows.length"><TableCell colspan="7"><div class="empty" style="padding:var(--s-6)"><div class="empty__title">暂无版本</div><div class="empty__desc">成功部署后，产物会自动存入本地版本库。</div></div></TableCell></TableRow>
            </TableBody>
          </Table>
        </div>
      </div>
    </div>

    <Dialog :open="!!confirmRollback" @update:open="(v: boolean) => { if (!v) confirmRollback = null }">
      <DialogContent class="max-w-[540px]">
        <DialogHeader>
          <DialogTitle>回滚版本 <span class="optag optag--rollback">回滚</span></DialogTitle>
          <DialogDescription>将把目标切回所选版本，跳过构建。回滚会生成一条新的回滚记录，不覆盖原部署记录；原版本仍保留，可再次回滚回来。</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" @click="confirmRollback=null" :disabled="actionBusy">取消</Button>
          <Button @click="doRollback" :disabled="actionBusy">{{ actionBusy ? '回滚中…' : '确认回滚' }}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>

<style scoped>
.toolbar { position:sticky; top:0; z-index:10; display:flex; align-items:center; justify-content:space-between; gap:var(--s-4); height:52px; padding:0 var(--s-7); border-bottom:1px solid var(--border-subtle); background:color-mix(in srgb, var(--bg-base) 88%, transparent); backdrop-filter:blur(10px); }
.toolbar__title { font-size:var(--t-md); font-weight:600; display:flex; align-items:center; gap:var(--s-3); }
.body { padding: var(--s-6) var(--s-7) var(--s-8); }
.stat-grid { display:grid; grid-template-columns:repeat(3,1fr); gap:var(--s-4); }
.ver-path { font-size:var(--t-2xs); color:var(--text-tertiary); margin-top:3px; max-width:260px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
</style>
