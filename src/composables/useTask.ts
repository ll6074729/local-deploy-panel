import { ref } from 'vue'

/**
 * 异步任务三件套（busy / err / run）的统一封装。
 * 配合 api.call() 的错误归一，err 永远是 Error 实例。
 */
export function useTask() {
  const busy = ref(false)
  const err = ref<string>('')

  async function run<T>(fn: () => Promise<T>, opts?: { toast?: (e: Error) => void }): Promise<T | undefined> {
    busy.value = true
    err.value = ''
    try {
      return await fn()
    } catch (e) {
      const error = e instanceof Error ? e : new Error(String(e))
      err.value = error.message
      opts?.toast?.(error)
      return undefined
    } finally {
      busy.value = false
    }
  }

  return { busy, err, run }
}
