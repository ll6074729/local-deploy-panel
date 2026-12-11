<script setup lang="ts">
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Input } from '@/components/ui/input'
import { Button } from '@/components/ui/button'
import { computed, ref } from 'vue'
import { useAppStore } from '../stores/app'
import { useConfirmStore } from '../stores/confirm'
import DrawerSheet from '@/components/DrawerSheet.vue'
import PageHeader from '@/components/PageHeader.vue'
import { fmtTime, fmtTimeShort } from '@/lib/format'
import { api } from '../lib/api'
import type { Server } from '../types'

const store = useAppStore(); const ask = useConfirmStore()
const refCount = (sid: string) => store.targets.filter(t => t.serverId === sid).length
const connectedCount = computed(() => store.servers.filter(s => s.lastTestOk).length)
const fpServers = computed(() => store.servers.filter(s => s.hostKeyFp))
const testedServers = computed(() => store.servers.filter(s => s.lastTestAt).sort((a, b) => (b.lastTestAt || 0) - (a.lastTestAt || 0)))
const lastTest = computed(() => testedServers.value[0])
const shortFp = (fp?: string) => fp ? (fp.length > 24 ? fp.slice(0, 14) + '…' + fp.slice(-6) : fp) : ''
const selectedId = ref('')
const selected = computed<Server | undefined>(() => store.serverById[selectedId.value] || store.servers[0])
const hostSlug = (s?: Server) => (s?.name || 'host').toLowerCase().replace(/[^a-z0-9]+/g, '-')
const authLabel = (s?: Server) => s?.authType === 'key' ? 'SSH 密钥' : '密码'
const diagRows = computed(() => {
  const s = selected.value
  if (!s) return []
  return [
    { k: 'TCP 直连', v: `${s.host}:${s.port}`, ok: !!s.lastTestOk },
    { k: 'SSH 认证', v: `${s.username} · ${authLabel(s)}`, ok: !!s.lastTestOk },
    { k: '主机指纹', v: s.hostKeyFp ? shortFp(s.hostKeyFp) : '未记录', ok: !!s.hostKeyFp },
    { k: '凭据引用', v: s.credentialRef ? '已存系统钥匙串' : '未设置', ok: !!s.credentialRef },
  ]
})
const show = ref(false)
const form = ref<Partial<Server> & { credential?: string }>({ name:'', host:'', port:22, username:'', authType:'key', credentialRef:'' })
const testing = ref<string | null>(null)
const testMsg = ref<Record<string,string>>({})

function open(s?: Server) {
  saveErr.value = ''
  form.value = s ? { ...s, credential:'' } : { name:'', host:'', port:22, username:'deploy', authType:'key', credentialRef:'', credential:'' }
  show.value = true
}
const saving = ref(false)
const saveErr = ref('')
async function save() {
  saveErr.value = ''
  saving.value = true
  try {
    const { credential, ...server } = form.value
    await api.saveServer(server, credential)
    show.value = false
    await store.refreshServers()
  } catch (e:any) {
    saveErr.value = String(e?.message || e)
  } finally { saving.value = false }
}
const pageErr = ref('')
const testAllBusy = ref(false)
async function testAll() {
  testAllBusy.value = true
  pageErr.value = ''
  try { for (const s of store.servers) await test(s) }
  finally { testAllBusy.value = false }
}
async function remove(s: Server) {
  pageErr.value = ''
  try {
    const refs = await api.getServerRefs(s.id)
    if (refs.length) { pageErr.value = `该服务器被 ${refs.length} 个目标引用，不能删除：` + refs.map(r=>`${r.projectName} / ${r.targetName}`).join('、'); return }
    if (!await ask.ask({ title: `删除服务器「${s.name}」？`, message: '保存的凭据也会一并清理。', danger: true, confirmText: '删除' })) return
    await api.deleteServer(s.id)
    await store.refreshServers()
  } catch (e:any) { pageErr.value = String(e?.message || e) }
}
async function test(s: Server) {
  testing.value = s.id; pageErr.value = ''
  try {
    const r = await api.testServer(s.id)
    testMsg.value[s.id] = r.ok ? `连接成功${r.fingerprint ? ' · '+r.fingerprint : ''}` : r.message
    if (!r.ok) pageErr.value = r.message
    await store.refreshServers()
  } catch(e:any){ pageErr.value = String(e?.message || e) }
  finally { testing.value = null }
}
</script>

