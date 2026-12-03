<script setup lang="ts">
import { cn } from '@/lib/utils'
import {
  CheckboxIndicator,
  CheckboxRoot,
  useForwardPropsEmits,
} from 'reka-ui'
import type { CheckboxRootProps } from 'reka-ui'
import { Check } from 'lucide-vue-next'
import type { HTMLAttributes } from 'vue'

const props = defineProps<CheckboxRootProps & { class?: HTMLAttributes['class'] }>()
const emits = defineEmits(['update:modelValue'])

const delegatedProps = useForwardPropsEmits(props, emits)
</script>

<template>
  <CheckboxRoot
    v-bind="delegatedProps"
    style="width:16px;height:16px;border:1px solid var(--border-strong);border-radius:4px;background:var(--bg-surface);flex:none"
    :class="cn(
      'peer inline-flex items-center justify-center gap-1.5 whitespace-nowrap transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50',
      props.class,
    )"
  >
    <CheckboxIndicator class="flex items-center justify-center">
      <slot>
        <Check style="width:12px;height:12px;color:var(--accent-ink)" />
      </slot>
    </CheckboxIndicator>
  </CheckboxRoot>
</template>
