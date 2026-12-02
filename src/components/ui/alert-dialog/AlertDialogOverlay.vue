<script setup lang="ts">
import { cn } from '@/lib/utils'
import { AlertDialogOverlay, type AlertDialogOverlayProps } from 'reka-ui'
import { computed, type HTMLAttributes } from 'vue'

const props = defineProps<AlertDialogOverlayProps & { class?: HTMLAttributes['class'] }>()
const delegatedProps = computed(() => {
  const { class: _, ...rest } = props
  return rest
})
</script>
<template>
  <AlertDialogOverlay v-bind="delegatedProps" :class="cn('fixed inset-0 z-50 bg-black/70', props.class)" />
</template>
