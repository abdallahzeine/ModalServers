<script>
  import Copy from '@lucide/svelte/icons/copy'
  import { copy } from '../../state.svelte.js'

  let { code, file = '' } = $props()
</script>

<div class="flex min-w-0 items-start gap-2 rounded-box bg-neutral p-3 text-neutral-content">
  <pre class="min-w-0 flex-1 font-mono text-xs whitespace-pre-wrap wrap-anywhere">{code}</pre>
  <button class="btn shrink-0 btn-xs" onclick={() => copy(code, 'Code')} aria-label={file ? `Copy the code for ${file}` : 'Copy code'}>
    <Copy class="size-3" />Copy
  </button>
</div>
