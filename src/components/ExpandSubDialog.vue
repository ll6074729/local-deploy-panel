<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'

export interface InnerCandidate {
  path: string; name: string; stack: string; manifest: string
  buildCmd: string; artifactPath: string; defaultChecked: boolean
  kind?: string; runtime?: string; reason?: string
}

const props = defineProps<{
  open: boolean
  /** 被展开的子项目名 */
  subName: string
  children: InnerCandidate[]
  busy?: boolean
}>()

const emit = defineEmits<{
  (e: 'update:open', v: boolean): void
  (e: 'confirm', selected: string[]): void
}>()

const selected = ref<string[]>([])
watch(() => props.open, (v) => {
  if (v) selected.value = props.children.filter(c => c.defaultChecked).map(c => c.path)
})

function toggle(path: string) {
  selected.value = selected.value.includes(path)
    ? selected.value.filter(x => x !== path)
    : [...selected.value, path]
}
const allSelected = computed(() => selected.value.length === props.children.length && props.children.length > 0)
function confirmAdd() { emit('confirm', [...selected.value]) }
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="max-w-[640px] flex flex-col max-h-[80vh]">
      <DialogHeader>
        <DialogTitle>展开「{{ subName }}」的子包</DialogTitle>
        <DialogDescription>勾选哪些是项目（默认勾选带构建脚本的）；不勾选的不会加入。识别可能有误，请自行确认。</DialogDescription>
      </DialogHeader>
      <div class="row--between" style="margin-bottom:var(--s-2)">
        <span class="label">已选 {{ selected.length }} / {{ children.length }}</span>
        <Button variant="ghost" size='sm' @click="selected = allSelected ? [] : children.map(c => c.path)">{{ allSelected ? '全不选' : '全选' }}</Button>
      </div>
      <div style="overflow:auto">
        <div v-for="c in children" :key="c.path" class="cand" @click="toggle(c.path)">
          <Checkbox :model-value="selected.includes(c.path)" @update:model-value="toggle(c.path)" @click.stop />
          <div class="cand__main">
            <div class="cand__name">
              <Badge :variant="c.stack === 'unknown' ? 'secondary' : 'info'">{{ c.stack }}</Badge>
              <span v-if="c.runtime === 'server'" class="cand__tag">服务端</span>
              <span class="mono">{{ c.path }}</span>
            </div>
            <div class="cand__sub">
              {{ c.reason || c.manifest }}<template v-if="c.buildCmd"> · {{ c.buildCmd }}</template><template v-else> · 无构建脚本</template>
            </div>
          </div>
        </div>
        <div v-if="!children.length" class="empty" style="padding:var(--s-6)">
          <div class="empty__title">没有检测到子包</div>
          <div class="empty__desc">该目录下没有第一层候选项目。</div>
        </div>
      </div>
      <DialogFooter>
        <Button variant="outline" @click="emit('update:open', false)">取消</Button>
        <Button :disabled="busy || !selected.length" @click="confirmAdd">{{ busy ? '添加中…' : `添加所选（${selected.length}）` }}</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>

<style scoped>
.cand { display:flex; align-items:center; gap:var(--s-3); padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px solid var(--border-subtle); border-radius:var(--r-sm); margin-bottom:6px; cursor:pointer; }
.cand:hover { border-color:var(--border-strong); }
.cand__main { flex:1; min-width:0; }
.cand__name { display:flex; align-items:center; gap:var(--s-2); font-size:var(--t-base); }
.cand__sub { font-size:var(--t-2xs); color:var(--text-tertiary); margin-top:2px; font-family:var(--font-mono); }
.cand__tag { height:16px; padding:0 5px; display:inline-flex; align-items:center; border:1px solid var(--warning-border); border-radius:var(--r-xs); background:var(--warning-weak); color:var(--warning); font-size:9.5px; }
.mono { font-family:var(--font-mono); }
.label { font-size:var(--t-sm); color:var(--text-secondary); }
.row--between { display:flex; justify-content:space-between; align-items:center; }
.empty { text-align:center; }
.empty__title { font-weight:600; margin-bottom:4px; }
.empty__desc { font-size:var(--t-xs); color:var(--text-tertiary); }
</style>
