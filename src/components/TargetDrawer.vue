<script setup lang="ts">
import { computed, ref } from 'vue'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import BuildConfigFields from './BuildConfigFields.vue'
import type { Server, Target, TargetBuildConfig } from '../types'

const ENV_PRESETS = ['test', 'preview', 'prod']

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
  effectiveText: string
  err?: string
  saving?: boolean
}>()

const emit = defineEmits<{
  (e: 'update:open', v: boolean): void
  (e: 'save'): void
  (e: 'preview'): void
}>()

const envCustom = ref(false)
const envSelectValue = computed(() => {
  const t = props.target
  if (!t) return 'test'
  const tag = (t.envTag ?? '') as string
  return !envCustom.value && ENV_PRESETS.includes(tag) ? tag : '__custom__'
})
function onEnvSelect(v: string) {
  const t = props.target
  if (!t) return
  if (v === '__custom__') {
    envCustom.value = true
    if (ENV_PRESETS.includes((t.envTag ?? '') as string)) t.envTag = ''
  } else {
    envCustom.value = false
    t.envTag = v
  }
}

function addPostCmd() {
  const t = props.target
  if (!t) return
  const list = t.postCommands ? [...t.postCommands] : []
  list.push({ id: crypto.randomUUID(), cmd: '', ignoreError: false, timeoutSec: 60 })
  t.postCommands = list
}
function removePostCmd(i: number) {
  const t = props.target
  if (!t?.postCommands) return
  t.postCommands = t.postCommands.filter((_, idx) => idx !== i)
}

const inheritLabel = computed(() => props.inherited.backupLocation === 'remote' ? '线上目标目录' : '本地版本库')
</script>

