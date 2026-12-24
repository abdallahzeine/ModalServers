<script>
  import Copy from '@lucide/svelte/icons/copy'
  import ExternalLink from '@lucide/svelte/icons/external-link'
  import MessageSquare from '@lucide/svelte/icons/message-square'
  import RefreshCw from '@lucide/svelte/icons/refresh-cw'
  import { onDestroy } from 'svelte'
  import { api } from '../api.js'
  import Confirm from '../components/Confirm.svelte'
  import Log from '../components/Log.svelte'
  import { ago, clock, tokens } from '../format.js'
  import { app, attempt, copy, loadHeader, toast } from '../state.svelte.js'

  /** Modal's own list; null until it has answered. Reading it doesn't wake servers. */
  let running = $state(null)
  let refreshing = $state(false)
  let logs = $state({ name: '', lines: [] })
  let stopping = $state(null)
  let confirmStop = $state(false)
  let usage = $state('')
  let name = $state('')
  let url = $state('')
  let now = $state(Date.now())

  async function refresh() {
    refreshing = true
    try {
      running = await api.apps()
    } catch (error) {
      toast(error, 'error')
    }
    refreshing = false
  }
  refresh()

  const ticker = setInterval(() => (now = Date.now()), 1000)
  onDestroy(() => {
    clearInterval(ticker)
    api.stopLogs()
  })

  // A finished deploy changes the list.
  let wasDeploying = app.deploy.running
  $effect(() => {
    if (wasDeploying && !app.deploy.running) refresh()
    wasDeploying = app.deploy.running
  })

  const step = $derived.by(() => {
    const text = app.deploy.lines.join('\n')
    if (/View Deployment|App deployed/.test(text)) return 4
    if (/Created (server|objects|function)/i.test(text)) return 3
    if (/Building image|Step \d|cmake|=>/i.test(text)) return 2
    return 1
  })

  function badgeOf(server) {
    if (server.external) return { text: 'Added by URL', color: 'badge-ghost' }
    if (server.profile !== app.account?.profile) return { text: `Profile ${server.profile}`, color: 'badge-ghost' }
    if (!running) return { text: 'Checking…', color: 'badge-ghost' }
    const found = running.find((a) => a.name === server.name && /deployed/.test(a.state))
    if (!found) return { text: 'Not on Modal', color: 'badge-error' }
    return found.containers > 0 ? { text: 'Running', color: 'badge-success' } : { text: 'Asleep', color: 'badge-info' }
  }

  function showLogs(server) {
    if (logs.name === server.name) {
      logs = { name: '', lines: [] }
      api.stopLogs()
      return
    }
    logs = { name: server.name, lines: [] }
    const mine = logs
    attempt(() => api.followLogs(server.name, (line) => mine.lines.push(line)))
  }

  function edit(server) {
    app.config = { ...$state.snapshot(app.defaults), ...$state.snapshot(server.config) }
    app.page = 'configure'
    app.repo = null
    api.repo(app.config.repo).then((repo) => {
      app.repo = repo
    }).catch(() => {})
    loadHeader()
  }

  function chat(server) {
    app.server = server.url
    app.page = 'playground'
  }

  async function stop() {
    const server = stopping
    if (await attempt(() => api.stopServer(server.name))) {
      app.servers = await api.servers()
      toast(`${server.name} is removed from Modal`, 'success')
      refresh()
    }
  }

  async function forget(server) {
    if (await attempt(() => api.forgetServer(server.url))) app.servers = await api.servers()
  }

  async function add(event) {
    event.preventDefault()
    if (await attempt(() => api.addServer(name, url))) {
      app.servers = await api.servers()
      name = url = ''
    }
  }

  const example = (s) =>
    [
      `curl ${s.url}/v1/chat/completions \\`,
      ...(s.public ? [] : ['  -H "Authorization: Bearer $MODAL_PROXY_TOKEN" \\']),
      `  -H "Content-Type: application/json" \\`,
      `  -d '{"model": "${s.alias || 'default'}", "messages": [{"role": "user", "content": "Hello"}]}'`,
    ].join('\n')
</script>

