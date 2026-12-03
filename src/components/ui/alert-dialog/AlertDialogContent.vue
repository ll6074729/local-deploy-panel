<script setup lang="ts">
import { cn } from '@/lib/utils'
import {
  AlertDialogContent,
  type AlertDialogContentEmits,
  type AlertDialogContentProps,
  AlertDialogPortal,
  useForwardPropsEmits,
} from 'reka-ui'
import AlertDialogOverlay from './AlertDialogOverlay.vue'
import { computed, type HTMLAttributes } from 'vue'

const props = defineProps<AlertDialogContentProps & { class?: HTMLAttributes['class'] }>()
const emits = defineEmits<AlertDialogContentEmits>()
const delegatedProps = useForwardPropsEmits(props, emits)
const delegatedComputed = computed(() => {
  const { class: _, ...rest } = delegatedProps.value as any
  return rest
})
</script>
<template>
  <AlertDialogPortal>
    <AlertDialogOverlay style="background:rgba(2,5,10,0.62);z-index:1200" />
    <AlertDialogContent
      v-bind="delegatedComputed"
      style="background:var(--bg-elevated); border:1px solid var(--border-strong); box-shadow:0 20px 60px rgba(0,0,0,.5); z-index:1201"
      :class="cn('fixed left-1/2 top-1/2 grid w-full max-w-lg -translate-x-1/2 -translate-y-1/2 gap-4 rounded-lg p-6', props.class)"
    >
      <slot />
    </AlertDialogContent>
  </AlertDialogPortal>
</template>
