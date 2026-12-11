<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'
import { api } from '../lib/api'

const props = defineProps<{
  open: boolean
  /** 浏览根目录（项目/子项目根） */
  root: string
  title?: string
}>()

const emit = defineEmits<{
  (e: 'update:open', v: boolean): void
  (e: 'picked', path: string): void
}>()

const current = ref('')
const entries = ref<{ name: string; path: string; kind: 'dir' | 'file' }[]>([])
const loading = ref(false)
const err = ref('')

const crumbs = computed(() => {
  if (!current.value) return []
  const rel = current.value.startsWith(props.root) ? current.value.slice(props.root.length) : ''
  const segs = rel.split('/').filter(Boolean)
  const list: { name: string; path: string }[] = [{ name: '根目录', path: props.root }]
  let acc = props.root.replace(/\/+$/, '')
  for (const s of segs) { acc += '/' + s; list.push({ name: s, path: acc }) }
  return list
})

async function loadDir(dir: string) {
  loading.value = true
  err.value = ''
  try {
    entries.value = await api.listDirs(dir)
    current.value = dir
  } catch (e:any) { err.value = String(e?.message || e) }
  finally { loading.value = false }
}

watch(() => props.open, (v) => {
  if (v && props.root) { current.value = props.root; void loadDir(props.root) }
})

function up(dir: string) { void loadDir(dir) }
/** 统一返回相对项目根的路径；不在根下时才回退绝对路径 */
function toRelative(path: string): string {
  const root = props.root.replace(/\/+$/, '')
  if (path.startsWith(root + '/')) return path.slice(root.length + 1)
  if (path === root) return '.'
  return path
}
function choose(path: string) { emit('picked', toRelative(path)); emit('update:open', false) }
function chooseCurrent() { if (current.value) { emit('picked', toRelative(current.value)); emit('update:open', false) } }
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="max-w-[560px] flex flex-col max-h-[70vh]">
      <DialogHeader>
        <DialogTitle>{{ title || '选择目录' }}</DialogTitle>
        <DialogDescription>从项目目录结构中选择产物位置；点击文件夹进入，选择文件可直接作为产物。</DialogDescription>
      </DialogHeader>
      <div class="crumbs">
        <template v-for="(c, i) in crumbs" :key="c.path">
          <span v-if="i" class="sep">/</span>
          <button class="crumb" :class="{ on: i === crumbs.length - 1 }" @click="up(c.path)">{{ c.name }}</button>
        </template>
      </div>
      <div class="text-red-400 text-xs" v-if="err">{{ err }}</div>
      <div class="list" style="overflow:auto">
        <div v-if="loading" class="hint" style="padding:8px">加载中…</div>
        <div v-else-if="!entries.length" class="hint" style="padding:8px">空目录</div>
        <div v-for="e in entries" :key="e.path" class="entry" @click="e.kind === 'dir' && up(e.path)">
          <span class="icon">{{ e.kind === 'dir' ? '▸' : '≡' }}</span>
          <span class="name" :class="{ dir: e.kind === 'dir' }">{{ e.name }}</span>
          <Button v-if="e.kind === 'file'" variant="ghost" size='sm' @click.stop="choose(e.path)">选这个文件</Button>
        </div>
      </div>
      <DialogFooter>
        <Button variant="outline" @click="emit('update:open', false)">取消</Button>
        <Button v-if="current" @click="chooseCurrent">选择当前目录</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>

<style scoped>
.crumbs { display:flex; align-items:center; gap:4px; flex-wrap:wrap; font-size:var(--t-xs); }
.crumb { color:var(--accent); cursor:pointer; background:none; border:0; padding:2px 4px; font-family:var(--font-mono); }
.crumb:hover { text-decoration:underline; }
.crumb.on { color:var(--text-primary); }
.sep { color:var(--text-disabled); }
.list { border:1px solid var(--border-subtle); border-radius:var(--r-sm); min-height:180px; max-height:300px; overflow:auto; }
.entry { display:flex; align-items:center; gap:8px; padding:6px 10px; cursor:pointer; }
.entry:hover { background:var(--bg-hover); }
.entry .icon { width:14px; color:var(--text-tertiary); }
.entry .name { font-family:var(--font-mono); font-size:var(--t-xs); }
.entry .name.dir { color:var(--text-primary); }
.hint { color:var(--text-tertiary); font-size:var(--t-xs); }
</style>