<div class="h-full overflow-y-auto">
  <div class="mx-auto grid max-w-5xl gap-6 p-6">
    <header class="flex items-center gap-3">
      <h1 class="flex-1 text-xl font-bold">Servers</h1>
      <button class="btn btn-sm" onclick={refresh} disabled={refreshing}>
        {#if refreshing}<span class="loading loading-xs"></span>{:else}<RefreshCw class="size-4" />{/if}Refresh
      </button>
    </header>

    {#if app.deploy.running || app.deploy.error}
      <section class="card border border-base-300 card-sm" aria-label="Deploy">
        <div class="card-body gap-4">
          <div class="flex items-center gap-3">
            <h2 class="card-title flex-1">{app.deploy.running ? 'Deploying' : 'Couldn’t deploy'} {app.deploy.name}</h2>
            {#if app.deploy.running}
              <span class="text-sm tabular-nums">{clock((now - app.deploy.startedAt) / 1000)}</span>
              <button class="btn btn-sm" onclick={() => api.cancelDeploy()}>Cancel</button>
            {:else}
              <button class="btn btn-sm" onclick={() => copy(app.deploy.lines.join('\n'), 'Log')}><Copy class="size-3" />Log</button>
              <button class="btn btn-sm" onclick={() => (app.deploy.error = '')}>Dismiss</button>
            {/if}
          </div>
          {#if app.deploy.running}
            <ul class="steps w-full">
              {#each ['Send to Modal', 'Prepare llama.cpp', 'Create server', 'Done'] as label, i (label)}
                <li class={['step', step > i && 'step-primary']}>{label}</li>
              {/each}
            </ul>
            <p class="text-sm">The first deploy with a new llama.cpp release downloads it to Modal, which takes a few minutes. Later ones reuse it.</p>
          {:else}
            <div class="alert alert-error" role="alert">{app.deploy.error}</div>
          {/if}
          <Log lines={app.deploy.lines} />
        </div>
      </section>
    {/if}

    {#if !app.servers.length && !app.deploy.running}
      <div class="rounded-box border border-dashed border-base-300 p-10 text-center">
        <h2 class="font-semibold">No servers yet</h2>
        <p class="mt-1 mb-4 text-sm">Deployed models show up here with their status, logs and address.</p>
        <button class="btn btn-primary" onclick={() => (app.page = app.config.repo ? 'configure' : 'models')}>
          {app.config.repo ? 'Configure a server' : 'Choose a model'}
        </button>
      </div>
    {/if}

    {#each app.servers as server (server.url)}
      {const badge = $derived(badgeOf(server))}
      <article class="card border border-base-300 card-sm">
        <div class="card-body gap-3">
          <div class="flex flex-wrap items-center gap-3">
            <h2 class="card-title">{server.name}</h2>
            <span class={['badge badge-soft', badge.color]}>{badge.text}</span>
            <span class="flex-1"></span>
            <button class="btn btn-sm btn-primary" onclick={() => chat(server)}><MessageSquare class="size-4" />Chat</button>
          </div>
          {#if server.config}
            {const s = $derived(server.config)}
            <p class="text-sm">
              {s.repo} · {s.quant} · {s.gpus > 1 ? `${s.gpus}× ` : ''}{s.gpu} · {s.parallel > 1 ? `${s.parallel} × ` : ''}{tokens(s.ctx)} context{server.llama ? ` · llama.cpp ${server.llama}` : ''} · deployed {ago(server.deployed_at * 1000)}
            </p>
          {/if}
          <div class="join w-full">
            <input class="input join-item flex-1 font-mono text-xs input-sm" readonly value={server.url} aria-label="Address" />
            <button class="btn join-item btn-sm" onclick={() => copy(server.url, 'Address')}><Copy class="size-3" />Copy</button>
          </div>
          <div class="flex flex-wrap gap-2">
            {#if !server.external}
              <button class="btn btn-sm" onclick={() => showLogs(server)} aria-expanded={logs.name === server.name}>{logs.name === server.name ? 'Hide logs' : 'Logs'}</button>
            {/if}
            <button class="btn btn-sm" onclick={() => (usage = usage === server.url ? '' : server.url)} aria-expanded={usage === server.url}>API example</button>
            {#if server.config}<button class="btn btn-sm" onclick={() => edit(server)}>Edit settings</button>{/if}
            {#if server.dashboard}<a class="btn btn-sm" href={server.dashboard}>Dashboard <ExternalLink class="size-3" /></a>{/if}
            <span class="flex-1"></span>
            {#if server.external || badge.text === 'Not on Modal'}
              <button class="btn btn-ghost btn-sm" onclick={() => forget(server)}>Remove from list</button>
            {:else if server.profile === app.account?.profile}
              <button class="btn btn-outline btn-sm btn-error" onclick={() => ((stopping = server), (confirmStop = true))}>Delete</button>
            {/if}
          </div>
          {#if usage === server.url}
            <div class="relative rounded-box bg-neutral p-4 text-neutral-content">
              <pre class="font-mono text-xs whitespace-pre-wrap wrap-anywhere">{example(server)}</pre>
              <button class="btn absolute top-2 right-2 btn-xs" onclick={() => copy(example(server), 'Example')}><Copy class="size-3" />Copy</button>
            </div>
          {/if}
          {#if logs.name === server.name}<Log lines={logs.lines} empty="No log lines yet. A server only writes logs while it runs." />{/if}
        </div>
      </article>
    {/each}

    <details class="collapse-arrow collapse border border-base-300">
      <summary class="collapse-title text-sm font-medium">Add a server by URL</summary>
      <form class="collapse-content grid gap-3" onsubmit={add}>
        <p class="text-sm">Any llama.cpp or OpenAI-compatible server, such as one on this computer, to use in the playground.</p>
        <div class="join w-full">
          <input class="input join-item flex-1" placeholder="http://127.0.0.1:8080" bind:value={url} aria-label="Server URL" spellcheck="false" />
          <input class="input join-item w-48" placeholder="Name (optional)" bind:value={name} aria-label="Name" />
          <button class="btn join-item" disabled={!url.trim()}>Add</button>
        </div>
      </form>
    </details>
  </div>
</div>

<Confirm bind:open={confirmStop} title="Delete {stopping?.name}?" action="Delete server" onconfirm={stop}>
  This removes the server from Modal and ends its requests. Downloaded models stay in your Modal storage, so deploying again is
  quick.
</Confirm>
