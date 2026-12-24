<script>
  import Field from '../../components/Field.svelte'
  import Num from '../../components/Num.svelte'
  import Switch from '../../components/Switch.svelte'
  import { gb } from '../../format.js'
  import { app } from '../../state.svelte.js'

  const c = $derived(app.config)
  const own = $derived(app.repo?.id === c.repo ? app.repo : null)

  function setProjector(value) {
    c.mmproj = value
    c.mmproj_size =
      value === 'none' ? 0 : ((value === 'auto' ? own?.projectors.at(-1) : own?.projectors.find((p) => p.path === value))?.size ?? 0)
  }

  function reset() {
    const keep = ['repo', 'file', 'quant', 'size', 'mmproj', 'mmproj_size', 'app_name', 'alias']
    Object.assign(c, $state.snapshot(app.defaults), Object.fromEntries(keep.map((k) => [k, c[k]])))
  }
</script>

<div class="grid gap-6">
  <div class="grid grid-cols-2 gap-x-6 gap-y-4">
    <Field label="Vision" hint={own && !own.projectors.length ? 'This repository has no vision file.' : 'The file that lets the model see images.'}>
      <select class="select w-full" value={c.mmproj} onchange={(e) => setProjector(e.currentTarget.value)} disabled={own && !own.projectors.length}>
        <option value="auto">Automatic</option>
        <option value="none">Off</option>
        {#each own?.projectors ?? [] as p (p.path)}<option value={p.path}>{p.path} · {gb(p.size)}</option>{/each}
      </select>
    </Field>
    <Field label="Layers on the GPU" field="gpu_layers" hint="auto, all, or a number.">
      <input class="input w-full" bind:value={c.gpu_layers} spellcheck="false" />
    </Field>
    <Field label="Expert layers on the CPU" hint={app.header && !app.header.experts ? 'Only for mixture-of-experts models; this isn’t one.' : 'Frees GPU memory for big mixture-of-experts models, at some speed.'}>
      <Num bind:value={c.cpu_moe_layers} max={1000} label="Expert layers on the CPU" />
    </Field>
    <Field label="CPU threads" hint="0 is automatic.">
      <Num bind:value={c.threads} max={128} label="CPU threads" />
    </Field>
    {#if c.gpus > 1}
      <Field label="Split across GPUs" hint="By tensor can be faster; by layer works with every model.">
        <select class="select w-full" bind:value={c.split_mode}>
          <option value="layer">By layer</option><option value="row">By row</option><option value="tensor">By tensor</option><option value="none">Don't split</option>
        </select>
      </Field>
    {/if}
  </div>

  <Switch bind:checked={c.metrics} label="Prometheus metrics" hint="Adds a /metrics page to the server." />

  <Field label="Extra llama.cpp arguments" field="extra_args" hint="Added at the end, so they override the settings above.">
    <textarea class="textarea w-full font-mono text-sm" rows="3" placeholder="--rope-scaling yarn --rope-scale 2" bind:value={c.extra_args} spellcheck="false"></textarea>
  </Field>

  <div><button class="btn btn-sm" onclick={reset}>Reset all settings</button></div>
</div>
