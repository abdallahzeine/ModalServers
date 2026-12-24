// State shared by the pages, and the actions that change it.
import { api } from './api.js'

export const app = $state({
  loaded: false,
  page: 'models',
  /** Settings of the next deploy; the fields are in src-tauri/src/config.rs. */
  config: null,
  defaults: null,
  gpus: [],
  regions: [],
  cacheTypes: [],
  /** Files and facts of config.repo. */
  repo: null,
  /** What the header of config.file says. */
  header: null,
  headerState: 'none', // none, loading, ready, failed
  /** Command, memory estimate and problems for the current config. */
  plan: null,
  account: null,
  servers: [],
  /** The folder agents were last opened in. */
  project: '',
  /** url of the server the playground talks to. */
  server: '',
  deploy: { running: false, name: '', lines: [], error: '', startedAt: 0 },
  toasts: [],
})

export function toast(message, kind = 'info') {
  if (app.toasts.some((t) => t.message === String(message))) return
  const item = { id: crypto.randomUUID(), message: String(message), kind }
  app.toasts.push(item)
  setTimeout(() => {
    app.toasts = app.toasts.filter((t) => t.id !== item.id)
  }, kind === 'error' ? 9000 : 4000)
}

/** Runs an action and shows its error, if any. Returns whether it worked. */
export async function attempt(action) {
  try {
    await action()
    return true
  } catch (error) {
    toast(error, 'error')
    return false
  }
}

export async function copy(text, what) {
  await navigator.clipboard.writeText(text)
  toast(`${what} copied`, 'success')
}

export async function start() {
  const { cache_types, ...loaded } = await api.load()
  Object.assign(app, loaded, { cacheTypes: cache_types, loaded: true })
  app.server = app.servers[0]?.url ?? ''
  if (app.config.repo) {
    app.page = 'configure'
    loadHeader()
    api.repo(app.config.repo).then((repo) => {
      app.repo = repo
    }).catch(() => {}) // only fills the file menus
  }
  await loadAccount()
}

export const loadAccount = () => attempt(async () => {
    const account = await api.account()
    app.account = account
  })

let headerRequest = 0

export async function loadHeader() {
  const request = ++headerRequest
  const { repo, file } = app.config
  app.header = null
  app.headerState = 'loading'
  let header = null
  try {
    header = await api.header(repo, file)
  } catch {
    // The estimate then says that the context size is unknown.
  }
  if (request !== headerRequest) return
  // Some headers leave the context length out, but Hugging Face may know it.
  if (header && !header.context_length && app.repo?.id === repo) header.context_length = app.repo.context_length
  app.header = header
  app.headerState = header ? 'ready' : 'failed'
}

/** Makes a quantization the one to deploy. */
export async function chooseModel(repo, file) {
  const c = app.config
  const slug = await api.slug(repo.id)
  if (c.repo !== repo.id) {
    // Settings that only make sense for the previous model.
    const previous = c.repo ? await api.slug(c.repo) : ''
    if (!c.app_name || c.app_name === `llama-${previous}`) c.app_name = `llama-${slug}`
    if (!c.alias || c.alias === previous) c.alias = slug
    Object.assign(c, { mmproj: 'auto', draft_type: 'none', draft_repo: '', draft_file: '', draft_size: 0, template_kwargs: '' })
    if (repo.context_length) c.ctx = Math.min(c.ctx, repo.context_length)
  }
  Object.assign(c, { repo: repo.id, file: file.path, quant: file.quant, size: file.size })
  if (c.mmproj === 'auto') c.mmproj_size = repo.projectors.at(-1)?.size ?? 0
  app.repo = repo
  app.page = 'configure'
  loadHeader()
}

export async function deploy() {
  const config = $state.snapshot(app.config)
  app.deploy = { running: true, name: config.app_name, lines: [], error: '', startedAt: Date.now() }
  app.page = 'servers'
  try {
    const server = await api.deploy(config, (line) => app.deploy.lines.push(line))
    app.servers = await api.servers()
    app.server = server.url
    app.deploy.running = false
    app.deploy.name = ''
    toast(`${server.name} is deployed`, 'success')
  } catch (error) {
    app.deploy.running = false
    app.deploy.error = String(error)
  }
}
