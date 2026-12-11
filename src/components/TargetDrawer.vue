<script setup lang="ts">
import { computed, ref } from 'vue'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import DrawerSheet from './DrawerSheet.vue'
import type { Server, Target, TargetBuildConfig } from '../types'

const ENV_PRESETS = ['prod', 'preview', 'test'] as const

const props = defineProps<{
  open: boolean
  /** 编辑中的目标对象（就地修改） */
  target: Partial<Target> | null
  /** 构建配置编辑对象（就地修改） */
  editBuild: TargetBuildConfig
  serverOptions: Server[]
  /** 项目默认值，用于占位提示与"继承项目"说明 */
  inherited: { runInstall: boolean; installCmd: string; buildCmd: string; artifactPath: string; backupLocation: string }
  buildOptions: { cmd: string; label: string; source: string }[]
  loadingOptions?: boolean
  monorepo?: boolean
  browseRoot?: string
  effectiveText: string
  err?: string
  saving?: boolean
}>()

const emit = defineEmits<{
  (e: 'update:open', v: boolean): void
  (e: 'save'): void
  (e: 'preview'): void
  (e: 'remove'): void
}>()

const tgt = computed(() => (props.open ? props.target : null))
const envCustom = ref(false)
function onEnvSelect(v: string) {
  const t = tgt.value
  if (!t) return
  if (v === '__custom__') {
    envCustom.value = true
    if ((ENV_PRESETS as readonly string[]).includes((t.envTag ?? '') as string)) t.envTag = ''
  } else {
    envCustom.value = false
    t.envTag = v
  }
}
const ENV_LABEL: Record<string, string> = { prod: '生产', preview: '预览', test: '测试' }
const envName = (e: string) => ENV_LABEL[e] || e
function pickEnv(e: string) {
  const t = tgt.value
  if (!t) return
  envCustom.value = false
  t.envTag = e
}
const isVersioned = computed(() => tgt.value?.deployMode !== 'overwrite')
function toggleVersioned() {
  const t = tgt.value
  if (!t) return
  t.deployMode = t.deployMode === 'overwrite' ? 'versioned' : 'overwrite'
}

function addPostCmd() {
  const t = tgt.value
  if (!t) return
  const list = t.postCommands ? [...t.postCommands] : []
  list.push({ id: crypto.randomUUID(), cmd: '', ignoreError: false, timeoutSec: 60 })
  t.postCommands = list
}
function removePostCmd(i: number) {
  const t = tgt.value
  if (!t?.postCommands) return
  t.postCommands = t.postCommands.filter((_, idx) => idx !== i)
}

const inheritLabel = computed(() => props.inherited.backupLocation === 'remote' ? '线上目标目录' : '本地版本库')
const actualPath = computed(() => {
  const t = tgt.value
  if (!t) return ''
  const dir = (t.remoteDir || '').replace(/\/$/, '')
  if (t.deployMode === 'overwrite') return dir
  return `${dir}/releases/<时间戳>`
})
</script>

