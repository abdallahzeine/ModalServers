<script>
  // GPU memory the model is expected to take, by part.
  import { gb } from '../format.js'
  import { app } from '../state.svelte.js'

  const m = $derived(app.plan.memory)
  const parts = $derived(
    [
      { name: 'Weights', size: m.weights, color: 'bg-primary' },
      { name: 'Vision', size: m.vision, color: 'bg-info' },
      { name: 'Draft', size: m.draft, color: 'bg-accent' },
      { name: 'Context', size: m.context, color: 'bg-secondary' },
      { name: 'Working memory', size: m.working, color: 'bg-neutral' },
    ].filter((p) => p.size > 0),
  )
  const scale = $derived(Math.max(m.total, m.available))
  const over = $derived(m.total > m.available)
</script>

<div>
  <div class="flex items-baseline justify-between gap-2 text-sm">
    <span class="font-medium">GPU memory</span>
    <span class={['tabular-nums', over && 'font-semibold text-error']}>
      {m.context_upper_bound ? 'up to ' : '~'}{gb(m.total)} of {gb(m.available)}
    </span>
  </div>
  <div class="mt-2 flex h-3 overflow-hidden rounded-selector bg-base-300" role="img" aria-label="Estimated GPU memory use">
    {#each parts as part (part.name)}
      <div class={part.color} style:width="{(part.size / scale) * 100}%"></div>
    {/each}
  </div>
  <ul class="mt-3 grid gap-1 text-xs">
    {#each parts as part (part.name)}
      <li class="flex items-center gap-2">
        <span class={['size-2 rounded-selector', part.color]}></span>
        <span class="flex-1">{part.name}</span>
        <span class="tabular-nums">{gb(part.size)}</span>
      </li>
    {/each}
  </ul>
  {#if app.headerState === 'loading'}
    <p class="mt-2 flex items-center gap-2 text-xs"><span class="loading loading-xs"></span> Reading the model header…</p>
  {:else if app.config.file && !m.context_known}
    <p class="mt-2 text-xs">Context memory is unknown for this model and not counted.</p>
  {/if}
</div>
