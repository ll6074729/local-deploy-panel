<script setup lang="ts">
import { cn } from '@/lib/utils'
import { AlertDialogDescription, type AlertDialogDescriptionProps } from 'reka-ui'
import { computed, type HTMLAttributes } from 'vue'
const props = defineProps<AlertDialogDescriptionProps & { class?: HTMLAttributes['class'] }>()
const delegatedProps = computed(() => {
  const { class: _, ...rest } = props
  return rest
})
</script>
<template>
  <AlertDialogDescription v-bind="delegatedProps" :class="cn('text-sm text-muted-foreground whitespace-pre-line', props.class)"><slot /></AlertDialogDescription>
</template>
