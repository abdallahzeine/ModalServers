<script module>
  // Kept while other pages are open: an installation goes on there, and the list is there at once on the way back.
  let harnesses = $state(null)
  let failed = $state('')
  let newest = $state({})
  /** The running or failed installation. */
  let install = $state(null)

  const numbers = (version) => version.split(/[.-]/).slice(0, 3).map(Number)

  function isNewer(version, than) {
    if (!version || !than) return false
    const [a, b] = [numbers(version), numbers(than)]
    const i = a.findIndex((n, at) => n !== b[at])
    return i >= 0 && a[i] > b[i]
  }

  async function reload() {
    failed = ''
    try {
      harnesses = await api.harnesses()
    } catch (error) {
      failed = String(error)
      return
    }
    for (const { id, path } of harnesses) {
      if (path) api.newestHarness(id).then((version) => (newest[id] = version)).catch(() => {}) // then no update is offered
    }
  }

  async function run(harness) {
    install = { id: harness.id, lines: [], error: '' }
    const mine = install
    try {
      await api.installHarness(harness.id, (line) => mine.lines.push(line))
      toast(`${harness.name} is ${harness.path ? 'updated' : 'installed'}`, 'success')
      install = null
    } catch (error) {
      if (String(error) === 'Cancelled.') install = null
      else mine.error = String(error)
    }
    await reload()
  }
</script>

<script>
  import CircleArrowUp from '@lucide/svelte/icons/circle-arrow-up'
  import Download from '@lucide/svelte/icons/download'
  import ExternalLink from '@lucide/svelte/icons/external-link'
  import SquareTerminal from '@lucide/svelte/icons/square-terminal'
  import { onDestroy } from 'svelte'
  import { api } from '../../api.js'
  import Log from '../../components/Log.svelte'
  import { clock, tokens } from '../../format.js'
  import { app, toast } from '../../state.svelte.js'
  import Steps from './Steps.svelte'

  /** `starting` is set from Open until the terminal is there. `secret` replaces YOUR_KEY. */
  let { server, secret, starting = $bindable(null), onothers } = $props()
  let problem = $state(null)
  let byHand = $state('')
  let now = $state(Date.now())
  let turn = 0
  const ticker = setInterval(() => (now = Date.now()), 1000)
  onDestroy(() => {
    turn++ // an agent that is still waiting must not open later
    starting = null
    clearInterval(ticker)
  })
  reload()

  const installing = $derived(install && !install.error)
  const context = $derived(server?.config?.ctx)
  const tight = $derived(context ? (harnesses ?? []).filter((h) => h.path && h.min_context > context) : [])
  const needs = $derived(
    new Intl.ListFormat('en').format(tight.map((h) => `${h.name} (${tokens(h.min_context)})`)),
  )

  async function open(harness) {
    const mine = ++turn
    const { url, external } = server
    const folder = app.project.trim()
    problem = null
    starting = { id: harness.id, since: (now = Date.now()), opening: false }
    try {
      for (;;) {
        const health = await api.health(url)
        if (mine !== turn) return
        if (health === 'unauthorized')
          throw external
            ? 'This server wants a key. MServer only sends yours to Modal, so connect the agent by hand.'
            : 'The server refused the proxy token. Check it in Settings.'
        // Servers added by URL may not be llama.cpp and have no /health page.
        if (health === 'not_found' && !external) throw 'There is no server at this address. Check it on the Servers page.'
        if (health !== 'starting') break
        await new Promise((done) => setTimeout(done, 3000))
        if (mine !== turn) return
      }
      starting.opening = true
      await api.openHarness(harness.id, url, folder)
      app.project = folder
      toast(`${harness.name} opened in a new terminal window`, 'success')
    } catch (error) {
      if (mine === turn) problem = { id: harness.id, message: String(error) }
    }
    if (mine === turn) starting = null
  }

  // Progress and errors can appear below the edge of a small window.
  const reveal = (element) => element.scrollIntoView({ block: 'nearest' })

  function cancel() {
    turn++
    starting = null
  }
</script>

