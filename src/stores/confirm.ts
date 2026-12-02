import { defineStore } from 'pinia'
import { ref } from 'vue'

export interface ConfirmOptions {
  title: string
  message?: string
  /** 危险操作：确认按钮为红色 */
  danger?: boolean
  confirmText?: string
  cancelText?: string
}

type Pending = ConfirmOptions & { resolve: (v: boolean) => void }

export const useConfirmStore = defineStore('confirm', () => {
  const current = ref<Pending | null>(null)

  function ask(o: ConfirmOptions): Promise<boolean> {
    return new Promise(resolve => { current.value = { ...o, resolve } })
  }
  function ok() { current.value?.resolve(true); current.value = null }
  function cancel() { current.value?.resolve(false); current.value = null }

  return { current, ask, ok, cancel }
})