<template>
  <Teleport to="body">
    <div v-if="open && target" class="drawer-host">
      <div class="scrim" @click="emit('update:open', false)"></div>
      <div class="drawer">
        <div class="drawer__head">
          <div>
            <div class="drawer__title">{{ target.id ? '编辑目标' : '添加目标' }}</div>
            <div class="hint">只选服务器 + 填目录。主机和凭据在「服务器」页集中管理。</div>
          </div>
          <Button variant="ghost" size='icon-sm' @click="emit('update:open', false)">✕</Button>
        </div>
        <div class="drawer__body" style="display:flex;flex-direction:column;gap:var(--s-4)">
          <Alert v-if="err" variant="destructive"><AlertDescription>{{ err }}</AlertDescription></Alert>
          <label class="field"><span class="label">服务器</span>
            <Select v-model="target.serverId">
              <SelectTrigger class="w-full"><SelectValue placeholder="选择服务器" /></SelectTrigger>
              <SelectContent>
                <SelectItem value="" disabled>选择服务器</SelectItem>
                <SelectItem v-for="s in serverOptions" :key="s.id" :value="s.id">{{ s.name }} · {{ s.host }}:{{ s.port }}</SelectItem>
              </SelectContent>
            </Select>
            <span class="hint" v-if="!serverOptions.length">还没有服务器，先去「服务器」页新建。</span>
          </label>
          <label class="field"><span class="label">远端目录</span><Input class="mono" v-model="target.remoteDir" placeholder="/www/site-a" /></label>
          <label class="field"><span class="label">目标名称</span><Input v-model="target.name" placeholder="留空自动生成" /></label>
          <div class="field-row">
            <label class="field"><span class="label">环境标签</span>
              <div class="row row--gap">
                <Select :model-value="envSelectValue" @update:model-value="onEnvSelect">
                  <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
                  <SelectContent>
                    <SelectItem value="test">测试</SelectItem>
                    <SelectItem value="preview">预览</SelectItem>
                    <SelectItem value="prod">生产</SelectItem>
                    <SelectItem value="__custom__">自定义…</SelectItem>
                  </SelectContent>
                </Select>
                <Input v-if="envCustom" v-model="target.envTag" style="min-width:0" placeholder="如 staging / uat" />
              </div>
            </label>
            <label class="field"><span class="label">备份位置</span>
              <Select v-model="target.backupLocation">
                <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="">继承项目（{{ inheritLabel }}）</SelectItem>
                  <SelectItem value="local">本地版本库</SelectItem>
                  <SelectItem value="remote">线上目标目录</SelectItem>
                </SelectContent>
              </Select>
            </label>
          </div>
          <div class="hint">部署方式：产物直接解压到你填写的目标目录，不生成 releases / current 等额外目录；版本备份存到上面选择的本地版本库或线上目录。</div>
          <Alert v-if="target.envTag==='prod'"><AlertDescription>生产目标部署前会要求二次确认，并显示目标、目录和将执行的构建配置与后置命令。</AlertDescription></Alert>

          <div class="build-override">
            <div class="row row--between">
              <span class="label">构建配置（留空继承项目）</span>
              <Button variant="ghost" size='sm' @click="emit('preview')">预览生效命令</Button>
            </div>
            <label class="field" style="margin-top:var(--s-2)"><span class="label">安装</span>
              <Select v-model="editBuild.installMode">
                <SelectTrigger class="w-full"><SelectValue placeholder="" /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="inherit">继承项目（{{ inherited.runInstall ? '执行' : '跳过' }}）</SelectItem>
                  <SelectItem value="run">执行安装</SelectItem>
                  <SelectItem value="skip">跳过安装</SelectItem>
                </SelectContent>
              </Select>
            </label>
            <BuildConfigFields :config="editBuild" :options="buildOptions" :loading="loadingOptions" class="mt-2" />
            <div class="hint" style="margin-top:var(--s-2)">当前生效：<span class="mono">{{ effectiveText }}</span></div>
          </div>

          <div class="field">
            <div class="row row--between"><span class="label">后置命令</span><Button variant="ghost" size='sm' @click="addPostCmd">+ 添加</Button></div>
            <div v-for="(c,i) in target.postCommands" :key="c.id" style="display:grid;grid-template-columns:1fr auto auto auto;gap:var(--s-2);margin-top:var(--s-2);align-items:center">
              <Input class="mono" v-model="c.cmd" placeholder="pm2 restart app" />
              <Input class="mono" v-model.number="c.timeoutSec" style="width:76px" type="number" min="1" />
              <Checkbox v-model="c.ignoreError" class="scale-90">忽略失败</Checkbox>
              <Button variant="ghost" size='sm' @click="removePostCmd(i)">删</Button>
            </div>
          </div>
        </div>
        <div class="drawer__foot">
          <Button variant="ghost" size='default' @click="emit('update:open', false)">取消</Button>
          <Button size='default' class="grow" @click="emit('save')" :disabled="saving || !target.serverId || !target.remoteDir">{{ saving ? '保存中…' : '保存目标' }}</Button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.drawer-host { position:fixed; inset:0; z-index:60; display:flex; justify-content:flex-end; }
.scrim { position:absolute; inset:0; background:var(--bg-overlay); }
.drawer { position:relative; width:min(520px, 92vw); height:100%; background:var(--bg-elevated); border-left:1px solid var(--border-strong); box-shadow:var(--shadow-lg); display:flex; flex-direction:column; }
.drawer__head { display:flex; align-items:center; justify-content:space-between; padding:var(--s-4) var(--s-5); border-bottom:1px solid var(--border-subtle); flex:none; }
.drawer__title { font-size:var(--t-md); font-weight:600; }
.drawer__body { flex:1; overflow-y:auto; padding:var(--s-5); display:flex; flex-direction:column; gap:var(--s-5); }
.drawer__foot { flex:none; display:flex; gap:var(--s-3); padding:var(--s-4) var(--s-5); border-top:1px solid var(--border-subtle); }
.field { display:flex; flex-direction:column; gap:var(--s-2); }
.field-row { display:grid; grid-template-columns:1fr 1fr; gap:var(--s-4); }
.row--gap { display:flex; gap:var(--s-2); align-items:center; }
.row--between { display:flex; justify-content:space-between; align-items:center; }
.build-override { display:flex; flex-direction:column; padding:var(--s-3) var(--s-4); background:var(--bg-inset); border:1px solid var(--border-subtle); border-radius:var(--r-sm); }
.label { font-size:var(--t-sm); color:var(--text-secondary); font-weight:500; }
.hint { font-size:var(--t-xs); color:var(--text-tertiary); }
.mono { font-family:var(--font-mono); }
.mt-2 { margin-top:var(--s-2); }
</style>
