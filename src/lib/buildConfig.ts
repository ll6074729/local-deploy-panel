import type { Project, SubProject, Target, TargetBuildConfig } from '../types'

export interface EffectiveBuild {
  runInstall: boolean
  installCmd: string
  buildCmd: string
  artifactPath: string
}

const nonEmpty = (v: string | undefined) => {
  const s = (v || '').trim()
  return s || undefined
}

/**
 * 构建配置三级合并：项目 → 子项目 → 目标（与后端 models.rs effective_build 语义一致）。
 * 目标非空才覆盖；installMode inherit 时向上继承。
 */
export function mergeBuildConfig(
  project: Project | null | undefined,
  sub?: SubProject | null,
  target?: Target | null,
): EffectiveBuild {
  const pbc = (project?.buildConfig || {}) as TargetBuildConfig & Record<string, unknown>
  const sbc = (sub?.buildConfig || {}) as TargetBuildConfig & Record<string, unknown>
  const tbc = (target?.buildConfig || {}) as TargetBuildConfig & Record<string, unknown>

  const modeOf = (c: TargetBuildConfig) => c.installMode || 'inherit'
  const tMode = modeOf(tbc)
  const sMode = modeOf(sbc)
  const subFlag = typeof sbc.runInstall === 'boolean' ? sbc.runInstall : undefined
  // 优先级与后端 models.rs::effective_build 一致：
  // 目标 installMode → 子项目 installMode → 子项目 runInstall（显式）→ 项目 runInstall
  const runInstall = tMode === 'run' ? true
    : tMode === 'skip' ? false
    : sMode === 'run' ? true
    : sMode === 'skip' ? false
    : subFlag !== undefined ? subFlag
    : pbc.runInstall !== false

  const pick = (k: keyof TargetBuildConfig) =>
    nonEmpty(tbc[k] as string) ?? nonEmpty(sbc[k] as string) ?? nonEmpty(pbc[k] as string) ?? ''

  return {
    runInstall,
    installCmd: pick('installCmd'),
    buildCmd: pick('buildCmd'),
    artifactPath: pick('artifactPath'),
  }
}
