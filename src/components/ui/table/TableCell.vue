<script setup lang="ts">
import { cn } from '@/lib/utils'
import type { HTMLAttributes } from 'vue'
const props = defineProps<{ class?: HTMLAttributes['class'] }>()
</script>
<template>
  <td :class="cn('px-3 py-2.5 align-middle', props.class)"><slot /></td>
</template>
