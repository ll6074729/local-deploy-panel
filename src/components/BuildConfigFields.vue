<script setup lang="ts">
import { ref, watch } from 'vue'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Button } from '@/components/ui/button'
import DirPicker from './DirPicker.vue'
import type { BuildOption } from '../types'

export interface BuildVariant { name?: string; cmd: string; artifactPath?: string }

const props = defineProps<{
  /** 目标配置对象（就地修改，与页面 reactive 语义一致） */
  config: { [k: string]: any }
  /** 构建命令候选（来自 list_build_commands） */
  options: BuildOption[]
  loading?: boolean
  /** 是否显示"执行安装命令"开关 */
  showInstallToggle?: boolean
  /** monorepo：显示"构建产物组合"（多命令多产物）编辑器 */
  monorepo?: boolean
  /** 目录浏览根（产物路径选择器） */
  browseRoot?: string
}>()

function pickBuild(cmd: string) {
  if (!cmd) return
  props.config.buildCmd = cmd
  const opt = props.options.find(o => o.cmd === cmd)
  if (opt?.artifactPath && !String(props.config.artifactPath ?? '').trim()) {
    props.config.artifactPath = opt.artifactPath
  }
  // 命中的是某个组合时，产物路径随之切换
  const v = variants.value.find(x => x.cmd === cmd)
  if (v?.artifactPath) props.config.artifactPath = v.artifactPath
}

// ---- 构建产物组合（monorepo） ----
const variants = ref<BuildVariant[]>([])
watch(() => [props.config, props.monorepo] as const, () => {
  const list = props.config?.variants
  variants.value = Array.isArray(list) ? list.filter((v: any) => v && v.cmd) : []
}, { immediate: true, deep: false })

function persistVariants() {
  props.config.variants = variants.value.map(v => ({ ...v }))
}

function addVariant(cmd = '', artifactPath = '') {
  variants.value.push({ name: '', cmd, artifactPath })
  persistVariants()
}
function removeVariant(i: number) {
  variants.value.splice(i, 1)
  persistVariants()
}
function addFromOptions() {
  const candidates = props.options.filter(o => /run build/.test(o.cmd))
  for (const o of candidates.slice(0, 12)) {
    if (variants.value.some(v => v.cmd === o.cmd)) continue
    variants.value.push({ name: o.label.split(' — ')[0] || o.cmd, cmd: o.cmd, artifactPath: o.artifactPath || '' })
  }
  persistVariants()
}

// ---- 产物路径目录选择器 ----
const pickerOpen = ref(false)
const pickerTarget = ref<'main' | number>('main')
function openPicker(which: 'main' | number) {
  if (!props.browseRoot) return
  pickerTarget.value = which
  pickerOpen.value = true
}
function onPicked(path: string) {
  if (pickerTarget.value === 'main') props.config.artifactPath = path
  else if (variants.value[pickerTarget.value]) {
    variants.value[pickerTarget.value].artifactPath = path
    persistVariants()
  }
}
const pickerTitle = props.monorepo ? '选择产物目录 / 文件' : '选择产物目录'
</script>

<template>
  <div class="flex flex-col gap-3">
    <div v-if="showInstallToggle" class="flex flex-col gap-1">
      <Checkbox :model-value="config.runInstall !== false" @update:model-value="(v: any) => config.runInstall = v">执行安装命令</Checkbox>
      <span class="hint">本地依赖已安装时可关闭，部署时会跳过安装步骤（命令仍保留）。</span>
    </div>
    <label class="field"><span class="label">安装命令</span>
      <Input :model-value="String(config.installCmd ?? '')" @update:model-value="(v: any) => config.installCmd = v" :disabled="config.runInstall === false" class="mono" placeholder="如 pnpm install --frozen-lockfile" />
    </label>
    <label class="field"><span class="label">构建命令</span>
      <Select :model-value="String(config.buildCmd ?? '')" @update:model-value="pickBuild">
        <SelectTrigger class="w-full"><SelectValue :placeholder="loading ? '读取配置中…' : '从配置文件选择命令…'" /></SelectTrigger>
        <SelectContent>
          <SelectItem v-for="o in options" :key="o.cmd" :value="o.cmd">{{ o.label }}（{{ o.source }}）</SelectItem>
          <SelectItem v-if="config.buildCmd && !options.some(o => o.cmd === config.buildCmd)" :value="String(config.buildCmd)">自定义 / 已失效：{{ config.buildCmd }}</SelectItem>
        </SelectContent>
      </Select>
      <Input :model-value="String(config.buildCmd ?? '')" @update:model-value="(v: any) => config.buildCmd = v" class="mono mt-2" placeholder="选择后仍可手动修改，如 pnpm build" />
    </label>
    <label class="field"><span class="label">产物路径</span>
      <div class="flex gap-2">
        <Input :model-value="String(config.artifactPath ?? '')" @update:model-value="(v: any) => config.artifactPath = v" class="mono grow" placeholder="dist / build / target..." />
        <Button v-if="browseRoot" variant="secondary" @click="openPicker('main')">浏览…</Button>
      </div>
    </label>

    <!-- monorepo：多组命令 + 产物路径 -->
    <div v-if="monorepo" class="variants">
      <div class="row--between">
        <span class="label">构建产物组合（多命令多产物）</span>
        <div class="flex gap-2">
          <Button variant="ghost" size='sm' @click="addFromOptions">从脚本生成</Button>
          <Button variant="ghost" size='sm' @click="addVariant()">+ 添加组合</Button>
        </div>
      </div>
      <div class="hint">每行是一组「命令 → 产物」，添加目标时可直接选用；命令和产物都可以改。</div>
      <div v-for="(v, i) in variants" :key="i" class="vrow">
        <Input :model-value="String(v.cmd ?? '')" @update:model-value="(x: any) => { v.cmd = x; persistVariants() }" class="mono" placeholder="如 pnpm run build:ele" />
        <Input :model-value="String(v.artifactPath ?? '')" @update:model-value="(x: any) => { v.artifactPath = x; persistVariants() }" class="mono" placeholder="产物路径，如 apps/web-ele/dist" />
        <Button v-if="browseRoot" variant="secondary" size='sm' @click="openPicker(i)">浏览…</Button>
        <Button variant="ghost" size='sm' @click="removeVariant(i)">删</Button>
      </div>
    </div>

    <DirPicker
      :open="pickerOpen"
      :root="browseRoot || ''"
      :title="pickerTitle"
      @update:open="pickerOpen = $event"
      @picked="onPicked"
    />
  </div>
</template>

<style scoped>
.field { display:flex; flex-direction:column; gap:var(--s-2); }
.hint { font-size:var(--t-xs); color:var(--text-tertiary); }
.mono { font-family:var(--font-mono); }
.mt-2 { margin-top:var(--s-2); }
.grow { flex:1; }
.variants { display:flex; flex-direction:column; gap:var(--s-2); padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px dashed var(--border-default); border-radius:var(--r-sm); }
.row--between { display:flex; justify-content:space-between; align-items:center; }
.vrow { display:grid; grid-template-columns:1fr 1fr auto auto; gap:var(--s-2); align-items:center; }
.flex { display:flex; }
</style>
