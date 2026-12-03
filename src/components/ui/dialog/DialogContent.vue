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
import { X } from 'lucide-vue-next'
import { computed, type HTMLAttributes } from 'vue'

const props = defineProps<DialogContentProps & { class?: HTMLAttributes['class']; showClose?: boolean }>()
const emits = defineEmits<DialogContentEmits>()
const delegatedProps = useForwardPropsEmits(props, emits)

const delegatedComputed = computed(() => {
  const { class: _, showClose: __, ...rest } = delegatedProps.value as any
  return rest
})
</script>

<template>
  <DialogPortal>
    <DialogOverlay style="background:rgba(2,5,10,0.62);z-index:1200" />
    <DialogContent
      v-bind="delegatedComputed"
      style="background:var(--bg-elevated); border:1px solid var(--border-strong); box-shadow:0 20px 60px rgba(0,0,0,.5); z-index:1201"
      :class="cn(
        'fixed left-1/2 top-1/2 grid w-full max-w-lg -translate-x-1/2 -translate-y-1/2 gap-4 rounded-lg p-6',
        props.class,
      )"
    >
      <slot />
      <DialogClose v-if="showClose !== false" class="absolute right-4 top-4 rounded-sm opacity-70 transition-opacity hover:opacity-100 focus:outline-none">
        <X class="h-4 w-4" />
        <span class="sr-only">Close</span>
      </DialogClose>
    </DialogContent>
  </DialogPortal>
</template>
