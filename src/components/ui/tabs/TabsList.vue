<script setup lang="ts">
import { cn } from '@/lib/utils'
import { TabsList, type TabsListProps } from 'reka-ui'
import { computed, type HTMLAttributes } from 'vue'

const props = defineProps<TabsListProps & { class?: HTMLAttributes['class'] }>()
const delegatedProps = computed(() => {
  const { class: _, ...rest } = props
  return rest
})
</script>

<template>
  <TabsList
    v-bind="delegatedProps"
    :class="cn('inline-flex items-center gap-1 rounded-lg bg-muted/60 p-1 text-muted-foreground overflow-x-auto max-w-full', props.class)"
    style="scrollbar-width:thin"
  >
    <slot />
  </TabsList>
</template>
