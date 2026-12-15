<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { envTagMeta } from '../lib/format'

export interface BulkRow {
  id: string
  subName: string
  name: string
  envTag: string
  serverLine: string
}

const props = defineProps<{
  open: boolean
  rows: BulkRow[]
  busy?: boolean
  /** 项目根目录的安装命令；为空则不显示安装策略选项 */
  installCmd?: string
}>()

const emit = defineEmits<{
  (e: 'update:open', v: boolean): void
  (e: 'start', ids: string[], opts: { sharedInstall: boolean }): void
}>()

const selected = ref<string[]>([])
/** 安装策略：false = 每个目标各自安装，true = 仓库共享安装一次 */
const sharedInstall = ref(false)
watch(() => props.open, (v) => {
  if (v) { selected.value = props.rows.map(r => r.id); sharedInstall.value = false }
})

function toggle(id: string) {
  selected.value = selected.value.includes(id)
    ? selected.value.filter(x => x !== id)
    : [...selected.value, id]
}
const allSelected = computed(() => selected.value.length === props.rows.length && props.rows.length > 0)

function envVariant(tag?: string) { return envTagMeta(tag).variant }
function envLabel(tag?: string) { return envTagMeta(tag).label }
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="max-w-[640px] flex flex-col max-h-[80vh]">
      <DialogHeader>
        <DialogTitle>⚡ 一键部署</DialogTitle>
        <DialogDescription>勾选要部署的目标，多个任务并行执行、结果逐个弹提示。</DialogDescription>
      </DialogHeader>
      <div style="overflow:auto">
        <div class="row row--between" style="margin-bottom:var(--s-2)">
          <span class="label">已选 {{ selected.length }} / {{ rows.length }}</span>
          <Button variant="ghost" size='sm' @click="selected = allSelected ? [] : rows.map(r => r.id)">{{ allSelected ? '全不选' : '全选' }}</Button>
        </div>
        <div v-for="r in rows" :key="r.id" class="target" style="cursor:pointer" @click="toggle(r.id)">
          <Checkbox :model-value="selected.includes(r.id)" @update:model-value="toggle(r.id)" @click.stop />
          <div class="target__main">
            <div class="target__name">{{ r.subName }} <span class="faint">/</span> {{ r.name }} <Badge :variant="envVariant(r.envTag)">{{ envLabel(r.envTag) }}</Badge></div>
            <div class="target__addr">{{ r.serverLine }}</div>
          </div>
        </div>
        <div v-if="!rows.length" class="empty" style="padding:var(--s-6)">
          <div class="empty__title">还没有可部署的目标</div>
          <div class="empty__desc">先为子项目添加部署目标。</div>
        </div>

        <div v-if="installCmd && selected.length > 1" class="strategy">
          <div class="label" style="margin-bottom:var(--s-2)">安装策略</div>
          <label class="opt" :class="{ 'is-on': !sharedInstall }" @click="sharedInstall = false">
            <input type="radio" :checked="!sharedInstall" @change="sharedInstall = false" />
            <span>
              <b>每个目标各自安装</b>
              <span class="hint">每个部署任务在各自的工作目录执行一次安装，互不影响。</span>
            </span>
          </label>
          <label class="opt" :class="{ 'is-on': sharedInstall }" @click="sharedInstall = true">
            <input type="radio" :checked="sharedInstall" @change="sharedInstall = true" />
            <span>
              <b>仓库共享安装一次</b>
              <span class="hint">先在项目根目录执行一次 <code class="mono">{{ installCmd }}</code>，之后各目标只构建。</span>
            </span>
          </label>
        </div>
      </div>
      <DialogFooter>
        <Button variant="outline" @click="emit('update:open', false)">取消</Button>
        <Button class="grow" :disabled="busy || !selected.length" @click="emit('start', [...selected], { sharedInstall: sharedInstall && selected.length > 1 })">{{ busy ? '发起中…' : `开始部署（${selected.length}）` }}</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>

<style scoped>
.target { display:flex; align-items:center; gap:var(--s-3); padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px solid var(--border-subtle); border-radius:var(--r-sm); margin-bottom:6px; }
.target__main { flex:1; min-width:0; }
.target__name { font-size:var(--t-base); font-weight:500; display:flex; align-items:center; gap:var(--s-2); }
.target__addr { font-family:var(--font-mono); font-size:var(--t-2xs); color:var(--text-tertiary); margin-top:2px; }
.label { font-size:var(--t-sm); color:var(--text-secondary); }
.hint { display:block; font-size:var(--t-2xs); color:var(--text-tertiary); margin-top:2px; }
.strategy { margin-top:var(--s-4); border-top:1px solid var(--border-subtle); padding-top:var(--s-3); }
.opt { display:flex; gap:8px; align-items:flex-start; padding:8px var(--s-3); border:1px solid var(--border-subtle); border-radius:var(--r-sm); margin-bottom:6px; cursor:pointer; background:var(--bg-inset); }
.opt.is-on { border-color:var(--accent); background:var(--accent-weak, var(--bg-inset)); }
.opt b { font-size:var(--t-xs); font-weight:600; display:block; }
.opt input { margin-top:2px; }
.opt code { font-size:var(--t-2xs); }
.faint { color:var(--text-tertiary); }
.empty { text-align:center; }
.empty__title { font-weight:600; margin-bottom:4px; }
.empty__desc { font-size:var(--t-xs); color:var(--text-tertiary); }
.row--between { display:flex; justify-content:space-between; align-items:center; }
</style>
