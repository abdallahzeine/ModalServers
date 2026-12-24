<script module>
  // The tab stays while other pages are open.
  let tab = $state('agents')
</script>

<script>
  import FolderOpen from '@lucide/svelte/icons/folder-open'
  import { api } from '../api.js'
  import { tokens } from '../format.js'
  import { app, attempt, toast } from '../state.svelte.js'
  import Harnesses from './agents/Harnesses.svelte'
  import Manual from './agents/Manual.svelte'

  const TABS = [
    { id: 'agents', label: 'Coding agents' },
    { id: 'others', label: 'Other programs' },
  ]
  const server = $derived(app.servers.find((s) => s.url === app.server))
  const keyless = $derived(!!server && server.public && !server.external)
  let starting = $state(null)
  /** The key the user asked to see in the examples, and its server. */
  let shown = $state(null)
  const withKey = $derived(!!shown && shown.url === app.server)
  const secret = $derived(keyless ? 'none' : (withKey && shown.key) || 'YOUR_KEY')

  $effect(() => {
    if (app.servers.length && !server) app.server = app.servers[0].url
  })
  $effect(() => {
    if (shown && shown.url !== app.server) shown = null
  })

  async function useKey(on) {
    shown = on ? { url: app.server, key: '' } : null
    if (!on) return
    const mine = shown
    const worked = await attempt(async () => {
      mine.key = (await api.serverKey(mine.url)) ?? ''
    })
    if (shown !== mine || mine.key) return
    shown = null
    if (worked) toast('No proxy token is saved. Add it in Settings.', 'error')
  }

  const browse = () =>
    attempt(async () => {
      const folder = await api.pickProject()
      if (folder) app.project = folder
    })
</script>

<div class="h-full overflow-y-auto">
  <div class="mx-auto grid max-w-5xl grid-cols-[minmax(0,1fr)] gap-3 px-6 py-5">
    <header class="flex flex-wrap items-center gap-4">
      <h1 class="text-xl font-bold">Agents</h1>
      <div role="tablist" class="tabs-box tabs tabs-sm">
        {#each TABS as t (t.id)}
          <button
            role="tab"
            id="tab-{t.id}"
            aria-controls="panel-{t.id}"
            aria-selected={tab === t.id}
            class={['tab', tab === t.id && 'tab-active']}
            onclick={() => (tab = t.id)}>{t.label}</button
          >
        {/each}
      </div>
    </header>

    {#if app.servers.length}
      <div class="grid gap-x-4 md:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
        <fieldset class="fieldset min-w-0 content-start">
          <legend class="fieldset-legend">Model</legend>
          <select class="select w-full" bind:value={app.server} disabled={!!starting} aria-label="Model">
            {#each app.servers as s (s.url)}
              <option value={s.url}>{s.name}{s.config ? ` · ${tokens(s.config.ctx)} context` : ''}</option>
            {/each}
          </select>
        </fieldset>
        <fieldset class="fieldset min-w-0 content-start">
          <legend class="fieldset-legend">Project folder</legend>
          <div class="join w-full">
            <input
              class="input join-item min-w-0 flex-1 font-mono text-xs"
              placeholder="The folder a coding agent works in"
              bind:value={app.project}
              disabled={!!starting}
              aria-label="Project folder"
              spellcheck="false"
            />
            <button class="btn join-item" onclick={browse} disabled={!!starting}><FolderOpen class="size-4" />Browse</button>
          </div>
          {#if !app.project.trim()}<p class="label">Choose a folder to open an agent.</p>{/if}
        </fieldset>
      </div>
    {:else}
      <div class="rounded-box border border-dashed border-base-300 p-6 text-center">
        <h2 class="font-semibold">No model deployed yet</h2>
        <p class="mt-1 mb-3 text-sm">Agents need a model to talk to. You can install them already.</p>
        <button class="btn btn-sm btn-primary" onclick={() => (app.page = app.config.repo ? 'configure' : 'models')}>
          {app.config.repo ? 'Configure a server' : 'Choose a model'}
        </button>
      </div>
    {/if}

    <!-- Stays mounted, so that switching tabs doesn't cancel a waiting agent. -->
    <div role="tabpanel" id="panel-agents" aria-labelledby="tab-agents" hidden={tab !== 'agents'}>
      <Harnesses {server} {secret} bind:starting onothers={() => (tab = 'others')} />
    </div>
    <div role="tabpanel" id="panel-others" aria-labelledby="tab-others" hidden={tab !== 'others'}>
      {#if tab === 'others'}
        {#if server}
          <Manual {server} {keyless} {secret} {withKey} onkey={useKey} />
        {:else}
          <p class="text-sm">Deploy a model first. Its address, model name and key then show here, with guides for popular programs.</p>
        {/if}
      {/if}
    </div>
  </div>
</div>
