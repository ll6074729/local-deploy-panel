<script setup lang="ts">
defineProps<{
  /** 眉标英文，如 PROJECTS / RUN / SETTINGS */
  kicker?: string
  /** 眉标中文说明 */
  section?: string
  title: string
  subtitle?: string
}>()
</script>

<template>
  <div class="page-head">
    <div v-if="kicker || section" class="eyebrow">
      <span v-if="kicker" class="eyebrow__k">{{ kicker }}</span>
      <span v-if="kicker && section" class="eyebrow__line"></span>
      <span v-if="section" class="eyebrow__d">{{ section }}</span>
    </div>
    <div class="title-row">
      <h1 class="page-title">{{ title }}</h1>
      <slot name="badge" />
      <span class="grow"></span>
      <slot name="actions" />
    </div>
    <div v-if="subtitle || $slots.aside" class="sub-row">
      <p v-if="subtitle" class="page-sub">{{ subtitle }}</p>
      <span class="grow"></span>
      <slot name="aside" />
    </div>
    <slot />
  </div>
</template>

<style scoped>
.page-head { display:flex; flex-direction:column; gap:10px; margin-bottom:24px; }
.eyebrow { display:flex; align-items:center; gap:10px; font-family:var(--font-mono); font-size:var(--t-2xs); letter-spacing:.06em; text-transform:uppercase; }
.eyebrow__k { color:var(--accent); font-weight:500; }
.eyebrow__line { width:24px; height:1px; background:var(--accent); opacity:.5; flex:none; }
.eyebrow__d { color:var(--text-tertiary); }
.title-row { display:flex; align-items:center; gap:var(--s-3); min-height:46px; }
.page-title { font-size:40px; line-height:1.15; font-weight:500; letter-spacing:-.025em; margin:0; color:var(--text-primary); }
.page-sub { margin:0; font-size:12.5px; line-height:1.55; color:var(--text-secondary); }
.sub-row { display:flex; align-items:center; gap:var(--s-4); }
.sub-row .grow { flex:1; }
</style>
