<script>
  import Field from '../../components/Field.svelte'
  import Num from '../../components/Num.svelte'
  import Switch from '../../components/Switch.svelte'
  import { speed } from '../../format.js'
  import { app } from '../../state.svelte.js'

  const c = $derived(app.config)
  const gpu = $derived(app.gpus.find((g) => g.id === c.gpu))
  const REGION_NAMES = {
    'us-east': 'US East',
    'us-west': 'US West',
    'ca-central': 'Canada',
    'eu-west': 'Europe',
    'ap-south': 'Asia, south',
    'ap-southeast-2': 'Australia',
  }

  function choose(id) {
    c.gpu = id
    c.gpus = Math.min(c.gpus, app.gpus.find((g) => g.id === id).max)
  }
</script>

<div class="grid gap-6">
  <Field label="GPU" field="gpu">
    <div class="overflow-x-auto rounded-box border border-base-300">
      <table class="table table-sm">
        <thead><tr><th></th><th>Type</th><th class="text-right">Memory</th><th class="w-2/5">Used by these settings</th><th class="text-right">Tokens/s</th></tr></thead>
        <tbody>
          {#each app.gpus as g (g.id)}
            {const fit = $derived(app.plan?.gpus.find((f) => f.gpu === g.id))}
            {const share = $derived(fit?.used ?? 0)}
            <tr class={['cursor-pointer hover:bg-base-200', c.gpu === g.id && 'bg-base-200']} onclick={() => choose(g.id)}>
              <td class="w-10"><input type="radio" class="radio radio-sm radio-primary" name="gpu" checked={c.gpu === g.id} onchange={() => choose(g.id)} aria-label={g.id} /></td>
              <td class="font-medium whitespace-nowrap">{g.id}</td>
              <td class="text-right whitespace-nowrap tabular-nums">{g.memory * Math.min(c.gpus, g.max)} GB</td>
              <td>
                <span class="flex items-center gap-3">
                  <progress class={['progress', share > 1 ? 'progress-error' : share > 0.9 ? 'progress-warning' : 'progress-success']} value={Math.min(share, 1) * 100} max="100"></progress>
                  <span class="w-16 text-right text-xs whitespace-nowrap tabular-nums">{share > 1 ? 'Too small' : `${Math.round(share * 100)}%`}</span>
                </span>
              </td>
              <td class="text-right whitespace-nowrap tabular-nums">{fit?.speed ? `~${speed(fit.speed)}` : '—'}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p class="label whitespace-normal">
      Speed is a rough estimate from each GPU's memory bandwidth, for one request without drafting. Expect real numbers to differ
      by a third or so.
    </p>
  </Field>

  <div class="grid grid-cols-2 gap-x-6 gap-y-4 xl:grid-cols-3">
    <Field label="GPUs per container" field="gpus" hint={gpu.max > 1 ? `Up to ${gpu.max}. The model is split across them.` : 'One only for this type.'}>
      <Num bind:value={c.gpus} min={1} max={gpu.max} label="GPUs per container" />
    </Field>
    <Field label="CPU cores" field="cpu" hint="4 is enough when the model fits on the GPU.">
      <Num bind:value={c.cpu} min={1} max={64} label="CPU cores" />
    </Field>
    <Field label="Memory" field="memory_gb" hint="Holds the prompt cache and any layers kept off the GPU.">
      <Num bind:value={c.memory_gb} min={1} max={336} unit="GB" label="Memory" />
    </Field>
    <Field label="Sleep after" field="idle_minutes" hint="Idle time before the GPU is released.">
      <Num bind:value={c.idle_minutes} min={1} max={60} unit="minutes" label="Sleep after" />
    </Field>
    <Field label="Always-on containers" field="min_containers" hint="0 lets the server sleep when idle.">
      <Num bind:value={c.min_containers} max={100} label="Always-on containers" />
    </Field>
    <Field label="Most containers" field="max_containers" hint="Extra copies start under load. 0 is no limit.">
      <Num bind:value={c.max_containers} max={1000} label="Most containers" />
    </Field>
    <Field label="Region" field="region" hint="Pick the closest to you.">
      <select class="select w-full" bind:value={c.region}>
        {#each app.regions as r (r)}<option value={r}>{REGION_NAMES[r] ?? r}</option>{/each}
      </select>
    </Field>
    <Field label="Server name" field="app_name" hint="The Modal app. The same name updates it.">
      <input class="input w-full" bind:value={c.app_name} spellcheck="false" />
    </Field>
    <Field label="Model name in the API" field="alias" hint="What clients send as “model”.">
      <input class="input w-full" bind:value={c.alias} spellcheck="false" />
    </Field>
  </div>

  <Field label="Access" field="public">
    <Switch bind:checked={c.public} label="Public server" hint="Off: every request needs a Modal proxy token. MServer sends it for you." />
  </Field>
</div>
