<script>
  import Field from '../../components/Field.svelte'
  import Num from '../../components/Num.svelte'
  import Switch from '../../components/Switch.svelte'
  import { app } from '../../state.svelte.js'

  const c = $derived(app.config)
  const PRESETS = [
    [0, 'Off'],
    [2048, '2 GB'],
    [4096, '4 GB'],
    [8192, '8 GB'],
    [16384, '16 GB'],
    [-1, 'No limit'],
  ]
</script>

<div class="grid gap-6">
  <Switch
    bind:checked={c.cache_prompt}
    label="Reuse earlier prompts"
    hint="A follow-up message only processes its new tokens instead of the whole conversation."
  />

  {#if c.cache_prompt}
    <Field label="Cache in container memory" field="cache_ram" hint="Keeps conversations that no longer fit on the GPU, so returning to one is quick.">
      <div class="flex flex-wrap items-center gap-3">
        <div class="join">
          {#each PRESETS as [value, label] (value)}
            <input type="radio" name="cache_ram" class="btn join-item" aria-label={label} checked={c.cache_ram === value} onchange={() => (c.cache_ram = value)} />
          {/each}
        </div>
        <div class="w-40"><Num bind:value={c.cache_ram} min={-1} max={344064} unit="MiB" label="Cache in container memory" /></div>
      </div>
    </Field>

    <div class="grid grid-cols-2 gap-x-6 gap-y-4">
      <Field label="Cache on disk" field="cache_disk" hint="Experimental. Keeps prompts on the Modal volume, so they survive a sleep. 0 is off.">
        <Num bind:value={c.cache_disk} max={1048576} unit="MiB" label="Cache on disk" />
      </Field>
      <Field label="Reuse moved text" hint="Shortest run of tokens to reuse after an edit earlier in the prompt. 0 is off, 256 is a good start.">
        <Num bind:value={c.cache_reuse} max={65536} unit="tokens" label="Reuse moved text" />
      </Field>
      <Field label="Context checkpoints" hint="Snapshots per request slot. Hybrid and sliding-window models need them to go back in a conversation.">
        <Num bind:value={c.ctx_checkpoints} max={1024} label="Context checkpoints" />
      </Field>
    </div>
  {/if}
</div>
