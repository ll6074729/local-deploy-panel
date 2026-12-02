<script setup lang="ts">
import { cn } from '@/lib/utils'
import type { HTMLAttributes } from 'vue'
const props = defineProps<{ class?: HTMLAttributes['class'] }>()
</script>
<template>
  <div :class="cn('text-sm opacity-90 [&_p]:leading-relaxed whitespace-pre-line', props.class)"><slot /></div>
</template>
