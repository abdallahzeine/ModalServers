<script>
  // A labelled setting with its explanation and the problem the Rust side found with it, if any.
  import { app } from '../state.svelte.js'

  let { field = '', label, hint = '', children } = $props()
  const problem = $derived(field && app.plan?.problems.find((p) => p.field === field))
</script>

<fieldset class="fieldset min-w-0 content-start">
  <legend class="fieldset-legend">{label}</legend>
  {@render children()}
  {#if problem}
    <p class={['label whitespace-normal', problem.error ? 'text-error' : 'text-base-content']} role="alert">
      <span class={['status', problem.error ? 'status-error' : 'status-warning']}></span>
      <span class="flex-1">{problem.message}</span>
    </p>
  {:else if hint}
    <p class="label whitespace-normal">{hint}</p>
  {/if}
</fieldset>
