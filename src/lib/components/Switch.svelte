<script>
  let { checked = $bindable(), label, hint = '', disabled = false } = $props()
</script>

<label class={['flex items-start gap-3 py-2', disabled ? 'cursor-not-allowed' : 'cursor-pointer']}>
  <input type="checkbox" class="toggle toggle-primary mt-0.5" bind:checked {disabled} />
  <span class="min-w-0">
    <span class="block text-sm font-medium">{label}</span>
    {#if hint}<span class="block text-xs text-base-content/70">{hint}</span>{/if}
  </span>
</label>