<div class="grid gap-2">
  <p class="text-sm">Agents opened here use separate settings, so your own setup isn't changed. They can read and change files in the folder.</p>

  {#if tight.length}
    <div class="alert alert-soft alert-warning" role="alert">
      <span class="text-base-content">
        This server gives one request {tokens(context)} tokens. {needs} {tight.length > 1 ? 'need' : 'needs'} more to work well. You can still open {tight.length > 1 ? 'them' : 'it'}. To fix this,
        raise the context under Configure and update the server.
      </span>
      <button class="btn btn-sm" onclick={() => (app.page = 'servers')}>Go to Servers</button>
    </div>
  {/if}

  {#if failed}
    <div class="alert alert-error" role="alert">
      <span>{failed}</span>
      <button class="btn btn-sm" onclick={reload}>Try again</button>
    </div>
  {/if}

  {#if !harnesses && !failed}
    <div class="flex items-center gap-2 py-6 text-sm" role="status">
      <span class="loading loading-sm"></span>Looking for agents on this computer…
    </div>
  {/if}

  {#each harnesses ?? [] as h (h.id)}
    {const update = $derived(h.path && isNewer(newest[h.id], h.version))}
    {const busy = $derived(installing && install.id === h.id)}
    <article class="card border border-base-300 card-sm" aria-labelledby="agent-{h.id}">
      <div class="card-body gap-3">
        <div class="flex items-center gap-3">
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-2">
              <h2 class="card-title" id="agent-{h.id}">{h.name}</h2>
              <span class={['badge badge-soft badge-sm', h.path ? 'badge-success' : 'badge-ghost']}>
                {h.path ? (h.version ?? 'Installed') : 'Not installed'}
              </span>
              <a class="btn btn-ghost btn-xs" href={h.docs} aria-label="{h.name} documentation">Docs<ExternalLink class="size-3" /></a>
              <button
                class={['btn btn-ghost btn-xs', byHand === h.id && 'btn-active']}
                disabled={!server}
                aria-expanded={byHand === h.id}
                aria-label="Connect {h.name} by hand"
                onclick={() => (byHand = byHand === h.id ? '' : h.id)}>Connect by hand</button
              >
            </div>
            {#if h.about}<p>{h.about}</p>{/if}
          </div>
          {#if update}
            <button class="btn btn-sm" disabled={installing || starting} onclick={() => run(h)} aria-label="Update {h.name} to {newest[h.id]}">
              <CircleArrowUp class="size-4" />Update to {newest[h.id]}
            </button>
          {/if}
          {#if h.path}
            <button
              class="btn w-24 btn-sm btn-primary"
              disabled={!server || !app.project.trim() || starting || busy}
              onclick={() => open(h)}
              aria-label="Open {h.name}"
            >
              <SquareTerminal class="size-4" />Open
            </button>
          {:else}
            <button class="btn w-24 btn-sm btn-primary" disabled={installing} onclick={() => run(h)} aria-label="Install {h.name}">
              <Download class="size-4" />Install
            </button>
          {/if}
        </div>

        {#if starting?.id === h.id}
          <div class="alert" {@attach reveal}>
            <span class="loading loading-sm"></span>
            <span role="status">
              {starting.opening ? 'Opening the terminal…' : 'Waiting for the server. A sleeping server can take a few minutes to start.'}
            </span>
            <span class="tabular-nums" role="timer" aria-label="Time waited">{clock((now - starting.since) / 1000)}</span>
            {#if !starting.opening}<button class="btn btn-sm" onclick={cancel}>Cancel</button>{/if}
          </div>
        {/if}

        {#if problem?.id === h.id}
          <div class="alert alert-error" role="alert" {@attach reveal}>
            <span class="wrap-anywhere">{problem.message}</span>
            <div class="flex gap-2">
              {#if problem.message.includes('proxy token')}<button class="btn btn-sm" onclick={() => (app.page = 'settings')}>Settings</button>{/if}
              <button class="btn btn-sm" onclick={() => (problem = null)}>Dismiss</button>
            </div>
          </div>
        {/if}

        {#if install?.id === h.id}
          <div class="grid gap-3" {@attach reveal}>
            <div class="flex items-center gap-3 text-sm">
              {#if install.error}
                <div class="alert flex-1 alert-error" role="alert">
                  <span class="wrap-anywhere">{install.error}</span>
                  <button class="btn btn-sm" onclick={() => (install = null)}>Dismiss</button>
                </div>
              {:else}
                <span class="loading loading-sm"></span>
                <span class="flex-1" role="status">{h.path ? 'Updating' : 'Installing'} {h.name}…</span>
                <button class="btn btn-sm" onclick={() => api.cancelInstall()}>Cancel</button>
              {/if}
            </div>
            <Log lines={install.lines} class="h-40" />
          </div>
        {/if}

        {#if byHand === h.id && server}
          <section class="grid gap-3 border-t border-base-300 pt-3" aria-label="Connect {h.name} by hand">
            {#await api.harnessManual(h.id, server.url)}
              <span class="loading loading-sm" aria-label="Loading the steps"></span>
            {:then steps}
              <Steps steps={steps.map((step) => ({ ...step, code: step.code.replaceAll('YOUR_KEY', secret) }))} />
              {#if secret === 'YOUR_KEY'}
                <p class="text-sm">
                  YOUR_KEY stands for your key. Get it under <button class="link" onclick={onothers}>Other programs</button>.
                </p>
              {/if}
            {:catch error}
              <div class="alert alert-error" role="alert">{String(error)}</div>
            {/await}
          </section>
        {/if}
      </div>
    </article>
  {/each}
</div>
