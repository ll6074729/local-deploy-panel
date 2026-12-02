<script setup lang="ts">
import { cn } from '@/lib/utils'
import { SelectContent, type SelectContentEmits, type SelectContentProps, SelectPortal, SelectViewport, useForwardPropsEmits } from 'reka-ui'
import { computed, type HTMLAttributes } from 'vue'

const props = withDefaults(defineProps<SelectContentProps & { class?: HTMLAttributes['class'] }>(), { position: 'popper' })
const emits = defineEmits<SelectContentEmits>()
const delegatedProps = useForwardPropsEmits(props, emits)
const delegatedComputed = computed(() => {
  const { class: _, ...rest } = delegatedProps.value as any
  return rest
})
</script>

<template>
  <SelectPortal>
    <SelectContent
      v-bind="delegatedComputed"
      style="background:var(--bg-elevated); border:1px solid var(--border-strong); z-index:1300"
      :class="cn(
        'relative max-h-[var(--reka-select-content-available-height)] min-w-[8rem] overflow-hidden rounded-md shadow-lg',
        position === 'popper' && 'data-[side=bottom]:translate-y-1 data-[side=top]:-translate-y-1',
        props.class,
      )"
    >
      <SelectViewport :class="cn('p-1', position === 'popper' && 'h-[var(--reka-select-trigger-height)] w-full min-w-[var(--reka-select-trigger-width)]')">
        <slot />
      </SelectViewport>
    </SelectContent>
  </SelectPortal>
</template>
