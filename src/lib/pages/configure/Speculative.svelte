<script>
  import { api } from '../../api.js'
  import Field from '../../components/Field.svelte'
  import Num from '../../components/Num.svelte'
  import { gb } from '../../format.js'
  import { app } from '../../state.svelte.js'

  const c = $derived(app.config)
  const METHODS = [
    ['none', 'Off'],
    ['draft-mtp', 'MTP (multi-token prediction)'],
    ['draft-simple', 'Draft model'],
    ['draft-eagle3', 'EAGLE-3'],
    ['draft-dflash', 'DFlash'],
    ['draft-dflash2', 'DFlash 2'],
    ['draft-dspark', 'DSpark'],
    ['draft-lilicorr', 'LiliCorr'],
  ]
  const NGRAMS = [
    ['none', 'Off'],
    ['ngram-mod', 'Shared pool (ngram-mod)'],
    ['ngram-simple', 'Simple (ngram-simple)'],
    ['ngram-map-k', 'Keyed (ngram-map-k)'],
    ['ngram-map-k4v', 'Keyed, 4 values (ngram-map-k4v)'],
    ['ngram-cache', 'Statistics (ngram-cache)'],
  ]

  // Where the draft comes from. The config only stores the result: a repository and a file, both may be empty.
  let source = $state(app.config.draft_repo ? 'other' : app.config.draft_file ? 'repo' : 'auto')
  let otherId = $state(app.config.draft_repo)
  let other = $state({ repo: null, error: '', loading: false })

  const own = $derived(app.repo?.id === c.repo ? app.repo : null)
  /** The file llama.cpp picks by itself: one from the model's repository, before any layers in the model file. */
  const found = (kind) => own?.drafts.find((d) => d.kind === kind)
  /** Every file that could be a draft, likely ones first. */
  const choices = (repo) => [...repo.drafts, ...repo.models]

  const builtin = $derived(app.header?.builtin_mtp && !found('draft-mtp'))

  function setSource(value) {
    source = value
    Object.assign(c, { draft_repo: '', draft_file: '', draft_size: value === 'auto' ? (found(c.draft_type)?.size ?? 0) : 0 })
    if (value === 'repo' && own?.drafts.length) pick(own, (own.drafts.find((d) => d.kind === c.draft_type) ?? own.drafts[0]).path)
    if (value === 'other' && other.repo) pickBest(other.repo)
  }

  function pick(repo, path) {
    const file = choices(repo).find((f) => f.path === path)
    c.draft_file = path
    c.draft_size = file?.size ?? 0
    if (file?.kind) c.draft_type = file.kind
  }

  function pickBest(repo) {
    c.draft_repo = repo.id
    const best = repo.drafts.find((d) => d.kind === c.draft_type) ?? repo.drafts[0] ?? repo.models[0]
    if (best) pick(repo, best.path)
  }

  async function lookUp(event) {
    event?.preventDefault()
    const id = otherId.trim().replace(/^https?:\/\/huggingface\.co\//, '').split('/').slice(0, 2).join('/')
    otherId = id
    other = { repo: null, error: '', loading: true }
    try {
      const repo = await api.repo(id)
      other = { repo, error: choices(repo).length ? '' : 'This repository has no GGUF files.', loading: false }
      if (event) pickBest(repo)
    } catch (error) {
      other = { repo: null, error: String(error), loading: false }
    }
  }
  if (app.config.draft_repo) lookUp()

  function setMethod(kind) {
    c.draft_type = kind
    if (source === 'auto') setSource('auto')
    if (source === 'repo') Object.assign(c, { draft_file: found(kind)?.path ?? '', draft_size: found(kind)?.size ?? 0 })
  }

  /** One click for a file found next to the model. */
  function useFile(file) {
    source = 'repo'
    c.draft_repo = ''
    pick(own, file.path)
  }
  function useBuiltin() {
    source = 'auto'
    Object.assign(c, { draft_type: 'draft-mtp', draft_repo: '', draft_file: '', draft_size: 0 })
  }
  const NAMES = Object.fromEntries(METHODS)
</script>

<div class="grid gap-6">
  <p class="max-w-prose text-sm">
    A small predictor guesses several tokens ahead and the model checks them in one step. Answers stay the same; they can arrive
    faster.
  </p>

  {#if builtin || own?.drafts.length}
    <ul class="list rounded-box border border-base-300">
      <li class="p-4 pb-2 text-sm font-semibold">Available for this model</li>
      {#if builtin}
        {const active = $derived(c.draft_type === 'draft-mtp' && !c.draft_repo && !c.draft_file)}
        <li class="list-row items-center">
          <span class={['status', active ? 'status-success' : 'status-neutral']}></span>
          <div><p class="font-medium">Built-in MTP</p><p class="text-xs">Layers inside {c.file.split('/').at(-1)}</p></div>
          <button class="btn btn-sm" disabled={active} onclick={useBuiltin}>{active ? 'In use' : 'Use'}</button>
        </li>
      {/if}
      {#each own?.drafts ?? [] as file (file.path)}
        {const active = $derived(c.draft_type === file.kind && !c.draft_repo && c.draft_file === file.path)}
        <li class="list-row items-center">
          <span class={['status', active ? 'status-success' : 'status-neutral']}></span>
          <div class="min-w-0"><p class="font-medium">{NAMES[file.kind]}</p><p class="truncate text-xs">{file.path} · {gb(file.size)}</p></div>
          <button class="btn btn-sm" disabled={active} onclick={() => useFile(file)}>{active ? 'In use' : 'Use'}</button>
        </li>
      {/each}
    </ul>
  {/if}

  <Field label="Method" field="draft_type" hint="The predictor must be made for this exact model.">
    <select class="select w-full max-w-md" value={c.draft_type} onchange={(e) => setMethod(e.currentTarget.value)}>
      {#each METHODS as [value, label] (value)}<option {value}>{label}</option>{/each}
    </select>
  </Field>

  {#if c.draft_type !== 'none'}
    <Field label="Where it comes from">
      <div class="tabs-box tabs w-fit" role="tablist">
        {#each [['auto', 'Automatic'], ['repo', 'This repository'], ['other', 'Another repository']] as [value, label] (value)}
          <input type="radio" name="draft_source" class="tab" aria-label={label} checked={source === value} onchange={() => setSource(value)} />
        {/each}
      </div>
    </Field>

    {#if source === 'auto'}
      <p class="-mt-3 text-sm">
        {#if found(c.draft_type)}Uses {found(c.draft_type).path} from this repository.
        {:else if c.draft_type === 'draft-mtp' && app.header?.builtin_mtp}Uses the MTP layers inside the model file.
        {:else}llama.cpp looks for a matching file in {c.repo}, but none is listed there.{/if}
      </p>
    {:else if source === 'repo'}
      <Field label="File" field="draft_file">
        {#if own}
          <select class="select w-full" value={c.draft_file} onchange={(e) => pick(own, e.currentTarget.value)}>
            <option value="" disabled>Choose a file</option>
            {#each choices(own) as f (f.path)}<option value={f.path}>{f.path} · {gb(f.size)}</option>{/each}
          </select>
        {:else}
          <input class="input w-full" placeholder="MTP/mtp-model-Q8_0.gguf" bind:value={c.draft_file} spellcheck="false" />
        {/if}
      </Field>
    {:else}
      <div class="grid gap-4">
        <Field label="Hugging Face repository" field="draft_repo" hint="Paste an id or a link, then look it up.">
          <form class="join w-full" onsubmit={lookUp}>
            <input class="input join-item flex-1" placeholder="owner/model-MTP-GGUF" bind:value={otherId} spellcheck="false" aria-label="Hugging Face repository" />
            <button class="btn join-item" disabled={!otherId.trim() || other.loading}>
              {#if other.loading}<span class="loading loading-xs"></span>{/if}Look up
            </button>
          </form>
        </Field>
        {#if other.error}
          <div class="alert alert-soft alert-error" role="alert"><span class="text-base-content">{other.error}</span></div>
        {:else if other.repo}
          <Field label="File" field="draft_file">
            <select class="select w-full" value={c.draft_file} onchange={(e) => pick(other.repo, e.currentTarget.value)}>
              {#each choices(other.repo) as f (f.path)}<option value={f.path}>{f.path} · {gb(f.size)}</option>{/each}
            </select>
          </Field>
        {/if}
      </div>
    {/if}

    <Field label="Tokens to guess at a time" field="draft_max" hint="More helps with predictable text such as code. Too many wastes work: 2 to 4 suits most MTP heads.">
      <div class="flex items-center gap-4">
        <input type="range" class="range min-w-0 flex-1 range-primary range-sm" min="1" max="16" bind:value={c.draft_max} aria-label="Tokens to guess at a time" />
        <div class="w-28"><Num bind:value={c.draft_max} min={1} max={64} label="Tokens to guess at a time" /></div>
      </div>
    </Field>
    <div class="grid grid-cols-2 gap-x-6 gap-y-4">
      <Field label="Fewest tokens" hint="Skip shorter guesses.">
        <Num bind:value={c.draft_min} max={64} label="Fewest tokens" />
      </Field>
      <Field label="Stop guessing below" field="draft_p_min" hint="Predictor confidence from 0 to 1. 0 never stops early.">
        <Num bind:value={c.draft_p_min} max={1} step={0.05} label="Stop guessing below" />
      </Field>
      <Field label="How it guesses" hint="By probability can fit better at higher temperatures.">
        <select class="select w-full" bind:value={c.draft_sampling}>
          <option value="greedy">Most likely token</option><option value="probabilistic">By probability</option>
        </select>
      </Field>
      <Field label="Draft cache type" hint="Context memory of the predictor.">
        <select class="select w-full" bind:value={c.draft_cache_type}>
          {#each app.cacheTypes as t (t)}<option value={t}>{t}</option>{/each}
        </select>
      </Field>
    </div>
  {/if}

  <Field label="Repeat from the conversation" field="ngram_type" hint="Guesses by finding earlier matching text. Needs no extra file, works with any model, and helps when editing code or documents.">
    <select class="select w-full max-w-md" bind:value={c.ngram_type}>
      {#each NGRAMS as [value, label] (value)}<option {value}>{label}</option>{/each}
    </select>
  </Field>
</div>