<template>
  <div>
    <div class="body">
      <PageHeader kicker="SERVERS" section="远程主机" title="服务器" subtitle="地址和凭证只配一次。之后给任何项目添加目标，只需选服务器 + 填目录。">
        <template #badge><span class="count-pill">{{ String(store.servers.length).padStart(2, '0') }}</span></template>
        <template #actions><Button size='sm' @click="open()">+ 添加服务器</Button></template>
        <template #aside><span class="head-note">凭证存系统钥匙串，不写入数据库</span></template>
      </PageHeader>
      <Alert v-if="pageErr" variant="destructive" class="mb-4"><AlertDescription>{{ pageErr }}</AlertDescription></Alert>

      <div v-if="!store.servers.length" class="empty"><div class="empty__icon">▦</div><div class="empty__title">还没有服务器</div><div class="empty__desc">先添加一台服务器，项目目标才能引用它。</div><Button size='default' @click="open()">+ 添加服务器</Button></div>

      <div v-else class="srv-cols">
        <div class="srv-left">
          <div class="srv-list">
            <div v-for="s in store.servers" :key="s.id" class="srv" :class="{ 'is-on': selected?.id === s.id }" @click="selectedId = s.id">
              <div class="srv__main">
                <div class="srv__id">
                  <span class="srv__name">{{ s.name }}</span>
                  <span class="status-dot" :class="s.lastTestOk ? 'status-dot--ok' : 'status-dot--off'">{{ s.lastTestOk ? '已连接' : '未验证' }}</span>
                  <span class="srv__refs mono">{{ refCount(s.id) }} 个目标引用</span>
                  <span v-if="!s.lastTestAt" class="srv__never">· 从未测试</span>
                </div>
                <div class="srv__host mono">{{ s.host }}:{{ s.port }}</div>
                <div class="srv__meta">
                  <span>{{ s.username }}</span><span class="sep">·</span>
                  <span>{{ authLabel(s) }}</span><span class="sep">·</span>
                  <span class="mono">{{ s.credentialRef ? '凭据已存钥匙串' : '未设置凭据' }}</span>
                  <template v-if="s.lastTestAt"><span class="sep">·</span><span>上次测试 {{ fmtTimeShort(s.lastTestAt) }}</span></template>
                </div>
                <div v-if="testMsg[s.id]" class="srv__msg">{{ testMsg[s.id] }}</div>
              </div>
              <div class="srv__acts" @click.stop>
                <button class="btn btn--ghost btn--sm" @click="test(s)" :disabled="testing===s.id">{{ testing===s.id?'测试中…':'测试连接' }}</button>
                <button class="btn btn--soft btn--sm" @click="open(s)">编辑</button>
                <button class="btn btn--ghost btn--sm row-del" @click="remove(s)">删除</button>
              </div>
            </div>
            <button class="srv-add" @click="open()">+ 添加一台服务器，或从 ~/.ssh/config 导入</button>
          </div>

          <div class="note-card">
            <div class="note-card__row">
              <span class="mono note-card__k">凭据</span>
              <span>私钥与密码只写入 macOS 钥匙串，数据库里仅保存引用。</span>
            </div>
            <div class="note-card__row">
              <span class="mono note-card__k">引用</span>
              <span>仍有部署目标引用的服务器无法删除；删除也不动远端目录。</span>
            </div>
          </div>

          <div class="ref-card">
            <div class="ref-card__main">
              <div class="rail-label">REFERENCE <em>/ 这些都走系统 ssh，配置照常有效</em></div>
              <p class="ref-card__p">LDP 不自己实现 SSH，直接调用系统 ssh / rsync。所以 ~/.ssh/config 里的 Host 别名、跳板机、ProxyCommand 都能用。</p>
              <p class="ref-card__p faint">前提：本机能免密登录，且 rsync 版本 ≥ 3.1</p>
            </div>
            <pre class="ref-code mono">Host {{ hostSlug(selected) }}
  HostName {{ selected?.host || '203.0.113.10' }}
  User {{ selected?.username || 'deploy' }}
  IdentityFile ~/.ssh/id_ed25519
  ServerAliveInterval 30</pre>
          </div>

          <div class="health-strip">
            <span class="health-strip__dot"></span>
            <span class="mono health-strip__k">HEALTH</span>
            <span>{{ store.servers.length }} 台服务器 · {{ connectedCount }} 台已连接 · {{ store.servers.length - connectedCount }} 台未验证<template v-if="lastTest"> · 上次批量测试 {{ fmtTimeShort(lastTest.lastTestAt!) }}</template></span>
            <span class="grow"></span>
            <button class="health-strip__go" :disabled="testAllBusy" @click="testAll">{{ testAllBusy ? '测试中…' : '全部测试' }} <span>›</span></button>
          </div>
        </div>

        <aside class="srv-rail">
          <div class="rail-card diag">
            <div class="rail-head">
              <span class="rail-label">DIAGNOSTICS <em>/ 连接诊断</em></span>
              <span class="rail-more">{{ selected?.name || '—' }}</span>
            </div>
            <div class="diag-meta mono">
              <template v-if="lastTest">上次测试 {{ fmtTime(lastTest.lastTestAt) }}<template v-if="lastTest.lastTestOk"> · 通过</template></template>
              <template v-else>尚无测试记录</template>
            </div>
            <div v-for="r in diagRows" :key="r.k" class="diag-row">
              <span class="diag-row__k">{{ r.k }}</span>
              <span class="diag-row__v">{{ r.v }}</span>
              <span class="diag-row__s" :class="r.ok ? 'is-ok' : 'is-off'">{{ r.ok ? '✓' : '—' }}</span>
            </div>
            <button class="btn btn--outline btn--sm diag-btn" :disabled="!selected || testing===selected.id" @click="selected && test(selected)">{{ selected && testing===selected.id ? '测试中…' : '重新测试连接' }}</button>
          </div>

          <div class="rail-card kh">
            <div class="rail-head">
              <span class="rail-label">KNOWN HOSTS <em>/ 已信任指纹</em></span>
            </div>
            <div v-if="!fpServers.length" class="kh-empty">首次连接后自动记录指纹。</div>
            <div v-for="s in store.servers" :key="s.id" class="kh-row">
              <span class="kh-host mono">{{ s.host }}</span>
              <span class="kh-fp mono">{{ s.hostKeyFp ? shortFp(s.hostKeyFp) : '未信任' }}</span>
              <span v-if="s.hostKeyFp" class="kh-ok">✓</span>
              <span v-else class="kh-warn">首次连接会提示</span>
            </div>
            <div class="kh-note">首次连接会把主机指纹存入 known_hosts，之后指纹变化会直接拦截。</div>
          </div>
        </aside>
      </div>
    </div>

    <DrawerSheet
      :open="show"
      :title="form.id ? '编辑服务器' : '添加服务器'"
      hint="地址和凭据只配一次，之后给项目添加目标直接选它。"
      width="420px"
      :busy="saving"
      :disabled="!form.name || !form.host || !form.username"
      save-text="保存服务器"
      cancel-text=""
      @update:open="show = $event"
      @save="save"
    >
      <template #foot-extra>
        <Button v-if="form.id" variant="outline" size='sm' :disabled="testing===form.id" @click="test(store.serverById[form.id!])">{{ testing===form.id ? '测试中…' : '测试连接' }}</Button>
        <span v-else class="hint">保存后可测试连接</span>
      </template>
          <Alert v-if="saveErr" variant="destructive"><AlertDescription>{{ saveErr }}</AlertDescription></Alert>
          <label class="field"><span class="label">名称</span><Input v-model="form.name" placeholder="生产机 A" /></label>
          <div class="field-row">
            <label class="field"><span class="label">地址</span><Input class="mono" v-model="form.host" placeholder="10.0.0.1" /></label>
            <label class="field field--port"><span class="label">端口</span><Input class="mono" v-model.number="form.port" type="number" /></label>
          </div>
          <label class="field"><span class="label">用户名</span><Input class="mono" v-model="form.username" /></label>
          <div class="field"><span class="label">认证方式</span>
            <div class="seg">
              <button type="button" class="seg__btn" :class="{ 'is-on': form.authType==='key' }" @click="form.authType='key'">SSH 密钥</button>
              <button type="button" class="seg__btn" :class="{ 'is-on': form.authType==='password' }" @click="form.authType='password'">密码</button>
            </div>
          </div>
          <label class="field"><span class="label">{{ form.authType==='key' ? '私钥路径' : '密码' }}</span>
            <Input class="mono" v-model="form.credential" :type="form.authType==='password' ? 'password' : 'text'" autocomplete="off" :placeholder="form.authType==='key'?'~/.ssh/id_ed25519 / 粘贴私钥':'输入密码'" />
          </label>
          <div class="hint">留空则用默认密钥；也可直接粘贴私钥内容。私钥与密码只写入系统钥匙串，不进数据库。{{ form.authType==='password' ? ' 密码认证直接使用系统 OpenSSH，无需安装 sshpass。' : '' }}</div>
          <div v-if="form.id && testMsg[form.id]" class="hint">{{ testMsg[form.id] }}</div>
    </DrawerSheet>
  </div>
