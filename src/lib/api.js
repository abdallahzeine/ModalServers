// The functions the Rust side offers (src-tauri/src/lib.rs). They reject with a message to show.
import { Channel, invoke } from '@tauri-apps/api/core'

const channel = (onmessage) => Object.assign(new Channel(), { onmessage })

export const api = {
  load: () => invoke('load'),
  saveConfig: (config) => invoke('save_config', { config }),
  plan: (config, info) => invoke('plan', { config, info }),
  renderScript: (config) => invoke('render_script', { config }),
  slug: (repo) => invoke('slug', { repo }),

  search: (text, sort) => invoke('hf_search', { text, sort }),
  repo: (id) => invoke('hf_repo', { id }),
  header: (repo, file) => invoke('hf_header', { repo, file }),

  account: () => invoke('account'),
  setProfile: (profile) => invoke('set_profile', { profile }),
  signIn: () => invoke('sign_in'),
  setHfToken: (token) => invoke('set_hf_token', { token }),
  setProxyToken: (token) => invoke('set_proxy_token', { token }),
  createProxyToken: () => invoke('create_proxy_token'),

  deploy: (config, onLine) => invoke('deploy', { config, lines: channel(onLine) }),
  cancelDeploy: () => invoke('cancel_deploy'),
  servers: () => invoke('servers'),
  apps: () => invoke('apps'),
  stopServer: (name) => invoke('stop_server', { name }),
  addServer: (name, url) => invoke('add_server', { name, url }),
  forgetServer: (url) => invoke('forget_server', { url }),
  followLogs: (name, onLine) => invoke('follow_logs', { name, lines: channel(onLine) }),
  stopLogs: () => invoke('stop_logs'),

  health: (url) => invoke('health', { url }),
  sendChat: (url, body, onEvent) => invoke('send_chat', { url, body, events: channel(onEvent) }),
  stopChat: () => invoke('stop_chat'),

  // Coding agents, see src-tauri/src/harness/mod.rs for the fields.
  harnesses: () => invoke('harnesses'),
  newestHarness: (id) => invoke('newest_harness', { id }),
  installHarness: (id, onLine) => invoke('install_harness', { id, lines: channel(onLine) }),
  cancelInstall: () => invoke('cancel_install'),
  harnessManual: (id, url) => invoke('harness_manual', { id, url }),
  openHarness: (id, url, project) => invoke('open_harness', { id, url, project }),
  pickProject: () => invoke('pick_project'),
  serverKey: (url) => invoke('server_key', { url }),
}
