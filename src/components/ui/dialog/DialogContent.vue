<script setup lang="ts">
import { cn } from '@/lib/utils'
import {
  DialogClose,
  DialogContent,
  type DialogContentEmits,
  type DialogContentProps,
  DialogPortal,
  useForwardPropsEmits,
} from 'reka-ui'
import DialogOverlay from './DialogOverlay.vue'
import { computed, type HTMLAttributes } from 'vue'

const props = withDefaults(
  defineProps<DialogContentProps & { class?: HTMLAttributes['class']; showClose?: boolean }>(),
  { showClose: true },
)
const emits = defineEmits<DialogContentEmits>()
const delegatedProps = useForwardPropsEmits(props, emits)

const delegatedComputed = computed(() => {
  const { class: _, showClose: __, ...rest } = delegatedProps.value as any
  return rest
})
</script>

<template>
  <DialogPortal>
    <DialogOverlay style="background:color-mix(in srgb, var(--bg-base) 42%, transparent); backdrop-filter:blur(0.5px); z-index:1200" />
    <DialogContent
      v-bind="delegatedComputed"
      style="background:var(--bg-surface); border:1px solid var(--border-default); box-shadow:0 24px 64px -16px rgba(15,23,42,.18), 0 2px 10px rgba(15,23,42,.05); z-index:1201"
      :class="cn(
        'fixed left-1/2 top-1/2 grid w-full max-w-lg -translate-x-1/2 -translate-y-1/2 gap-3.5 rounded-[14px] p-[22px_24px]',
        props.class,
      )"
    >
      <slot />
      <DialogClose v-if="showClose" class="dialog-esc">
        ESC
      </DialogClose>
    </DialogContent>
  </DialogPortal>
</template>

<style>
.dialog-esc {
  position: absolute;
  top: 18px;
  right: 20px;
  font-family: var(--font-mono);
  font-size: 9.5px;
  letter-spacing: .08em;
  color: var(--text-tertiary);
  padding: 2px 6px;
  border: 1px solid var(--border-default);
  border-radius: 4px;
  background: var(--bg-surface);
  cursor: pointer;
  transition: color var(--dur-fast) var(--ease), border-color var(--dur-fast) var(--ease);
}
.dialog-esc:hover { color: var(--text-primary); border-color: var(--border-strong); }
</style>