<template>
  <DrawerSheet
    :open="open && !!target"
    :title="target?.id ? '编辑目标' : '添加目标'"
    hint="只选服务器 + 填目录。主机和凭据在「服务器」页集中管理。"
    width="460px"
    :busy="saving"
    :disabled="!tgt?.serverId || !tgt?.remoteDir"
    save-text="保存目标"
    :danger-text="target?.id ? '删除目标' : undefined"
    @update:open="emit('update:open', $event)"
    @save="emit('save')"
    @danger="emit('remove')"
  >
    <template v-if="tgt">
      <Alert v-if="err" variant="destructive"><AlertDescription>{{ err }}</AlertDescription></Alert>

      <label class="field"><span class="label">目标名称</span><Input v-model="tgt.name" placeholder="留空自动生成" /></label>

      <label class="field"><span class="label">服务器</span>
        <Select v-model="tgt.serverId">
          <SelectTrigger class="w-full"><SelectValue placeholder="选择服务器" /></SelectTrigger>
          <SelectContent>
            <SelectItem v-for="s in serverOptions" :key="s.id" :value="s.id">{{ s.name }} · {{ s.host }}:{{ s.port }}</SelectItem>
          </SelectContent>
        </Select>
        <span class="hint" v-if="!serverOptions.length">还没有服务器，先去「服务器」页新建。</span>
      </label>

      <label class="field"><span class="label">远端目录</span><Input class="mono" v-model="tgt.remoteDir" placeholder="/www/site-a" /></label>

      <div class="field">
        <span class="label">环境标签</span>
        <div class="seg">
          <button v-for="e in ENV_PRESETS" :key="e" type="button" class="seg__btn" :class="{ 'is-on': !envCustom && tgt.envTag === e }" @click="pickEnv(e)">{{ envName(e) }}</button>
          <button type="button" class="seg__btn" :class="{ 'is-on': envCustom }" @click="onEnvSelect('__custom__')">自定义</button>
        </div>
        <Input v-if="envCustom" v-model="tgt.envTag" style="margin-top:8px" placeholder="如 staging / uat" />
      </div>

      <div class="field">
        <div class="row--between">
          <span class="label">版本目录模式</span>
          <button type="button" class="switch" :class="{ 'is-on': isVersioned }" @click="toggleVersioned"><span></span></button>
        </div>
        <span class="hint">每次部署新建 releases/时间戳 目录，软链切换；关闭则直接覆盖远端目录。</span>
      </div>

      <div class="field"><span class="label">构建命令</span>
        <div class="inherit-wrap">
          <Input class="mono" v-model="editBuild.buildCmd" :placeholder="inherited.buildCmd || '如 pnpm build'" />
          <span v-if="!String(editBuild.buildCmd || '').trim()" class="inherit-tag">继承项目</span>
        </div>
      </div>
      <div class="field"><span class="label">产物目录</span>
        <div class="inherit-wrap">
          <Input class="mono" v-model="editBuild.artifactPath" :placeholder="inherited.artifactPath || 'dist'" />
          <span v-if="!String(editBuild.artifactPath || '').trim()" class="inherit-tag">继承项目</span>
        </div>
      </div>

      <details class="more">
        <summary class="more__sum">更多配置 <span class="hint">安装、备份位置、后置命令</span></summary>
        <div class="more__body">
          <div class="field-row">
            <label class="field"><span class="label">安装</span>
              <Select v-model="editBuild.installMode">
                <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="inherit">继承项目（{{ inherited.runInstall ? '执行' : '跳过' }}）</SelectItem>
                  <SelectItem value="run">执行安装</SelectItem>
                  <SelectItem value="skip">跳过安装</SelectItem>
                </SelectContent>
              </Select>
            </label>
            <label class="field"><span class="label">备份位置</span>
              <Select :model-value="tgt.backupLocation || '__inherit__'" @update:model-value="(v: any) => { if (tgt) tgt.backupLocation = v === '__inherit__' ? '' : v }">
                <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="__inherit__">继承项目（{{ inheritLabel }}）</SelectItem>
                  <SelectItem value="local">本地版本库</SelectItem>
                  <SelectItem value="remote">线上目标目录</SelectItem>
                </SelectContent>
              </Select>
            </label>
          </div>

          <div class="field">
            <div class="row--between"><span class="label">后置命令</span><button type="button" class="link" @click="addPostCmd">+ 添加</button></div>
            <div v-for="(c,i) in tgt.postCommands" :key="c.id" class="post-row">
              <Input class="mono" v-model="c.cmd" placeholder="pm2 restart app" />
              <Input class="mono post-row__t" v-model.number="c.timeoutSec" type="number" min="1" />
              <label class="chk"><Checkbox v-model="c.ignoreError" /><span>忽略失败</span></label>
              <button type="button" class="link link--danger" @click="removePostCmd(i)">删</button>
            </div>
          </div>

          <div class="hint">当前生效：<span class="mono">{{ effectiveText }}</span></div>
          <Button variant="ghost" size="sm" style="align-self:flex-start" @click="emit('preview')">预览生效命令</Button>
        </div>
      </details>

      <Alert v-if="tgt.envTag==='prod'"><AlertDescription>生产目标部署前会要求二次确认，并显示目标、目录和将执行的构建配置与后置命令。</AlertDescription></Alert>

      <div class="actual">
        <div class="actual__head"><span class="actual__k">实际路径</span><span class="actual__v mono">{{ isVersioned ? '<版本号>' : '当前时间戳' }}</span></div>
        <div class="actual__path mono">{{ actualPath }}</div>
        <div class="actual__desc">开启版本目录后，产物落在上面目录，<span class="mono">{{ tgt.remoteDir }}</span> 是指向最新版本的软链。</div>
      </div>
    </template>
  </DrawerSheet>
