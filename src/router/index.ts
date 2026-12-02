import { createRouter, createWebHashHistory } from 'vue-router'
export default createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', redirect: '/projects' },
    { path: '/projects', component: () => import('../pages/ProjectsPage.vue') },
    { path: '/projects/:id', component: () => import('../pages/ProjectDetailPage.vue') },
    { path: '/servers', component: () => import('../pages/ServersPage.vue') },
    { path: '/releases', component: () => import('../pages/ReleasesPage.vue') },
    { path: '/settings', component: () => import('../pages/SettingsPage.vue') },
    { path: '/runs/:id', component: () => import('../pages/RunPage.vue') },
  ],
})
