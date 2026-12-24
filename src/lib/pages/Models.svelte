<script module>
  // Kept while other pages are open.
  let search = $state({ text: '', sort: 'trendingScore', results: null, error: '', loading: false })
  let selected = $state({ id: '', repo: null, error: '' })
</script>

<script>
  import Download from '@lucide/svelte/icons/download'
  import ExternalLink from '@lucide/svelte/icons/external-link'
  import Heart from '@lucide/svelte/icons/heart'
  import Lock from '@lucide/svelte/icons/lock'
  import Search from '@lucide/svelte/icons/search'
  import { api } from '../api.js'
  import { ago, compact, gb, tokens } from '../format.js'
  import { app, chooseModel } from '../state.svelte.js'

  const SORTS = [
    ['trendingScore', 'Trending'],
    ['downloads', 'Downloads'],
    ['lastModified', 'Recent'],
  ]
  const DRAFT_NAMES = {
    'draft-mtp': 'MTP',
    'draft-dflash': 'DFlash',
    'draft-dflash2': 'DFlash 2',
    'draft-dspark': 'DSpark',
    'draft-eagle3': 'EAGLE-3',
    'draft-lilicorr': 'LiliCorr',
  }
  const gpu = $derived(app.gpus.find((g) => g.id === app.config.gpu))
  const memory = $derived(gpu.memory * app.config.gpus * 1e9)

  let latest = 0
  async function runSearch() {
    const request = ++latest
    search.loading = true
    search.error = ''
    try {
      const results = await api.search(search.text, search.sort)
      if (request === latest) search.results = results
    } catch (error) {
      if (request === latest) search.error = String(error)
    }
    if (request === latest) search.loading = false
  }

  let typing
  function searchSoon() {
    clearTimeout(typing)
    typing = setTimeout(runSearch, 350)
  }

  function submit(event) {
    event.preventDefault()
    clearTimeout(typing)
    runSearch()
    // A pasted id or link opens right away, even if it isn't in the results.
    const id = search.text.trim().replace(/^https?:\/\/huggingface\.co\//, '').split('/').slice(0, 2).join('/')
    if (/^[\w.-]+\/[\w.-]+$/.test(id)) open(id)
  }

  async function open(id) {
    selected = { id, repo: null, error: '' }
    try {
      const repo = await api.repo(id)
      if (selected.id === id) selected.repo = repo
    } catch (error) {
      if (selected.id === id) selected.error = String(error)
    }
  }

  if (!search.results && !search.loading) runSearch()
  if (!selected.id && app.config.repo) open(app.config.repo)

  function fit(size) {
    if (size > memory) return { text: 'Too big', color: 'badge-error' }
    if (size > memory * 0.85) return { text: 'Tight', color: 'badge-warning' }
    return { text: 'Fits', color: 'badge-success' }
  }
</script>

<div class="flex h-full">
  <section class="flex w-80 shrink-0 flex-col border-r border-base-300 xl:w-96" aria-label="Search">
    <form class="grid gap-2 p-4" onsubmit={submit}>
      <label class="input w-full">
        <Search class="size-4 shrink-0" />
        <input type="search" placeholder="Search GGUF models or paste an id" bind:value={search.text} oninput={searchSoon} aria-label="Search models" />
        {#if search.loading}<span class="loading loading-xs"></span>{/if}
      </label>
      <div class="tabs-box tabs tabs-sm" role="tablist">
        {#each SORTS as [value, label] (value)}
          <input type="radio" name="sort" class="tab flex-1" aria-label={label} {value} bind:group={search.sort} onchange={runSearch} />
        {/each}
      </div>
    </form>
    <div class="min-h-0 flex-1 overflow-y-auto">
      {#if search.error}
        <div class="p-4 pt-0">
          <div class="alert alert-vertical alert-error" role="alert">
            <span>{search.error}</span>
            <button class="btn btn-sm" onclick={runSearch}>Try again</button>
          </div>
        </div>
      {:else if !search.results}
        <div class="grid gap-3 px-4">
          {#each { length: 8 } as _, i (i)}<div class="h-12 skeleton"></div>{/each}
        </div>
      {:else if !search.results.length}
        <p class="px-4 text-sm">No GGUF models match “{search.text}”. Try the model family alone, such as “qwen” or “gemma”.</p>
      {:else}
        <ul class="menu w-full px-2 pt-0">
          {#each search.results as model (model.id)}
            {const [owner, name] = $derived(model.id.split('/'))}
            <li>
              <button class={['grid w-full grid-flow-row grid-cols-1 gap-0.5', selected.id === model.id && 'menu-active']} onclick={() => open(model.id)}>
                <span class="flex items-center gap-1.5 font-medium">
                  <span class="truncate">{name}</span>
                  {#if model.gated}<Lock class="size-3 shrink-0" aria-label="Gated" />{/if}
                </span>
                <span class="flex items-center gap-2 text-xs">
                  <span class="min-w-0 flex-1 truncate">{owner}</span>
                  {#if model.parameters}<span class="tabular-nums">{compact(model.parameters)}</span>{/if}
                  <span class="flex items-center gap-0.5 tabular-nums"><Download class="size-3" />{compact(model.downloads)}</span>
                </span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </section>

  <section class="min-w-0 flex-1 overflow-y-auto" aria-label="Model files">
    {#if !selected.id}
      <div class="flex h-full items-center justify-center p-8">
        <div class="max-w-sm text-center">
          <h1 class="text-xl font-bold">Choose a model</h1>
          <p class="mt-2">Search Hugging Face on the left, then pick the quantization to run on Modal.</p>
        </div>
      </div>
    {:else if selected.error}
      <div class="p-6">
        <div class="alert alert-error" role="alert">
          <span>{selected.id}: {selected.error}</span>
          <button class="btn btn-sm" onclick={() => open(selected.id)}>Try again</button>
        </div>
      </div>
    {:else if !selected.repo}
      <div class="grid gap-4 p-6">
        <div class="h-8 w-80 skeleton"></div>
        <div class="h-5 w-60 skeleton"></div>
        <div class="h-96 skeleton"></div>
      </div>
    {:else}
      {const repo = $derived(selected.repo)}
      <header class="p-6 pb-4">
        <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
          <h1 class="text-xl font-bold wrap-anywhere">{repo.id}</h1>
          <a class="link flex items-center gap-1 text-sm" href="https://huggingface.co/{repo.id}">Model card <ExternalLink class="size-3" /></a>
        </div>
        <div class="mt-3 flex flex-wrap gap-2">
          {#if repo.parameters}<span class="badge badge-soft">{compact(repo.parameters)} parameters</span>{/if}
          {#if repo.context_length}<span class="badge badge-soft">{tokens(repo.context_length)} context</span>{/if}
          {#if repo.architecture}<span class="badge badge-soft">{repo.architecture}</span>{/if}
          {#if repo.projectors.length}<span class="badge badge-soft">Vision</span>{/if}
          {#each new Set(repo.drafts.map((d) => DRAFT_NAMES[d.kind])) as name (name)}<span class="badge badge-primary">{name} file</span>{/each}
          {#if repo.license}<span class="badge badge-soft">{repo.license}</span>{/if}
          <span class="badge badge-ghost"><Download class="size-3" />{compact(repo.downloads)}</span>
          <span class="badge badge-ghost"><Heart class="size-3" />{compact(repo.likes)}</span>
        </div>
        {#if repo.gated && app.account?.hf_token === 'none'}
          <div class="mt-4 alert alert-soft alert-warning" role="alert">
            <span>This model is gated. Accept its terms on Hugging Face, then add your token.</span>
            <button class="btn btn-sm" onclick={() => (app.page = 'settings')}>Add token</button>
          </div>
        {/if}
      </header>

      {#if !repo.models.length}
        <div class="px-6"><div class="alert">This repository has no complete GGUF model, only extra files.</div></div>
      {:else}
        <div class="px-6 pb-6">
          <div class="flex flex-wrap items-center justify-between gap-2 pb-2">
            <h2 class="font-semibold">Quantizations</h2>
            <label class="select w-auto select-sm">
              <span class="label">Fit for</span>
              <select bind:value={app.config.gpu} onchange={() => (app.config.gpus = Math.min(app.config.gpus, gpu.max))}>
                {#each app.gpus as g (g.id)}<option value={g.id}>{g.id} · {g.memory} GB</option>{/each}
              </select>
            </label>
          </div>
          <div class="overflow-x-auto rounded-box border border-base-300">
            <table class="table table-sm">
              <thead><tr><th>Quantization</th><th>File</th><th class="text-right">Size</th><th>On {app.config.gpus > 1 ? `${app.config.gpus}× ` : ''}{gpu.id}</th><th></th></tr></thead>
              <tbody>
                {#each repo.models as file (file.path)}
                  {const current = $derived(app.config.repo === repo.id && app.config.file === file.path)}
                  {const verdict = $derived(fit(file.size))}
                  <tr class={[current && 'bg-base-200']}>
                    <td class="font-medium whitespace-nowrap">{file.quant}</td>
                    <td class="max-w-0 truncate text-xs text-base-content/70 xl:w-1/2">
                      {file.path}{file.shards > 1 ? ` and ${file.shards - 1} more` : ''}
                    </td>
                    <td class="text-right whitespace-nowrap tabular-nums">{gb(file.size)}</td>
                    <td><span class={['badge badge-soft whitespace-nowrap', verdict.color]}>{verdict.text}</span></td>
                    <td class="text-right">
                      <button class={['btn btn-sm', current && 'btn-active']} onclick={() => chooseModel($state.snapshot(repo), file)}>
                        {current ? 'Selected' : 'Use'}
                      </button>
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </div>
      {/if}
    {/if}
  </section>
</div>
