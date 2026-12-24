<script module>
  let tab = $state('hardware')
</script>

<script>
  import Copy from '@lucide/svelte/icons/copy'
  import Rocket from '@lucide/svelte/icons/rocket'
  import { api } from '../api.js'
  import MemoryBar from '../components/MemoryBar.svelte'
  import { gb, shell, speed, tokens } from '../format.js'
  import { app, attempt, chooseModel, copy, deploy } from '../state.svelte.js'
  import Cache from './configure/Cache.svelte'
  import Context from './configure/Context.svelte'
  import Engine from './configure/Engine.svelte'
  import Generation from './configure/Generation.svelte'
  import Hardware from './configure/Hardware.svelte'
  import Speculative from './configure/Speculative.svelte'

  const TABS = [
    { id: 'hardware', label: 'Hardware', view: Hardware, fields: ['app_name', 'alias', 'gpu', 'gpus', 'cpu', 'memory_gb', 'region', 'idle_minutes', 'min_containers', 'public'] },
    { id: 'context', label: 'Context', view: Context, fields: ['ctx', 'parallel', 'cache_type_k', 'cache_type_v', 'ubatch'] },
    { id: 'cache', label: 'Prompt cache', view: Cache, fields: ['cache_ram', 'cache_disk'] },
    { id: 'speculative', label: 'MTP and drafts', view: Speculative, fields: ['draft_type', 'draft_repo', 'draft_file', 'draft_max', 'draft_p_min', 'ngram_type'] },
    { id: 'generation', label: 'Generation', view: Generation, fields: ['template_kwargs'] },
    { id: 'engine', label: 'Engine', view: Engine, fields: ['gpu_layers', 'extra_args'] },
  ]
  const c = $derived(app.config)
  const View = $derived(TABS.find((t) => t.id === tab).view)
  const problems = $derived(app.plan?.problems ?? [])
  const errors = $derived(problems.filter((p) => p.error))
  const command = $derived(app.plan ? shell(['llama-server', ...app.plan.command]) : '')
  const existing = $derived(app.servers.some((s) => !s.external && s.name === c.app_name && s.profile === app.account?.profile))
  const over = $derived(app.plan && app.plan.memory.total > app.plan.memory.available)
  const fit = $derived(app.plan?.gpus.find((f) => f.gpu === c.gpu))
  const ready = $derived(app.account?.version && app.account.profiles.length)

  const worst = (t) => {
    const mine = problems.filter((p) => t.fields.includes(p.field))
    return mine.some((p) => p.error) ? 'status-error' : mine.length ? 'status-warning' : ''
  }
</script>

