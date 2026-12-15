import { defineStore } from 'pinia'
import { ref } from 'vue'

export interface Toast {
  id: number
  kind: 'success' | 'error' | 'info'
  title: string
  detail?: string
  /** 关联的运行记录，点击可跳转 */
  runId?: string
}

/** 自动消失时长（毫秒）；失败提示也自动消失，避免弹窗堆叠残留 */
const TTL: Record<Toast['kind'], number> = { success: 6000, info: 4000, error: 10000 }
const MAX_ITEMS = 4

let seq = 0
const timers = new Map<number, number>()

export const useToastStore = defineStore('toast', () => {
  const items = ref<Toast[]>([])

  function armTimer(id: number, kind: Toast['kind']) {
    const prev = timers.get(id)
    if (prev) window.clearTimeout(prev)
    const ttl = TTL[kind]
    if (ttl > 0) timers.set(id, window.setTimeout(() => dismiss(id), ttl))
  }

  function push(kind: Toast['kind'], title: string, detail?: string, runId?: string) {
    // 同一条提示（同类型 + 同标题 + 同内容 + 同运行）只保留一条，并刷新计时。
    // 后端重复上报 / 连续相同失败不会堆成一叠卡片。
    const dup = items.value.find(t => t.kind === kind && t.title === title && (t.detail || '') === (detail || '') && t.runId === runId)
    if (dup) {
      armTimer(dup.id, kind)
      return dup.id
    }
    const id = ++seq
    items.value.push({ id, kind, title, detail, runId })
    while (items.value.length > MAX_ITEMS) {
      const removed = items.value.shift()
      if (removed) {
        const t = timers.get(removed.id)
        if (t) { window.clearTimeout(t); timers.delete(removed.id) }
      }
    }
    armTimer(id, kind)
    return id
  }

  function dismiss(id: number) {
    const t = timers.get(id)
    if (t) { window.clearTimeout(t); timers.delete(id) }
    items.value = items.value.filter(x => x.id !== id)
  }

  return { items, push, dismiss }
})
