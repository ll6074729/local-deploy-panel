<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { fmtTime, runStatusMeta } from '../lib/format'
import type { DeployRun } from '../types'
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

watch(() => props.open, (v) => {
  if (v) activeProject.value = projectTabs.value[0]?.id || ''
})

const visibleRows = computed(() => rows.value.filter(r => r.projectId === activeProject.value))

function badge(r: DeployRun) {
  return runStatusMeta(r.status, r.type === 'rollback')
}
function targetName(r: DeployRun) {
  return store.targetById[r.targetId]?.name || r.targetId.slice(-8)
}
function envVariant(r: DeployRun) {
  return store.targetById[r.targetId] ? ({ prod: 'warning', preview: 'info', test: 'success' } as const)[store.targetById[r.targetId].envTag] || 'secondary' : 'secondary'
}
function envLabel(r: DeployRun) {
  const tag = store.targetById[r.targetId]?.envTag
  return tag === 'prod' ? '生产' : tag === 'preview' ? '预览' : '测试'
}
const doneCount = computed(() => rows.value.filter(r => ['SUCCESS','FAILED','ABORTED'].includes(r.status)).length)
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="max-w-[680px] flex flex-col max-h-[80vh]">
      <DialogHeader>
        <DialogTitle>部署进度 · {{ doneCount }}/{{ runIds.length }} 已结束</DialogTitle>
        <DialogDescription>状态实时更新；结束时会弹全局结果提示。点「详情」查看完整日志与步骤。</DialogDescription>
      </DialogHeader>

      <div class="row--gap" style="display:flex;gap:6px;flex-wrap:wrap">
        <Button
          v-for="t in projectTabs" :key="t.id"
          :variant="activeProject === t.id ? 'default' : 'secondary'"
          size='sm' @click="activeProject = t.id"
        >{{ t.name }}</Button>
      </div>

      <div style="overflow:auto">
        <div v-for="r in visibleRows" :key="r.id" class="runrow" @click="emit('openRun', r.id)">
          <div class="runrow__main">
            <div class="runrow__name">
              {{ targetName(r) }}
              <Badge :variant="envVariant(r)">{{ envLabel(r) }}</Badge>
              <Badge :variant="badge(r).variant" dot>{{ badge(r).t }}</Badge>
            </div>
            <div class="runrow__sub mono">{{ fmtTime(r.startedAt) }}<template v-if="r.errorMessage"> · {{ r.errorMessage }}</template></div>
          </div>
          <Button variant="ghost" size='sm' @click.stop="emit('openRun', r.id)">详情</Button>
        </div>
      </div>

      <DialogFooter>
        <Button variant="outline" @click="emit('update:open', false)">关闭</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>

<style scoped>
.runrow { display:flex; align-items:center; gap:var(--s-3); padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px solid var(--border-subtle); border-radius:var(--r-sm); margin-bottom:6px; cursor:pointer; }
.runrow:hover { border-color:var(--border-strong); }
.runrow__main { flex:1; min-width:0; }
.runrow__name { font-size:var(--t-base); font-weight:500; display:flex; align-items:center; gap:var(--s-2); }
.runrow__sub { font-size:var(--t-2xs); color:var(--text-tertiary); margin-top:2px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.mono { font-family:var(--font-mono); }
.row--gap { display:flex; gap:6px; align-items:center; }
</style>
