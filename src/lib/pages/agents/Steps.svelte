<script>
  // Numbered instructions, for the guides and for connecting an agent by hand.
  import Copy from '@lucide/svelte/icons/copy'
  import { copy } from '../../state.svelte.js'
  import Code from './Code.svelte'

  let { steps } = $props()
</script>

<ol class={['grid min-w-0 gap-3 text-sm', steps.length > 1 && 'list-decimal pl-5']}>
  {#each steps as step, i (i)}
    <li class="min-w-0">
      <p>{step.text}</p>
      {#if step.file}<p class="mt-1 font-mono text-xs wrap-anywhere">{step.file}</p>{/if}
      {#if step.code}<div class="mt-2"><Code code={step.code} file={step.file} /></div>{/if}
      {#if step.fields}
        <dl class="mt-2 grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-3 gap-y-1">
          {#each step.fields as [label, value] (label)}
            <dt>{label}</dt>
            <dd class="font-mono text-xs wrap-anywhere">{value}</dd>
            <dd><button class="btn btn-xs" onclick={() => copy(value, label)} aria-label="Copy {label}"><Copy class="size-3" />Copy</button></dd>
          {/each}
        </dl>
      {/if}
    </li>
  {/each}
</ol>
