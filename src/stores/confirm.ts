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
  /** 双重确认第二道的自定义正文（默认「真的要删除该项吗？此操作不可恢复。」） */
  doubleConfirmMessage?: string
  /** 双重确认第二道的确认按钮文案（默认「确认删除」） */
  doubleConfirmText?: string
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
      // 有自定义文案时直接用，避免出现「真的要删除该数据清除吗」这类病句
      message: o.doubleConfirmMessage || `真的要删除${subject}吗？此操作不可恢复。`,
      danger: true,
      confirmText: o.doubleConfirmText || '确认删除',
    })
  }

  function ok() { current.value?.resolve(true); current.value = null }
  function cancel() { current.value?.resolve(false); current.value = null }

  return { current, ask, ok, cancel }
})
