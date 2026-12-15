export type StackType = 'vue' | 'node' | 'php' | 'java' | 'unknown';
export type Confidence = 'high' | 'medium' | 'low';
export type EnvTag = 'test' | 'preview' | 'prod';
export type InstallMode = 'inherit' | 'run' | 'skip';

export interface TargetBuildConfig {
  installMode?: InstallMode;
  installCmd?: string;
  buildCmd?: string;
  artifactPath?: string;
  packageManager?: string;
  runInstall?: boolean;
}

export interface BuildOption {
  cmd: string;
  label: string;
  source: string;
  artifactPath?: string;
}
export type DeployMode = 'versioned' | 'overwrite';
export type AuthType = 'password' | 'key';
export type ReleaseStatus = 'AVAILABLE' | 'ROLLED_BACK' | 'DELETED' | 'MISSING';
export type RunType = 'deploy' | 'rollback';
export type RunStatus = 'CREATED'|'PRECHECK'|'BUILDING'|'PACKING'|'BACKUP'|'UPLOADING'|'SWITCHING'|'POST_ACTION'|'SUCCESS'|'FAILED'|'ABORTED';
export type StepStatus = 'pending'|'running'|'success'|'failed'|'skipped'|'aborted';

export interface InferField<T=string> { value: T; source: string; confidence: Confidence; customized: boolean; }
export type CandidateKind = 'app' | 'lib' | 'tool' | 'root';
export type CandidateRuntime = 'static' | 'server';
export interface InferCounts {
  workspaceMembers: number; apps: number; libraries: number; tools: number;
}
export interface InferResult {
  stack: StackType; confidence: Confidence; evidence: string[];
  layout?: 'single' | 'monorepo' | 'multi';
  candidates?: SubProjectCandidate[];
  /** monorepo 中被忽略的共享库 / 工具包（仅诊断用，界面不展示） */
  libraries?: SubProjectCandidate[];
  counts?: InferCounts;
  packageManager?: InferField; installCmd?: InferField; buildCmd?: InferField; artifactPath?: InferField;
  warnings: string[];
}

export interface SubProjectCandidate {
  path: string; name: string; stack: StackType; confidence: Confidence;
  manifest: string; artifactPath?: string;
  /** app = 可部署应用；root = 整个仓库；lib/tool 仅出现在 libraries 里 */
  kind?: CandidateKind;
  runtime?: CandidateRuntime;
  /** 识别依据 / 被忽略原因 */
  reason?: string;
}

export type BackupLocation = 'local' | 'remote';

export interface Project {
  id: string; name: string; rootPath: string; stackType: StackType;
  buildConfig: { installCmd: string; buildCmd: string; artifactPath: string; packageManager?: string; excludes?: string[]; runInstall?: boolean };
  backupLocation: BackupLocation;
  depStrategy: 'local' | 'remote'; toolPaths: Record<string,string>; inferResult?: InferResult; createdAt: number;
}

export interface Server {
  id: string; name: string; host: string; port: number; username: string;
  authType: AuthType; credentialRef: string; hostKeyFp?: string;
  lastTestAt?: number; lastTestOk?: boolean; createdAt: number;
}

export interface SubProject {
  id: string; projectId: string; path: string; name: string;
  stackType: StackType; buildConfig: TargetBuildConfig & Record<string, unknown>;
  inferResult?: InferResult; createdAt: number;
  /** 标记"这不是项目"：列表不显示，重扫描不复活 */
  ignored?: boolean;
}

export interface Target {
  id: string; projectId: string; serverId: string; name: string; remoteDir: string;
  deployMode: DeployMode; envTag: EnvTag | string; postCommands: PostCommand[]; buildConfig?: TargetBuildConfig;
  backupLocation?: '' | BackupLocation;
  /** 所属子项目（null/undefined 表示直接属于项目根目录） */
  subProjectId?: string | null;
  currentReleaseId?: string; lastDeployAt?: number; createdAt: number;
}

export interface PostCommand { id: string; cmd: string; ignoreError: boolean; timeoutSec: number; }

export interface Release {
  id: string; projectId: string; targetId: string; version: string; artifactPath: string;
  sizeBytes: number; status: ReleaseStatus; location?: BackupLocation; createdAt: number; deployRunId?: string;
}

export interface DeployRun {
  id: string; projectId: string; targetId: string; type: RunType;
  fromReleaseId?: string; toReleaseId?: string; releaseId?: string;
  status: RunStatus; currentStep?: StepKey; errorCode?: string; errorMessage?: string;
  startedAt: number; finishedAt?: number; logPath: string; steps: Record<StepKey, StepState>;
}

export type StepKey = 'precheck'|'build'|'pack'|'backup'|'upload'|'switch'|'postAction'|'done';
export interface StepState { status: StepStatus; elapsedMs?: number; message?: string; }

export interface Settings {
  keepReleases: number; logKeepDays: number; diskThresholdGb: number;
  releaseDir: string; autoCleanup: boolean;
}

/** 后端返回的真实平台信息（界面不再写死 macOS / Apple Silicon） */
export interface PlatformInfo {
  /** std::env::consts::OS：macos / windows / linux */
  os: string;
  /** std::env::consts::ARCH：aarch64 / x86_64 ... */
  arch: string;
  appDir: string;
}

/** 部署前构建命令预检结果（只包含“脚本明显不存在”的目标） */
export interface BuildWarning {
  targetId: string;
  targetName: string;
  message: string;
}

export interface LdpEvent {
  ts: number; type: 'step'|'log'|'progress'|'result'|'error';
  runId: string; step?: StepKey; status?: StepStatus | RunStatus;
  message?: string; log?: string; level?: 'info'|'warn'|'error';
  progress?: { current: number; total: number; bytes?: number; bytesPerSec?: number };
  elapsedMs?: number; errorCode?: string; releaseId?: string;
  mode?: RunType; fromReleaseId?: string; toReleaseId?: string;
}
