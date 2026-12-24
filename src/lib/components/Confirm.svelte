<script>
  let { open = $bindable(false), title, action, onconfirm, children } = $props()
  let dialog = $state()

  $effect(() => {
    if (open) dialog.showModal()
    else dialog.close()
  })
</script>

<dialog bind:this={dialog} class="modal" onclose={() => (open = false)}>
  <div class="modal-box">
    <h3 class="text-lg font-bold">{title}</h3>
    <div class="py-4">{@render children()}</div>
    <form method="dialog" class="modal-action">
      <button class="btn">Cancel</button>
      <button class="btn btn-error" onclick={onconfirm}>{action}</button>
    </form>
  </div>
  <form method="dialog" class="modal-backdrop"><button>Close</button></form>
</dialog>