{#if !c.repo}
  <div class="flex h-full items-center justify-center p-8">
    <div class="max-w-sm text-center">
      <h1 class="text-xl font-bold">No model chosen yet</h1>
      <p class="mt-2 mb-4">Pick a model and quantization first. Its hardware and llama.cpp settings are here afterwards.</p>
      <button class="btn btn-primary" onclick={() => (app.page = 'models')}>Choose a model</button>
    </div>
  </div>
{:else}
  <div class="flex h-full">
    <div class="flex min-w-0 flex-1 flex-col">
      <header class="flex flex-wrap items-center gap-3 px-6 pt-5 pb-3">
        <div class="min-w-0 flex-1">
          <h1 class="truncate text-xl font-bold">{c.repo.split('/')[1]}</h1>
          <p class="truncate text-sm">{c.quant} · {gb(c.size)}{app.header?.context_length ? ` · ${tokens(app.header.context_length)} context` : ''}</p>
        </div>
        {#if app.repo?.id === c.repo}
          <select
            class="select w-52 select-sm"
            aria-label="Quantization"
            value={c.file}
            onchange={(e) => chooseModel($state.snapshot(app.repo), app.repo.models.find((m) => m.path === e.target.value))}
          >
            {#each app.repo.models as m (m.path)}<option value={m.path}>{m.quant} · {gb(m.size)}</option>{/each}
          </select>
        {/if}
        <button class="btn btn-sm" onclick={() => (app.page = 'models')}>Change model</button>
      </header>
      <div role="tablist" class="tabs-border tabs overflow-x-auto border-b border-base-300 px-4">
        {#each TABS as t (t.id)}
          <button role="tab" class={['tab gap-2 whitespace-nowrap', tab === t.id && 'tab-active']} aria-selected={tab === t.id} onclick={() => (tab = t.id)}>
            {t.label}
            {#if worst(t)}<span class={['status', worst(t)]}></span>{/if}
          </button>
        {/each}
      </div>
      <div class="min-h-0 flex-1 overflow-y-auto p-6">
        <div class="max-w-3xl"><View /></div>
      </div>
    </div>

    <aside class="flex w-72 shrink-0 flex-col border-l xl:w-80 border-base-300 bg-base-200">
      <div class="grid min-h-0 flex-1 content-start gap-5 overflow-y-auto p-5">
        {#if app.plan}
          <MemoryBar />
          {#if over}
            <div class="alert alert-soft alert-warning" role="alert">
              <span class="text-base-content">Too big for the GPU. llama.cpp will move part of the model to the CPU, which is much slower.</span>
            </div>
          {/if}
        {/if}
        <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
          <dt>GPU</dt><dd class="text-right font-medium">{c.gpus > 1 ? `${c.gpus}× ` : ''}{c.gpu}</dd>
          <dt>Speed</dt>
          <dd class="text-right font-medium">
            {#if fit?.speed}~{speed(fit.speed)} tokens/s{#if speed(fit.speed_full) !== speed(fit.speed)}<br /><span class="text-xs font-normal">~{speed(fit.speed_full)} with a full context</span>{/if}
            {:else if app.headerState === 'loading'}<span class="loading loading-xs"></span>{:else if over}Slow, partly on the CPU{:else}Unknown{/if}
          </dd>
          <dt>Context</dt><dd class="text-right font-medium">{c.parallel > 1 ? `${c.parallel} × ` : ''}{tokens(c.ctx)}</dd>
          <dt>Drafting</dt>
          <dd class="text-right font-medium">{[c.draft_type, c.ngram_type].filter((t) => t !== 'none').map((t) => t.replace('draft-', '').replace('mtp', 'MTP')).join(' + ') || 'Off'}</dd>
          <dt>Sleeps after</dt><dd class="text-right font-medium">{c.min_containers ? 'Never' : `${c.idle_minutes} min idle`}</dd>
          <dt>llama.cpp</dt><dd class="text-right font-medium">Newest release</dd>
          <dt>Access</dt><dd class="text-right font-medium">{c.public ? 'Public' : 'Token required'}</dd>
        </dl>
        <details class="collapse-arrow collapse border border-base-300 bg-base-100">
          <summary class="collapse-title min-h-0 py-3 text-sm font-medium">llama.cpp command</summary>
          <div class="collapse-content">
            <pre class="font-mono text-xs whitespace-pre-wrap wrap-anywhere">{command}</pre>
            <div class="mt-3 flex gap-2">
              <button class="btn btn-xs" onclick={() => copy(command, 'Command')}><Copy class="size-3" />Command</button>
              <button class="btn btn-xs" onclick={() => attempt(async () => copy(await api.renderScript($state.snapshot(c)), 'Modal script'))}><Copy class="size-3" />Modal script</button>
            </div>
          </div>
        </details>
      </div>
      <div class="grid gap-3 border-t border-base-300 p-5">
        {#if errors.length}
          <p class="text-sm text-error" role="alert">{errors[0].message}</p>
        {:else if app.account && !ready}
          <p class="text-sm">Connect Modal in <button class="link" onclick={() => (app.page = 'settings')}>Settings</button> to deploy.</p>
        {/if}
        <button class="btn btn-block btn-primary" disabled={!app.plan || errors.length > 0 || !ready || app.deploy.running} onclick={deploy}>
          {#if app.deploy.running}<span class="loading loading-sm"></span>Deploying…{:else}<Rocket class="size-4" />{existing ? 'Update server' : 'Deploy to Modal'}{/if}
        </button>
      </div>
    </aside>
  </div>
{/if}
