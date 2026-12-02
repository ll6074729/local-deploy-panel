<script setup lang="ts">
import { cn } from '@/lib/utils'
import type { HTMLAttributes } from 'vue'
import { type BadgeVariants, badgeVariants } from '.'

const props = defineProps<{ variant?: BadgeVariants['variant']; dot?: boolean; class?: HTMLAttributes['class'] }>()
</script>

<template>
  <span :class="cn(badgeVariants({ variant, dot }), props.class)">
    <slot />
  </span>
</template>
