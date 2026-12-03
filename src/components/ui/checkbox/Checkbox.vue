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
  <!-- 根元素随内容伸缩：方块是内部的 cb-box，文字在方块旁，不会被裁切 -->
  <CheckboxRoot
    v-bind="delegatedProps"
    :class="cn(
      'ldp-cb peer inline-flex items-center gap-2 cursor-pointer text-sm select-none focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-50',
      props.class,
    )"
  >
    <span class="ldp-cb__box">
      <CheckboxIndicator class="ldp-cb__indicator">
        <slot>
          <Check class="ldp-cb__check" />
        </slot>
      </CheckboxIndicator>
    </span>
    <slot />
  </CheckboxRoot>
</template>

<style>
.ldp-cb__box {
  width: 16px;
  height: 16px;
  flex: none;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--border-strong);
  border-radius: 4px;
  background: var(--bg-surface);
  transition: background .15s, border-color .15s;
}
.ldp-cb[data-state='checked'] .ldp-cb__box {
  background: var(--accent);
  border-color: var(--accent);
}
.ldp-cb__indicator { display: flex; align-items: center; justify-content: center; width: 100%; height: 100%; }
.ldp-cb__check { width: 12px; height: 12px; color: var(--accent-ink); }
.ldp-cb:hover .ldp-cb__box { border-color: var(--accent); }
</style>
