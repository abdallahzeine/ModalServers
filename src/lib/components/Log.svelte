<script>
  // Command output that stays scrolled to the end unless the user scrolls up.
  let { lines, class: height = 'h-72', empty = 'Waiting for output…' } = $props()
  const MAX_LINES = 2000
  let box = $state()
  let follow = $state(true)
  const text = $derived(lines.slice(-MAX_LINES).join('\n'))

  $effect(() => {
    text
    if (follow && box) box.scrollTop = box.scrollHeight
  })
</script>

<div
  bind:this={box}
  onscroll={({ currentTarget: el }) => (follow = el.scrollHeight - el.scrollTop - el.clientHeight < 24)}
  class={['overflow-auto rounded-box bg-neutral p-4 text-neutral-content', height]}
  role="log"
>
  <pre class="font-mono text-xs leading-relaxed whitespace-pre-wrap wrap-anywhere">{text || empty}</pre>
</div>
