<script>
  import Field from '../../components/Field.svelte'
  import Num from '../../components/Num.svelte'
  import Switch from '../../components/Switch.svelte'
  import { gb, tokens } from '../../format.js'
  import { app } from '../../state.svelte.js'

  const c = $derived(app.config)
  const max = $derived(app.header?.context_length ?? app.repo?.context_length ?? 1048576)
  const stops = $derived([...[2, 4, 8, 16, 32, 64, 128, 256, 512, 1024].map((k) => k * 1024).filter((n) => n < max), max])
  /** Slider position; sizes between two stops show at the lower one. */
  const position = $derived(Math.max(0, stops.findLastIndex((n) => n <= c.ctx)))

  const CACHE_NAMES = { f32: 'f32 · double size', f16: 'f16 · full quality', q8_0: 'q8_0 · half size', q4_0: 'q4_0 · quarter size' }
  // The usual ones first.
  const types = $derived([...new Set(['f16', 'q8_0', 'q4_0', ...app.cacheTypes])])
</script>

<div class="grid gap-6">
  <Field label="Context per request" field="ctx" hint="How many tokens a conversation can hold, prompt and answer together.">
    <div class="flex items-center gap-4">
      <div class="min-w-0 flex-1">
        <input
          type="range"
          class="range w-full range-primary range-sm"
          min="0"
          max={stops.length - 1}
          value={position}
          oninput={(e) => (c.ctx = stops[+e.currentTarget.value])}
          aria-label="Context per request"
          aria-valuetext={tokens(c.ctx)}
        />
        <div class="mt-1 flex justify-between px-1 text-xs tabular-nums">
          {#each stops as stop (stop)}<span class="w-0 text-center"><span class="-translate-x-1/2 inline-block">{tokens(stop)}</span></span>{/each}
        </div>
      </div>
      <div class="w-40 shrink-0"><Num bind:value={c.ctx} min={256} max={16777216} unit="tokens" label="Context in tokens" /></div>
    </div>
  </Field>

  <div class="grid grid-cols-2 gap-x-6 gap-y-4">
    <Field label="Parallel requests" field="parallel" hint="Each one gets the full context above, so memory grows with it.">
      <Num bind:value={c.parallel} min={1} max={64} label="Parallel requests" />
    </Field>
    <Field label="Total context memory" hint={`${tokens(c.ctx * c.parallel)} tokens in all.`}>
      <p class="flex h-10 items-center text-lg font-semibold tabular-nums">
        {app.plan?.memory.context_known ? (app.plan.memory.context_upper_bound ? 'up to ' : '') + gb(app.plan.memory.context) : 'Unknown'}
      </p>
    </Field>
    <Field label="Key cache type" field="cache_type_k" hint="Smaller types save GPU memory and can cost some accuracy.">
      <select class="select w-full" bind:value={c.cache_type_k}>
        {#each types as t (t)}<option value={t}>{CACHE_NAMES[t] ?? t}</option>{/each}
      </select>
    </Field>
    <Field label="Value cache type" field="cache_type_v" hint="Usually the same as the key type. Smaller types need flash attention.">
      <select class="select w-full" bind:value={c.cache_type_v}>
        {#each types as t (t)}<option value={t}>{CACHE_NAMES[t] ?? t}</option>{/each}
      </select>
    </Field>
    <Field label="Flash attention" hint="Faster and smaller for most models.">
      <select class="select w-full" bind:value={c.flash_attn}>
        <option value="auto">Automatic</option><option value="on">On</option><option value="off">Off</option>
      </select>
    </Field>
    <div class="hidden sm:block"></div>
    <Field label="Batch size" hint="Prompt tokens handled at once.">
      <Num bind:value={c.batch} min={32} max={65536} step={1} unit="tokens" label="Batch size" />
    </Field>
    <Field label="Physical batch size" field="ubatch" hint="Larger reads long prompts faster and uses more GPU memory.">
      <Num bind:value={c.ubatch} min={32} max={65536} step={1} unit="tokens" label="Physical batch size" />
    </Field>
  </div>

  <div class="grid gap-1">
    <Switch bind:checked={c.kv_offload} label="Keep the context on the GPU" hint="Off moves it to container memory: room for bigger models, but much slower." />
    <Switch bind:checked={c.kv_unified} label="Share one context pool" hint="Parallel requests take what they need from the total instead of a fixed part each." />
    <Switch bind:checked={c.context_shift} label="Slide the context when it is full" hint="Drops the oldest tokens instead of ending the answer. Not every model supports it." />
    <Switch bind:checked={c.swa_full} label="Full sliding-window cache" hint="For models with a sliding window: more memory, better prompt reuse." />
  </div>
</div>
