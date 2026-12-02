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
    const ttl = kind === 'error' ? 9000 : kind === 'success' ? 6000 : 4000
    window.setTimeout(() => dismiss(id), ttl)
    return id
  }

  function dismiss(id: number) {
    items.value = items.value.filter(t => t.id !== id)
  }

  return { items, push, dismiss }
})
