<script>
  import Field from '../../components/Field.svelte'
  import Num from '../../components/Num.svelte'
  import { app } from '../../state.svelte.js'

  const c = $derived(app.config)
  const SAMPLING = [
    { key: 'temperature', label: 'Temperature', max: 5, step: 0.05, hint: 'Lower is more focused.' },
    { key: 'top_p', label: 'Top P', max: 1, step: 0.01, hint: 'Keep the most likely tokens up to this total.' },
    { key: 'top_k', label: 'Top K', max: 100000, step: 1, hint: 'Keep this many tokens. 0 keeps all.' },
    { key: 'min_p', label: 'Min P', max: 1, step: 0.01, hint: 'Drop tokens this much less likely than the best.' },
    { key: 'repeat_penalty', label: 'Repeat penalty', max: 3, step: 0.05, hint: '1 is off.' },
    { key: 'presence_penalty', label: 'Presence penalty', min: -2, max: 2, step: 0.1, hint: '0 is off.' },
    { key: 'frequency_penalty', label: 'Frequency penalty', min: -2, max: 2, step: 0.1, hint: '0 is off.' },
    { key: 'max_tokens', label: 'Longest answer', min: 1, max: 1048576, step: 1, hint: 'In tokens.' },
    { key: 'seed', label: 'Seed', max: 4294967295, step: 1, hint: 'Same seed, same answer.' },
  ]
</script>

<div class="grid gap-8">
  <section>
    <h2 class="font-semibold">Sampling defaults</h2>
    <p class="text-sm">For requests that don't set their own. Leave a field empty to use the model's default.</p>
    <div class="mt-2 grid grid-cols-2 gap-x-6 gap-y-4 xl:grid-cols-3">
      {#each SAMPLING as s (s.key)}
        <Field label={s.label} hint={s.hint}>
          <Num bind:value={c[s.key]} min={s.min ?? 0} max={s.max} step={s.step} optional placeholder="Default" label={s.label} />
        </Field>
      {/each}
    </div>
  </section>

  <section>
    <h2 class="font-semibold">Thinking</h2>
    <div class="mt-2 grid grid-cols-2 gap-x-6 gap-y-4 xl:grid-cols-3">
      <Field label="Thinking" hint="For models that can reason first.">
        <select class="select w-full" bind:value={c.reasoning}>
          <option value="auto">Model decides</option><option value="on">On</option><option value="off">Off</option>
        </select>
      </Field>
      <Field label="Effort" hint="Only for models with effort levels.">
        <select class="select w-full" bind:value={c.reasoning_effort}>
          {#each ['default', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max'] as level (level)}<option value={level} class="capitalize">{level}</option>{/each}
        </select>
      </Field>
      <Field label="Thinking limit" hint="-1 is no limit, 0 ends it at once.">
        <Num bind:value={c.reasoning_budget} min={-1} max={1048576} unit="tokens" label="Thinking limit" />
      </Field>
    </div>
  </section>

  <Field label="Chat template options" field="template_kwargs" hint={'A JSON object for the model’s template, such as {"enable_thinking": false}.'}>
    <textarea class="textarea w-full font-mono text-sm" rows="3" placeholder={'{"enable_thinking": false}'} bind:value={c.template_kwargs} spellcheck="false"></textarea>
  </Field>
</div>
