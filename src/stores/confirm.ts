import { defineStore } from 'pinia'
import { ref } from 'vue'

export interface ConfirmOptions {
  title: string
  message?: string
  /** 危险操作：确认按钮为红色 */
  danger?: boolean
  confirmText?: string
  cancelText?: string
  /** 双重确认：第二道固定文案「再次确认 / 此操作不可恢复」 */
  doubleConfirm?: boolean
  /** doubleConfirm 第二道的标题主体（如「子项目」「目标」） */
  subject?: string
}

type Pending = ConfirmOptions & { resolve: (v: boolean) => void }

export const useConfirmStore = defineStore('confirm', () => {
  const current = ref<Pending | null>(null)

  function show(o: ConfirmOptions): Promise<boolean> {
    return new Promise(resolve => { current.value = { ...o, resolve } })
  }

  async function ask(o: ConfirmOptions): Promise<boolean> {
    if (!o.doubleConfirm) return show(o)
    const first = await show(o)
    if (!first) return false
    const subject = o.subject || '该项'
    return show({
      title: '再次确认',
      message: `真的要删除该${subject}吗？此操作不可恢复。`,
      danger: true,
      confirmText: '确认删除',
    })
  }

  function ok() { current.value?.resolve(true); current.value = null }
  function cancel() { current.value?.resolve(false); current.value = null }

  return { current, ask, ok, cancel }
})
