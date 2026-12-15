<script setup lang="ts">
import { computed, ref, watch } from 'vue'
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
  /** 子项目未显式设置 runInstall 时，继承项目默认值（true/false） */
  inheritedRunInstall?: boolean
  /** monorepo：显示"构建产物组合"（多命令多产物）编辑器 */
  monorepo?: boolean
  /** 目录浏览根（产物路径选择器） */
  browseRoot?: string
}>()

/** 安装开关：子项目未显式设置时按项目默认值显示，避免“看着没勾其实在安装”的误导 */
const installOn = computed(() => props.config.runInstall === undefined
  ? props.inheritedRunInstall !== false
  : props.config.runInstall !== false)

function setInstall(v: boolean) {
  props.config.runInstall = v
}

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
  <div class="bcf">
    <div v-if="showInstallToggle" class="install-row">
      <Checkbox :model-value="installOn" @update:model-value="(v: any) => setInstall(v)">执行安装命令</Checkbox>
      <Input :model-value="String(config.installCmd ?? '')" @update:model-value="(v: any) => config.installCmd = v" :disabled="!installOn" class="mono install-input" placeholder="如 pnpm install --frozen-lockfile" />
      <span v-if="config.runInstall === undefined && inheritedRunInstall !== undefined" class="hint">继承项目：{{ inheritedRunInstall ? '执行' : '跳过' }}</span>
    </div>
    <div class="build-grid">
      <label class="field"><span class="label">构建命令</span>
        <Input
          list="bcf-build-cmds"
          :model-value="String(config.buildCmd ?? '')"
          @update:model-value="(v: any) => { config.buildCmd = v; pickBuild(v) }"
          class="mono"
          :placeholder="loading ? '读取配置中…' : '如 pnpm build'"
        />
        <datalist id="bcf-build-cmds">
          <option v-for="o in options" :key="o.cmd" :value="o.cmd">{{ o.label }}（{{ o.source }}）</option>
        </datalist>
      </label>
      <label class="field"><span class="label">产物目录</span>
        <div class="flex gap-2">
          <Input :model-value="String(config.artifactPath ?? '')" @update:model-value="(v: any) => config.artifactPath = v" class="mono grow" placeholder="dist / build / target..." />
          <Button v-if="browseRoot" variant="outline" size='sm' @click="openPicker('main')">浏览…</Button>
        </div>
      </label>
    </div>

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
.bcf { display:flex; flex-direction:column; gap:14px; }
.field { display:flex; flex-direction:column; gap:6px; }
.hint { font-size:var(--t-xs); color:var(--text-tertiary); }
.mono { font-family:var(--font-mono); }
.grow { flex:1; }
.install-row { display:flex; align-items:center; gap:12px; }
.install-row :deep(button[role="checkbox"]) { flex:none; }
.install-row > span, .install-row label { flex:none; font-size:var(--t-xs); color:var(--text-secondary); }
.install-input { height:30px; font-size:var(--t-xs); }
.build-grid { display:grid; grid-template-columns:1fr 1fr; gap:16px; }
.variants { display:flex; flex-direction:column; gap:var(--s-2); padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px dashed var(--border-default); border-radius:var(--r-sm); }
.row--between { display:flex; justify-content:space-between; align-items:center; }
.vrow { display:grid; grid-template-columns:1fr 1fr auto auto; gap:var(--s-2); align-items:center; }
.flex { display:flex; }
.gap-2 { gap:8px; }
</style>
