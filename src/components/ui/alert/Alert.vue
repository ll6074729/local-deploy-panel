<script setup lang="ts">
import { cn } from '@/lib/utils'
import type { HTMLAttributes } from 'vue'

const props = defineProps<{ variant?: 'default' | 'destructive'; class?: HTMLAttributes['class'] }>()
</script>

<template>
  <div
    role="alert"
    :class="cn(
      'relative w-full rounded-lg border px-4 py-3 text-sm flex gap-3 items-start',
      variant === 'destructive'
        ? 'border-destructive/40 bg-destructive/10 text-destructive'
        : 'border-border bg-muted/40 text-secondary-foreground',
      props.class,
    )"
  >
    <slot />
  </div>
</template>
