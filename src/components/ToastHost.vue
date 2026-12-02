<script setup lang="ts">
import { useRouter } from 'vue-router'
import { useToastStore } from '../stores/toast'

const store = useToastStore()
const router = useRouter()

function onClick(runId?: string) {
  if (runId) router.push(`/runs/${runId}`)
}
</script>

<template>
  <Teleport to="body">
    <div class="toast-host" aria-live="polite">
      <TransitionGroup name="toast">
        <div
          v-for="t in store.items"
          :key="t.id"
          class="toast"
          :class="`toast--${t.kind}`"
          role="status"
          @click="onClick(t.runId)"
        >
          <span class="toast__icon">{{ t.kind === 'success' ? '✓' : t.kind === 'error' ? '✕' : 'ℹ' }}</span>
          <div class="toast__text">
            <div class="toast__title">{{ t.title }}</div>
            <div v-if="t.detail" class="toast__detail">{{ t.detail }}</div>
          </div>
          <button class="toast__close" @click.stop="store.dismiss(t.id)">✕</button>
        </div>
      </TransitionGroup>
    </div>
  </Teleport>
</template>

<style scoped>
.toast-host {
  position: fixed;
  top: calc(var(--titlebar-h) + var(--s-3));
  right: var(--s-5);
  z-index: 2000;
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
  width: 340px;
  max-width: calc(100vw - var(--s-8));
  pointer-events: none;
}
.toast {
  pointer-events: auto;
  display: flex;
  align-items: flex-start;
  gap: var(--s-3);
  padding: var(--s-3) var(--s-4);
  background: var(--bg-surface);
  border: 1px solid var(--border-default);
  border-radius: var(--r-md, 10px);
  box-shadow: 0 8px 24px rgba(0,0,0,.18);
  cursor: pointer;
}
.toast--success { border-left: 3px solid var(--success); }
.toast--error { border-left: 3px solid var(--danger); }
.toast--info { border-left: 3px solid var(--info); }
.toast__icon {
  flex: none;
  width: 20px; height: 20px;
  border-radius: 50%;
  display: grid; place-items: center;
  font-size: 11px; font-weight: 700;
  margin-top: 1px;
}
.toast--success .toast__icon { background: var(--success-weak); color: var(--success); }
.toast--error .toast__icon { background: var(--danger-weak); color: var(--danger); }
.toast--info .toast__icon { background: var(--info-weak); color: var(--info); }
.toast__text { flex: 1; min-width: 0; }
.toast__title { font-size: var(--t-sm); font-weight: 600; color: var(--text-primary); }
.toast__detail {
  font-family: var(--font-mono);
  font-size: var(--t-2xs);
  color: var(--text-secondary);
  margin-top: 2px;
  word-break: break-all;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.toast__close {
  flex: none;
  border: 0; background: none; cursor: pointer;
  color: var(--text-tertiary);
  font-size: var(--t-xs);
  padding: 2px 4px;
  border-radius: var(--r-sm, 6px);
}
.toast__close:hover { color: var(--text-primary); background: var(--bg-hover); }

.toast-enter-active, .toast-leave-active { transition: all .22s ease; }
.toast-enter-from { opacity: 0; transform: translateX(16px); }
.toast-leave-to { opacity: 0; transform: translateY(-6px); }
</style>
