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

let seq = 0

export const useToastStore = defineStore('toast', () => {
  const items = ref<Toast[]>([])

  function push(kind: Toast['kind'], title: string, detail?: string, runId?: string) {
    const id = ++seq
    items.value.push({ id, kind, title, detail, runId })
    if (items.value.length > 4) items.value.shift()
    // 失败提示不自动消失，需手动关闭（设计规范）
    const ttl = kind === 'error' ? 0 : kind === 'success' ? 6000 : 4000
    if (ttl > 0) window.setTimeout(() => dismiss(id), ttl)
    return id
  }

  function dismiss(id: number) {
    items.value = items.value.filter(t => t.id !== id)
  }

  return { items, push, dismiss }
})
