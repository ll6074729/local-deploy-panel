<script setup lang="ts">
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import type { BuildOption } from '../types'

const props = defineProps<{
  /** 目标配置对象（就地修改，与页面 reactive 语义一致） */
  config: { [k: string]: any }
  /** 构建命令候选（来自 list_build_commands） */
  options: BuildOption[]
  loading?: boolean
  /** 是否显示"执行安装命令"开关 */
  showInstallToggle?: boolean
}>()

function pickBuild(cmd: string) {
  if (!cmd) return
  props.config.buildCmd = cmd
  const opt = props.options.find(o => o.cmd === cmd)
  if (opt?.artifactPath && !String(props.config.artifactPath ?? '').trim()) {
    props.config.artifactPath = opt.artifactPath
  }
}
</script>

<template>
  <div class="flex flex-col gap-3">
    <div v-if="showInstallToggle" class="flex flex-col gap-1">
      <label class="chk">
        <Checkbox :model-value="config.runInstall !== false" @update:model-value="(v: any) => config.runInstall = v" />
        <span>执行安装命令</span>
      </label>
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
      <Input :model-value="String(config.artifactPath ?? '')" @update:model-value="(v: any) => config.artifactPath = v" class="mono" placeholder="dist / build / target..." />
    </label>
  </div>
</template>

<style scoped>
.chk { display:flex; align-items:center; gap:var(--s-2); font-size:var(--t-sm); color:var(--text-primary); cursor:pointer; }
</style>
