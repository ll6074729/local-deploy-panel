/** 全局共用的格式化与映射函数——环境标签/运行状态的唯一真源。 */

export function fmtBytes(n: number): string {
  if (n < 1024) return `${n} B`
  if (n < 1048576) return `${(n / 1024).toFixed(1)} KB`
  if (n < 1073741824) return `${(n / 1048576).toFixed(1)} MB`
  return `${(n / 1073741824).toFixed(2)} GB`
}

const pad = (x: number) => String(x).padStart(2, '0')

/** 完整时间：yyyy-MM-dd HH:mm */
export function fmtTime(ts?: number): string {
  if (!ts) return '-'
  const d = new Date(ts)
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`
}

/** 短时间：MM-dd HH:mm（列表用） */
export function fmtTimeShort(ts: number): string {
  const d = new Date(ts)
  return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`
}

export function fmtMs(ms?: number): string {
  if (ms == null) return ''
  const s = ms / 1000
  return s < 60 ? `${s.toFixed(1)}s` : `${Math.floor(s / 60)}m ${Math.round(s % 60)}s`
}

export interface EnvTagMeta {
  /** 简短标签：生产/测试/预览（自定义标签原样返回） */
  label: string
  /** shadcn Badge variant */
  variant: 'warning' | 'info' | 'success' | 'secondary'
  /** 完整标签：生产环境/测试环境/预览环境 */
  fullLabel: string
  /** 运行页 env--xxx 样式类 */
  cls: string
}

export function envTagMeta(tag?: string): EnvTagMeta {
  const t = (tag || '').toLowerCase()
  if (t === 'prod') return { label: '生产', variant: 'warning', fullLabel: '生产环境', cls: 'env--prod' }
  if (t === 'preview') return { label: '预览', variant: 'info', fullLabel: '预览环境', cls: 'env--preview' }
  if (t === 'test') return { label: '测试', variant: 'success', fullLabel: '测试环境', cls: 'env--test' }
  if (['stage', 'staging'].includes(t)) return { label: '预发布', variant: 'warning', fullLabel: '预发布环境', cls: 'env--stage' }
  if (t) return { label: tag || '', variant: 'secondary', fullLabel: tag || '', cls: 'env--other' }
  return { label: '测试', variant: 'secondary', fullLabel: '未标注环境', cls: 'env--other' }
}

export interface RunStatusMeta {
  t: string
  variant: 'success' | 'destructive' | 'warning' | 'accent'
}

/** 部署/回滚运行状态 → 徽标文案与变体（合并两套重复映射） */
export function runStatusMeta(status?: string, isRollback = false): RunStatusMeta {
  if (status === 'SUCCESS') return { t: isRollback ? '已回滚' : '已成功', variant: 'success' }
  if (status === 'FAILED') return { t: '已失败', variant: 'destructive' }
  if (status === 'ABORTED') return { t: '已中止', variant: 'warning' }
  return { t: '进行中', variant: 'accent' }
}

/** 运行页记录弹窗/详情用：时间/类型/状态行 */
export function runTypeLabel(type?: string): string {
  return type === 'rollback' ? '回滚' : '部署'
}

export function joinRel(root: string, rel: string): string {
  return `${root.replace(/\/+$/, '')}/${rel.replace(/^\/+|\/+$/g, '')}`
}

/** 后端平台信息 → 界面文案（如「macOS · Apple Silicon」「Linux · x64」） */
export function platformLabel(os?: string, arch?: string): string {
  if (!os) return ''
  const osLabel = ({ macos: 'macOS', windows: 'Windows', linux: 'Linux' } as Record<string, string>)[os] || os
  if (!arch) return osLabel
  const archMap: Record<string, string> = os === 'macos'
    ? { aarch64: 'Apple Silicon', x86_64: 'Intel' }
    : { aarch64: 'arm64', x86_64: 'x64' }
  return `${osLabel} · ${archMap[arch] || arch}`
}
