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
  /** 左侧危险操作文案（如「删除目标」） */
  dangerText?: string
}>(), { width: '520px', cancelText: '取消', saveText: '保存' })

const emit = defineEmits<{
  (e: 'update:open', v: boolean): void
  (e: 'save'): void
  (e: 'danger'): void
}>()
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="drawer-host">
      <div class="scrim" @click="emit('update:open', false)"></div>
      <div class="drawer" :style="{ width: `min(${width}, 94vw)` }">
        <div class="drawer__head">
          <div class="drawer__head-main">
            <div class="drawer__title">{{ title }}</div>
            <div v-if="hint" class="hint">{{ hint }}</div>
          </div>
          <button class="drawer__esc" @click="emit('update:open', false)">ESC</button>
        </div>
        <div class="drawer__body">
          <slot />
        </div>
        <div class="drawer__foot">
          <button v-if="dangerText" class="foot-danger" @click="emit('danger')">{{ dangerText }}</button>
          <slot name="foot-extra" />
          <span class="foot-grow"></span>
          <Button v-if="cancelText" variant="outline" @click="emit('update:open', false)">{{ cancelText }}</Button>
          <Button @click="emit('save')" :disabled="busy || disabled">{{ busy ? '保存中…' : saveText }}</Button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.drawer-host { position:fixed; inset:0; z-index:60; display:flex; justify-content:flex-end; }
.scrim { position:absolute; inset:0; background:color-mix(in srgb, var(--bg-base) 55%, transparent); backdrop-filter:blur(1px); }
.drawer { position:relative; height:100%; background:var(--bg-surface); border-left:1px solid var(--border-default); box-shadow:-24px 0 60px -24px rgba(15,23,42,.22); display:flex; flex-direction:column; }
.drawer__head { display:flex; align-items:flex-start; justify-content:space-between; gap:12px; padding:22px 28px 18px; border-bottom:1px solid var(--border-subtle); flex:none; }
.drawer__head-main { display:flex; flex-direction:column; gap:5px; min-width:0; }
.drawer__title { font-size:20px; font-weight:600; letter-spacing:-.02em; color:var(--text-primary); }
.drawer__esc { flex:none; font-family:var(--font-mono); font-size:9.5px; letter-spacing:.08em; color:var(--text-tertiary); padding:2px 6px; border:1px solid var(--border-default); border-radius:4px; background:var(--bg-surface); cursor:pointer; margin-top:3px; }
.drawer__esc:hover { color:var(--text-primary); border-color:var(--border-strong); }
.drawer__body { flex:1; overflow-y:auto; padding:22px 28px; display:flex; flex-direction:column; gap:18px; }
.drawer__foot { flex:none; display:flex; align-items:center; gap:10px; padding:14px 28px; border-top:1px solid var(--border-subtle); background:var(--bg-surface); }
.foot-grow { flex:1; }
.foot-danger { border:0; background:transparent; padding:0; font-family:inherit; font-size:var(--t-xs); color:var(--danger); cursor:pointer; white-space:nowrap; }
.foot-danger:hover { text-decoration:underline; }
.hint { font-size:var(--t-xs); color:var(--text-tertiary); line-height:1.5; }
</style>
