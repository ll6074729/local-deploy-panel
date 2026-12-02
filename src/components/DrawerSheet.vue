<script setup lang="ts">
import { Button } from '@/components/ui/button'

const props = withDefaults(defineProps<{
  open: boolean
  title: string
  hint?: string
  width?: string
  /** foot 左侧按钮文案；空字符串则不显示取消 */
  cancelText?: string
  busy?: boolean
  disabled?: boolean
  saveText?: string
}>(), { width: '520px', cancelText: '取消', saveText: '保存' })

const emit = defineEmits<{
  (e: 'update:open', v: boolean): void
  (e: 'save'): void
}>()
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="drawer-host">
      <div class="scrim" @click="emit('update:open', false)"></div>
      <div class="drawer" :style="{ width: `min(${width}, 92vw)` }">
        <div class="drawer__head">
          <div>
            <div class="drawer__title">{{ title }}</div>
            <div v-if="hint" class="hint">{{ hint }}</div>
          </div>
          <Button variant="ghost" size='icon-sm' @click="emit('update:open', false)">✕</Button>
        </div>
        <div class="drawer__body">
          <slot />
        </div>
        <div class="drawer__foot">
          <Button v-if="cancelText" variant="ghost" @click="emit('update:open', false)">{{ cancelText }}</Button>
          <slot name="foot-extra" />
          <Button class="grow" @click="emit('save')" :disabled="busy || disabled">{{ busy ? '保存中…' : saveText }}</Button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.drawer-host { position:fixed; inset:0; z-index:60; display:flex; justify-content:flex-end; }
.scrim { position:absolute; inset:0; background:var(--bg-overlay); }
.drawer { position:relative; height:100%; background:var(--bg-elevated); border-left:1px solid var(--border-strong); box-shadow:var(--shadow-lg); display:flex; flex-direction:column; }
.drawer__head { display:flex; align-items:center; justify-content:space-between; padding:var(--s-4) var(--s-5); border-bottom:1px solid var(--border-subtle); flex:none; }
.drawer__title { font-size:var(--t-md); font-weight:600; }
.drawer__body { flex:1; overflow-y:auto; padding:var(--s-5); display:flex; flex-direction:column; gap:var(--s-5); }
.drawer__foot { flex:none; display:flex; gap:var(--s-3); padding:var(--s-4) var(--s-5); border-top:1px solid var(--border-subtle); }
.hint { font-size:var(--t-xs); color:var(--text-tertiary); }
</style>
