<script setup lang="ts">
import { useConfirmStore } from '../stores/confirm'

const store = useConfirmStore()
</script>

<template>
  <Teleport to="body">
    <div v-if="store.current" class="overlay" style="z-index:1200" @click.self="store.cancel()">
      <div class="dialog" style="max-width:460px">
        <div class="dialog__head">
          <div class="dialog__title" :style="store.current.danger ? 'color:var(--danger)' : ''">{{ store.current.title }}</div>
        </div>
        <div class="dialog__body">
          <div v-if="store.current.message" style="white-space:pre-line;font-size:var(--t-sm);color:var(--text-secondary)">{{ store.current.message }}</div>
        </div>
        <div class="dialog__foot">
          <button class="btn btn--secondary" @click="store.cancel()">{{ store.current.cancelText || '取消' }}</button>
          <button
            class="btn"
            :class="store.current.danger ? 'btn--danger' : 'btn--primary'"
            @click="store.ok()"
          >{{ store.current.confirmText || '确认' }}</button>
        </div>
      </div>
    </div>
  </Teleport>
</template>
