<script setup lang="ts">
import { cn } from '@/lib/utils'
import type { HTMLAttributes } from 'vue'
const props = defineProps<{ class?: HTMLAttributes['class'] }>()
</script>
<template>
  <tr :class="cn('border-b border-border transition-colors hover:bg-muted/50', props.class)"><slot /></tr>
</template>
