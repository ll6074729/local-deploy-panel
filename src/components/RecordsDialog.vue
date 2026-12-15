<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Skeleton } from '@/components/ui/skeleton'
import { fmtBytes, fmtTime, envTagMeta, runStatusMeta, runTypeLabel } from '../lib/format'
import type { DeployRun, Release, Target } from '../types'
import { useAppStore } from '../stores/app'

const props = defineProps<{
  open: boolean
  target: Target | null
  runs: DeployRun[]
  releases: Release[]
  loading?: boolean
  err?: string
}>()

const emit = defineEmits<{
  (e: 'update:open', v: boolean): void
  (e: 'goRun', runId: string): void
  (e: 'removeRunLog', runId: string): void
  (e: 'removeRun', runId: string): void
  (e: 'rollback', rel: Release): void
  (e: 'reveal', rel: Release): void
}>()

const store = useAppStore()
const tab = ref<'runs' | 'files'>('runs')
watch(() => props.open, (v) => { if (v) tab.value = 'runs' })

const rows = computed(() => tab.value === 'runs' ? props.runs : props.releases)
const envMeta = computed(() => envTagMeta(props.target?.envTag))

function runVariant(r: DeployRun) {
  return runStatusMeta(r.status, r.type === 'rollback').variant
}
function statusText(r: DeployRun) {
  return runStatusMeta(r.status, r.type === 'rollback').t
}
function currentOf(targetId: string) {
  return store.targetById[targetId]?.currentReleaseId
}
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="max-w-[760px] max-h-[80vh] flex flex-col gap-2 p-5">
      <DialogHeader>
        <DialogTitle class="flex items-center justify-between">
          <span>记录 · {{ target?.name }} <Badge :variant="envMeta.variant">{{ envMeta.label }}</Badge></span>
          <span class="row row--gap">
            <Button :variant="tab==='runs' ? 'default' : 'secondary'" size='sm' @click="tab='runs'">部署记录 {{ runs.length }}</Button>
            <Button :variant="tab==='files' ? 'default' : 'secondary'" size='sm' @click="tab='files'">本地版本包 {{ releases.length }}</Button>
          </span>
        </DialogTitle>
        <DialogDescription><span class="mono">{{ target?.remoteDir }}</span></DialogDescription>
      </DialogHeader>
      <div style="overflow:auto;padding-bottom:var(--s-5)">
        <Alert v-if="err" variant="destructive"><AlertDescription>{{ err }}</AlertDescription></Alert>
        <div v-if="loading" style="padding:var(--s-4);display:flex;flex-direction:column;gap:var(--s-2)">
          <Skeleton class="h-4 w-1/3" /><Skeleton class="h-3 w-2/3" /><Skeleton class="h-3 w-1/2" />
        </div>
        <div v-else-if="!rows.length" class="empty" style="padding:var(--s-6)">
          <div class="empty__title">{{ tab==='runs' ? '还没有部署记录' : '还没有本地版本包' }}</div>
          <div class="empty__desc">{{ tab==='runs' ? '首次部署后会在这里看到每次部署/回滚的记录。' : '部署成功后，打包文件会按 日期/项目/环境 存入本地。' }}</div>
        </div>

        <Table v-else-if="tab==='runs'">
          <TableHeader><TableRow><TableHead>时间</TableHead><TableHead>类型</TableHead><TableHead>状态</TableHead><TableHead>版本</TableHead><TableHead>说明</TableHead><TableHead></TableHead></TableRow></TableHeader>
          <TableBody>
            <TableRow v-for="r in runs" :key="r.id">
              <TableCell class="mono" style="font-size:var(--t-sm)">{{ fmtTime(r.startedAt) }}</TableCell>
              <TableCell><Badge :variant="r.type==='rollback' ? 'warning' : 'secondary'">{{ runTypeLabel(r.type) }}</Badge></TableCell>
              <TableCell><Badge :variant="runVariant(r)">{{ statusText(r) }}</Badge></TableCell>
              <TableCell class="mono" style="font-size:var(--t-sm)">{{ store.releaseById[r.toReleaseId || r.releaseId || '']?.version || '-' }}</TableCell>
              <TableCell style="max-width:200px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap" :title="r.errorMessage || ''">{{ r.errorMessage || (r.steps?.done?.status==='success' ? '部署完成' : '-') }}</TableCell>
              <TableCell class="col-r" style="white-space:nowrap">
                <Button variant="ghost" size='sm' @click="emit('goRun', r.id)">查看</Button>
                <Button variant="ghost" size='sm' @click="emit('removeRunLog', r.id)">删日志</Button>
                <Button variant="ghost" size='sm' @click="emit('removeRun', r.id)">删记录</Button>
              </TableCell>
            </TableRow>
          </TableBody>
        </Table>

        <Table v-else>
          <TableHeader><TableRow><TableHead>版本</TableHead><TableHead class="col-r">大小</TableHead><TableHead>打包时间</TableHead><TableHead>位置</TableHead><TableHead>存放路径</TableHead><TableHead></TableHead></TableRow></TableHeader>
          <TableBody>
            <TableRow v-for="r in releases" :key="r.id">
              <TableCell class="mono cell-strong" style="font-size:var(--t-sm)">
                {{ r.version }}
                <div v-if="currentOf(r.targetId) === r.id" class="ver-live" style="margin-top:3px">当前线上</div>
              </TableCell>
              <TableCell class="col-r mono num" style="font-size:var(--t-sm)">{{ fmtBytes(r.sizeBytes) }}</TableCell>
              <TableCell class="mono" style="font-size:var(--t-sm)">{{ fmtTime(r.createdAt) }}</TableCell>
              <TableCell><Badge :variant="(r.location || 'local')==='remote' ? 'info' : 'secondary'">{{ (r.location || 'local')==='remote'?'线上':'本地' }}</Badge></TableCell>
              <TableCell><div class="mono rec-path" :title="r.artifactPath">{{ r.artifactPath }}</div></TableCell>
              <TableCell class="col-r" style="white-space:nowrap">
                <Button variant="ghost" size='sm' :disabled="currentOf(r.targetId) === r.id || r.status !== 'AVAILABLE'"
                  @click="emit('rollback', r)">{{ currentOf(r.targetId) === r.id ? '已在线' : r.status !== 'AVAILABLE' ? '不可回滚' : '回滚到此处' }}</Button>
                <Button variant="ghost" size='sm' v-if="(r.location || 'local') !== 'remote'" @click="emit('reveal', r)">文件位置</Button>
              </TableCell>
            </TableRow>
          </TableBody>
        </Table>
      </div>
    </DialogContent>
  </Dialog>
</template>

<style scoped>
.rec-path { font-size:var(--t-2xs); color:var(--text-tertiary); max-width:280px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.ver-live { font-size:var(--t-2xs); color:var(--success); }
.col-r { text-align: right; }
.mono { font-family:var(--font-mono); }
.cell-strong { color:var(--text-primary); font-weight:500; }
.num { font-variant-numeric: tabular-nums; }
.empty { text-align:center; }
.empty__title { font-weight:600; margin-bottom:4px; }
.empty__desc { font-size:var(--t-xs); color:var(--text-tertiary); }
.row--gap { display:flex; gap:8px; align-items:center; }
</style>
