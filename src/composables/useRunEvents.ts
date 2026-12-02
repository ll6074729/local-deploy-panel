import { onScopeDispose } from 'vue'
import { api } from '../lib/api'
import type { LdpEvent } from '../types'

type Handler = (e: LdpEvent) => void

let unlistenSingleton: (() => void) | null = null
let handlerId = 0
const handlers = new Map<number, Handler>()

function ensureSingleton() {
  if (unlistenSingleton) return
  api.onRunEvent((e) => {
    for (const h of handlers.values()) {
      try { h(e) } catch (err) { console.error('[useRunEvents] handler error', err) }
    }
  }).then(un => { unlistenSingleton = un })
}

/**
 * 部署事件订阅：单例 listen，scope 卸载自动反注册（无泄漏）。
 * 全局 handler（App.vue）与页面 handler 共用一个事件源，不再重复刷新。
 */
export function useRunEvents(handler: Handler) {
  ensureSingleton()
  const id = ++handlerId
  handlers.set(id, handler)
  onScopeDispose(() => { handlers.delete(id) })
  return () => { handlers.delete(id) }
}

/** 页面级便捷订阅：只关心当前 runId 的事件 */
export function useRunEventsFor(runId: () => string, handler: Handler) {
  return useRunEvents((e) => {
    if (e.runId === runId()) handler(e)
  })
}