</template>

<style scoped>
.field { display:flex; flex-direction:column; gap:6px; }
.field-row { display:grid; grid-template-columns:1fr 1fr; gap:14px; }
.row--between { display:flex; gap:10px; align-items:center; justify-content:space-between; }
.label { font-size:var(--t-xs); color:var(--text-secondary); font-weight:500; }
.hint { font-size:var(--t-xs); color:var(--text-tertiary); line-height:1.5; }
.mono { font-family:var(--font-mono); }
.link { border:0; background:transparent; padding:0; font-family:inherit; font-size:var(--t-xs); color:var(--accent); cursor:pointer; }
.link--danger { color:var(--text-tertiary); }
.link--danger:hover { color:var(--danger); }
.seg { display:flex; gap:0; padding:3px; background:var(--bg-inset); border:1px solid var(--border-default); border-radius:var(--r-sm); }
.seg__btn { flex:1; height:26px; border:0; background:transparent; border-radius:4px; font-family:inherit; font-size:var(--t-xs); color:var(--text-tertiary); cursor:pointer; }
.seg__btn.is-on { background:var(--bg-surface); color:var(--text-primary); font-weight:600; box-shadow:0 1px 2px rgba(15,23,42,.08); }
.switch { width:34px; height:19px; border-radius:999px; border:1px solid var(--border-strong); background:var(--bg-inset); padding:0; cursor:pointer; position:relative; transition:background var(--dur-fast) var(--ease), border-color var(--dur-fast) var(--ease); flex:none; }
.switch span { position:absolute; top:2px; left:2px; width:13px; height:13px; border-radius:50%; background:var(--text-tertiary); transition:transform var(--dur-fast) var(--ease), background var(--dur-fast) var(--ease); }
.switch.is-on { background:var(--accent); border-color:var(--accent); }
.switch.is-on span { transform:translateX(15px); background:#fff; }
.inherit-wrap { position:relative; }
.inherit-wrap :deep(input) { padding-right:76px; }
.inherit-tag { position:absolute; right:8px; top:50%; transform:translateY(-50%); font-family:var(--font-mono); font-size:9px; color:var(--text-tertiary); background:var(--bg-inset); border:1px solid var(--border-subtle); border-radius:3px; padding:1px 5px; pointer-events:none; }
.more { border:1px solid var(--border-subtle); border-radius:var(--r-sm); background:var(--bg-inset); }
.more__sum { list-style:none; cursor:pointer; padding:10px 14px; font-size:var(--t-xs); color:var(--text-secondary); display:flex; gap:8px; align-items:center; }
.more__sum::-webkit-details-marker { display:none; }
.more__sum .hint { color:var(--text-disabled); }
.more__body { display:flex; flex-direction:column; gap:14px; padding:0 14px 14px; }
.post-row { display:grid; grid-template-columns:1fr 70px auto auto; gap:8px; align-items:center; margin-top:8px; }
.post-row__t { width:100%; }
.chk { display:flex; align-items:center; gap:5px; font-size:var(--t-xs); color:var(--text-secondary); cursor:pointer; white-space:nowrap; }
.actual { border-top:1px solid var(--border-subtle); padding-top:14px; display:flex; flex-direction:column; gap:5px; }
.actual__head { display:flex; align-items:center; justify-content:space-between; }
.actual__k { font-size:var(--t-xs); color:var(--text-secondary); font-weight:500; }
.actual__v { font-size:10px; color:var(--text-tertiary); }
.actual__path { font-size:11.5px; color:var(--text-primary); word-break:break-all; }
.actual__desc { font-size:10.5px; line-height:1.6; color:var(--text-tertiary); }
</style>