</template>

<style scoped>
.body { padding: 26px var(--s-9) 22px; display:flex; flex-direction:column; min-height:100%; }
.head-note { font-size:var(--t-2xs); color:var(--text-tertiary); }
.grow { flex:1; }
.srv-cols { display:grid; grid-template-columns:minmax(0,1fr) 360px; gap:20px; align-items:start; }
.srv-left { display:flex; flex-direction:column; gap:16px; min-width:0; }
.srv-list { display:flex; flex-direction:column; }
.srv { display:flex; align-items:flex-start; gap:16px; padding:16px 20px; background:var(--bg-surface); border:1px solid var(--border-default); border-bottom:none; cursor:pointer; transition:background var(--dur-fast) var(--ease); }
.srv:first-child { border-radius:var(--r-md) var(--r-md) 0 0; }
.srv:last-of-type { border-bottom:1px solid var(--border-default); border-radius:0 0 var(--r-md) var(--r-md); }
.srv:hover { background:var(--bg-inset); }
.srv.is-on { background:var(--bg-inset); }
.srv__main { flex:1; min-width:0; }
.srv__id { display:flex; align-items:center; gap:10px; flex-wrap:wrap; }
.srv__name { font-size:var(--t-base); font-weight:600; color:var(--text-primary); }
.srv__refs { font-size:var(--t-2xs); color:var(--text-tertiary); }
.srv__never { font-size:var(--t-2xs); color:var(--text-disabled); }
.srv__host { margin-top:5px; font-size:var(--t-md); color:var(--text-primary); letter-spacing:-.01em; }
.srv__meta { display:flex; flex-wrap:wrap; align-items:center; gap:6px; margin-top:6px; font-size:var(--t-2xs); color:var(--text-tertiary); }
.srv__meta .sep { color:var(--text-disabled); }
.srv__msg { margin-top:6px; font-size:var(--t-2xs); color:var(--text-secondary); }
.srv__acts { display:flex; align-items:center; gap:2px; flex:none; }
.row-del { opacity:0; transition:opacity var(--dur-fast) var(--ease); }
.srv:hover .row-del { opacity:1; }
.srv-add { display:flex; align-items:center; justify-content:center; height:48px; margin-top:10px; border:1px dashed var(--border-default); border-radius:var(--r-md); background:transparent; font-family:inherit; font-size:var(--t-xs); color:var(--text-tertiary); cursor:pointer; transition:border-color var(--dur-fast) var(--ease), color var(--dur-fast) var(--ease); }
.srv-add:hover { border-color:var(--accent-border); color:var(--accent); }
.note-card { display:grid; grid-template-columns:1fr 1fr; gap:0; background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); padding:4px 20px; }
.note-card__row { display:flex; gap:16px; padding:12px 0; font-size:var(--t-xs); line-height:1.55; color:var(--text-secondary); }
.note-card__row + .note-card__row { border-left:1px solid var(--border-subtle); padding-left:20px; margin-left:20px; }
.note-card__k { flex:none; width:24px; color:var(--accent); font-size:var(--t-2xs); }
.ref-card { display:grid; grid-template-columns:minmax(0,1fr) 300px; gap:24px; background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); padding:16px 20px; }
.ref-card__p { margin:10px 0 0; font-size:var(--t-xs); line-height:1.7; color:var(--text-secondary); }
.ref-card__p.faint { margin-top:6px; color:var(--text-tertiary); }
.ref-code { margin:0; padding:12px 14px; border-radius:var(--r-sm); background:var(--bg-inset); font-size:var(--t-2xs); line-height:1.75; color:var(--text-secondary); overflow:auto; }
.health-strip { display:flex; align-items:center; gap:8px; padding:12px 18px; }
.health-strip__dot { width:6px; height:6px; border-radius:50%; background:var(--success); flex:none; }
.health-strip__k { font-size:10px; letter-spacing:.08em; color:var(--accent); }
.health-strip__go { flex:none; border:0; background:transparent; font-family:inherit; font-size:var(--t-xs); color:var(--accent); cursor:pointer; }
.health-strip__go:hover { color:var(--accent-hover); }
.health-strip__go span { color:var(--text-tertiary); }
.srv-rail { display:flex; flex-direction:column; gap:16px; }
.rail-card { background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); padding:16px 18px; }
.rail-head { display:flex; align-items:center; justify-content:space-between; gap:8px; }
.rail-label { font-family:var(--font-mono); font-size:10px; letter-spacing:.06em; color:var(--text-secondary); }
.rail-label em { font-style:normal; color:var(--text-tertiary); }
.rail-more { font-size:var(--t-2xs); color:var(--text-tertiary); }
.diag-meta { margin-top:12px; font-size:var(--t-2xs); color:var(--text-tertiary); }
.diag-row { display:flex; align-items:center; gap:12px; padding:9px 0; border-bottom:1px solid var(--border-subtle); font-size:var(--t-xs); }
.diag-row:first-of-type { border-top:1px solid var(--border-subtle); margin-top:10px; }
.diag-row__k { flex:none; width:70px; color:var(--text-secondary); }
.diag-row__v { flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; color:var(--text-tertiary); }
.diag-row__s { flex:none; font-size:11px; }
.diag-row__s.is-ok { color:var(--success); }
.diag-row__s.is-off { color:var(--text-disabled); }
.diag-btn { width:100%; margin-top:14px; justify-content:center; }
.kh-row { display:flex; align-items:center; gap:10px; padding:9px 0; border-bottom:1px solid var(--border-subtle); font-size:var(--t-xs); }
.kh-row:last-of-type { border-bottom:none; }
.kh-host { flex:none; width:110px; color:var(--text-primary); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.kh-fp { flex:1; min-width:0; color:var(--text-tertiary); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.kh-ok { color:var(--success); font-size:11px; }
.kh-warn { color:var(--warning); font-size:var(--t-2xs); }
.kh-empty { padding:14px 0; font-size:var(--t-xs); color:var(--text-tertiary); }
.kh-note { margin-top:10px; font-size:var(--t-2xs); line-height:1.6; color:var(--text-disabled); }
.statusbar { display:flex; align-items:center; gap:var(--s-2); margin-top:auto; padding-top:22px; font-size:var(--t-2xs); color:var(--text-disabled); }
.field { display:flex; flex-direction:column; gap:var(--s-2); } .field-row { display:grid; grid-template-columns:1fr 90px; gap:12px; }
.seg { display:flex; gap:0; padding:3px; background:var(--bg-inset); border:1px solid var(--border-default); border-radius:var(--r-sm); }
.seg__btn { flex:1; height:26px; border:0; background:transparent; border-radius:4px; font-family:inherit; font-size:var(--t-xs); color:var(--text-tertiary); cursor:pointer; }
.seg__btn.is-on { background:var(--bg-surface); color:var(--text-primary); font-weight:600; box-shadow:0 1px 2px rgba(15,23,42,.08); }
</style>
