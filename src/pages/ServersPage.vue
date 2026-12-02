<script setup lang="ts">
import { ref } from 'vue'
import { useAppStore } from '../stores/app'
import { useConfirmStore } from '../stores/confirm'
import { api } from '../lib/api'
import type { Server } from '../types'

const store = useAppStore(); const ask = useConfirmStore()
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
    <div class="toolbar">
      <div class="toolbar__title">服务器 <span class="badge">{{ store.servers.length }}</span></div>
      <div class="row row--gap"><button class="btn btn--primary btn--sm" @click="open()">+ 添加服务器</button></div>
    </div>
    <div class="body">
      <div v-if="pageErr" class="notice notice--danger" style="margin-bottom:var(--s-4)"><span class="notice__icon">!</span><div>{{ pageErr }}</div></div>
      <div class="srv-topbar" style="margin-bottom:var(--s-5)">
        <div>地址和凭证只配一次。之后给任何项目添加目标，只需选服务器 + 填目录。</div>
        <span style="margin-left:auto;white-space:nowrap">凭证存系统钥匙串，不写入数据库</span>
      </div>

      <div v-if="!store.servers.length" class="empty"><div class="empty__icon">▦</div><div class="empty__title">还没有服务器</div><div class="empty__desc">先添加一台服务器，项目目标才能引用它。</div><button class="btn btn--primary" @click="open()">+ 添加服务器</button></div>

      <div class="srv-list">
        <div v-for="s in store.servers" :key="s.id" class="srv">
          <div class="srv__main">
            <div class="srv__id">
              <span class="srv__name">{{ s.name }}</span>
              <span class="badge" :class="s.lastTestOk ? 'badge--success badge--dot' : ''">{{ s.lastTestOk ? '已连接' : '未验证' }}</span>
              <span class="srv__host" style="margin-left:auto">{{ s.host }}:{{ s.port }}</span>
            </div>
            <div class="srv__meta">
              <span>{{ s.username }}</span><span class="dot">·</span>
              <span>{{ s.authType === 'key' ? '密钥' : '密码' }}</span><span class="dot">·</span>
              <span class="mono">{{ s.credentialRef ? '凭据已存钥匙串' : '未设置凭据' }}</span>
            </div>
            <div v-if="testMsg[s.id]" class="hint" style="margin-top:4px">{{ testMsg[s.id] }}</div>
          </div>
          <div class="srv__acts">
            <button class="btn btn--ghost btn--sm" @click="test(s)" :disabled="testing===s.id">{{ testing===s.id?'测试中…':'测试连接' }}</button>
            <button class="btn btn--secondary btn--sm" @click="open(s)">编辑</button>
            <button class="btn btn--ghost btn--sm" @click="remove(s)">删除</button>
          </div>
        </div>
      </div>
    </div>

    <div v-if="show" class="drawer-host">
      <div class="scrim" @click="show=false"></div>
      <div class="drawer">
        <div class="drawer__head"><div><div class="drawer__title">{{ form.id ? '编辑服务器' : '添加服务器' }}</div><div class="hint">凭据只存系统钥匙串，数据库只保存引用。</div></div><button class="btn btn--ghost btn--sm btn--icon" @click="show=false">✕</button></div>
        <div class="drawer__body" style="display:flex;flex-direction:column;gap:var(--s-4)">
          <div v-if="saveErr" class="notice notice--danger"><span class="notice__icon">!</span><div>{{ saveErr }}</div></div>
          <label class="field"><span class="label">名称</span><input v-model="form.name" class="input" placeholder="生产机 A" /></label>
          <div class="field-row">
            <label class="field"><span class="label">地址</span><input v-model="form.host" class="input mono" placeholder="10.0.0.1" /></label>
            <label class="field"><span class="label">端口</span><input v-model.number="form.port" type="number" class="input mono" /></label>
          </div>
          <label class="field"><span class="label">用户名</span><input v-model="form.username" class="input mono" /></label>
          <label class="field"><span class="label">认证方式</span><select v-model="form.authType" class="select"><option value="key">SSH 密钥</option><option value="password">密码</option></select></label>
          <label class="field"><span class="label">{{ form.authType==='key' ? '私钥路径或私钥内容' : '密码（保存到系统钥匙串）' }}</span>
            <input v-model="form.credential" class="input mono" :type="form.authType==='password' ? 'password' : 'text'" autocomplete="off" :placeholder="form.authType==='key'?'~/.ssh/id_ed25519 或粘贴私钥':'输入密码'" />
          </label>
          <div class="hint">服务器配置存本地 SQLite，凭据通过系统钥匙串保存，不写入数据库。{{ form.authType==='password' ? '密码认证直接使用系统 OpenSSH，无需安装 sshpass。' : '支持路径、~ 展开，或直接粘贴私钥内容。' }}</div>
        </div>
        <div class="drawer__foot"><button class="btn btn--ghost" @click="show=false">取消</button><button class="btn btn--primary grow" @click="save" :disabled="saving || !form.name||!form.host||!form.username">{{ saving ? '保存中…' : '保存服务器' }}</button></div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.toolbar { position:sticky; top:0; z-index:10; display:flex; align-items:center; justify-content:space-between; gap:var(--s-4); height:52px; padding:0 var(--s-7); border-bottom:1px solid var(--border-subtle); background:color-mix(in srgb, var(--bg-base) 88%, transparent); backdrop-filter:blur(10px); }
.toolbar__title { font-size:var(--t-md); font-weight:600; display:flex; align-items:center; gap:var(--s-3); }
.body { padding: var(--s-6) var(--s-7) var(--s-8); }
.srv-list { display:flex; flex-direction:column; gap:var(--s-3); }
.srv { display:flex; align-items:center; gap:var(--s-4); padding:var(--s-4) var(--s-5); background:var(--bg-surface); border:1px solid var(--border-default); border-radius:var(--r-md); }
.srv__main { flex:1; min-width:0; } .srv__id { display:flex; align-items:center; gap:var(--s-3); } .srv__name { font-size:var(--t-md); font-weight:600; } .srv__host { font-family:var(--font-mono); font-size:var(--t-xs); color:var(--text-tertiary); }
.srv__meta { display:flex; gap:var(--s-2); font-size:var(--t-xs); color:var(--text-tertiary); margin-top:4px; align-items:center; } .dot{color:var(--text-disabled)}
.srv__acts { display:flex; gap:var(--s-2); }
.field { display:flex; flex-direction:column; gap:var(--s-2); } .field-row { display:grid; grid-template-columns:1fr 1fr; gap:var(--s-4); }
</style>
