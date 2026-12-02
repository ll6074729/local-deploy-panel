<script setup lang="ts">
import { cn } from '@/lib/utils'
import {
  DialogClose,
  DialogContent,
  type DialogContentEmits,
  type DialogContentProps,
  DialogOverlay,
  DialogPortal,
  useForwardPropsEmits,
} from 'reka-ui'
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
    <DialogOverlay />
    <DialogContent
      v-bind="delegatedComputed"
      :class="cn(
        'fixed left-1/2 top-1/2 z-50 grid w-full max-w-lg -translate-x-1/2 -translate-y-1/2 gap-4 border border-border bg-card p-6 shadow-lg duration-200 sm:rounded-lg',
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
