<script setup lang="ts">
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'
import { Alert, AlertDescription } from '@/components/ui/alert'
import BuildConfigFields from './BuildConfigFields.vue'
import type { BuildOption, SubProject } from '../types'

const props = defineProps<{
  /** 显式开关（独立于 sub，避免关闭被状态顶回） */
  open: boolean
  /** 当前向导指向的子项目（null = 关闭） */
  sub: SubProject | null
  index: number
  total: number
  fullPath: string
  options: BuildOption[]
  saving?: boolean
  err?: string
  /** 子项目未显式设置时继承的项目安装默认值 */
  inheritedRunInstall?: boolean
}>()

const emit = defineEmits<{
  (e: 'save', advance: boolean): void
  (e: 'skip'): void
  (e: 'close'): void
}>()
</script>

<template>
  <Dialog :open="open" @update:open="(v: boolean) => { if (!v) emit('close') }">
    <DialogContent class="max-w-[600px]">
      <DialogHeader>
        <DialogTitle>
          配置子项目 {{ index + 1 }}/{{ total }} · {{ sub?.name }}
          <span class="stack" :class="`stack--${sub?.stackType}`">{{ sub?.stackType }}</span>
        </DialogTitle>
        <DialogDescription><span class="mono">{{ fullPath }}</span></DialogDescription>
      </DialogHeader>
      <Alert v-if="err" variant="destructive"><AlertDescription>{{ err }}</AlertDescription></Alert>
      <BuildConfigFields v-if="sub" :config="sub.buildConfig" :options="options" show-install-toggle :inherited-run-install="inheritedRunInstall" />
      <div class="hint" style="margin-top:var(--s-3)">配置会在保存后记住；后续可随时在详情页修改。</div>
      <DialogFooter class="justify-start">
        <Button variant="ghost" @click="emit('skip')">跳过此子项目</Button>
        <span class="grow"></span>
        <Button variant="secondary" @click="emit('save', false)" :disabled="saving">{{ saving ? '保存中…' : '仅保存' }}</Button>
        <Button @click="emit('save', true)" :disabled="saving">{{ saving ? '保存中…' : '保存并配置下一个' }}</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>

<style scoped>
.hint { font-size:var(--t-xs); color:var(--text-tertiary); }
.mono { font-family:var(--font-mono); }
.stack { font-size:var(--t-2xs); padding:1px 6px; border-radius:4px; border:1px solid var(--border-default); }
.grow { flex:1; }
</style>
