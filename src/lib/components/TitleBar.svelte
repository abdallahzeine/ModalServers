<script>
  import Minus from '@lucide/svelte/icons/minus'
  import Palette from '@lucide/svelte/icons/palette'
  import Square from '@lucide/svelte/icons/square'
  import X from '@lucide/svelte/icons/x'
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import { app } from '../state.svelte.js'
  import Confirm from './Confirm.svelte'

  const THEMES =
    'light dark abyss acid aqua autumn black bumblebee business caramellatte cmyk coffee corporate cupcake cyberpunk dim dracula emerald fantasy forest garden halloween lemonade lofi luxury night nord pastel retro silk sunset synthwave valentine winter wireframe'.split(' ')
  const appWindow = getCurrentWindow()

  // "" follows the system. The radio inputs below are daisyUI theme controllers; they stay mounted all the time.
  let theme = $state(localStorage.theme ?? '')
  let confirmClose = $state(false)

  $effect(() => {
    localStorage.theme = theme
    if (theme) document.documentElement.dataset.theme = theme
    else delete document.documentElement.dataset.theme
  })
</script>

<header class="navbar min-h-0 shrink-0 px-2 py-1" data-tauri-drag-region>
  <span class="flex-1 px-2 text-sm font-semibold" data-tauri-drag-region>MServer</span>

  <button class="btn btn-ghost btn-sm" popovertarget="themes" style="anchor-name:--themes">
    <Palette class="size-4" />
    <span class="capitalize">{theme || 'System'}</span>
  </button>
  <ul
    class="dropdown dropdown-end menu max-h-96 w-64 flex-nowrap overflow-y-auto rounded-box border border-base-300 bg-base-100 shadow-lg"
    popover
    id="themes"
    style="position-anchor:--themes"
  >
    <li>
      <label><input type="radio" class="radio radio-sm" name="theme" value="" bind:group={theme} /> System</label>
    </li>
    {#each THEMES as name (name)}
      <li>
        <label>
          <input type="radio" class="theme-controller radio radio-sm" name="theme" value={name} bind:group={theme} />
          <span class="flex-1 capitalize">{name}</span>
          <span data-theme={name} class="flex gap-1 rounded-selector bg-base-100 p-1">
            <span class="size-3 rounded-selector bg-primary"></span>
            <span class="size-3 rounded-selector bg-secondary"></span>
            <span class="size-3 rounded-selector bg-accent"></span>
            <span class="size-3 rounded-selector bg-neutral"></span>
          </span>
        </label>
      </li>
    {/each}
  </ul>

  <button class="btn btn-square btn-ghost btn-sm" aria-label="Minimize" onclick={() => appWindow.minimize()}><Minus class="size-4" /></button>
  <button class="btn btn-square btn-ghost btn-sm" aria-label="Maximize" onclick={() => appWindow.toggleMaximize()}><Square class="size-3.5" /></button>
  <button
    class="btn btn-square btn-ghost btn-sm hover:btn-error"
    aria-label="Close"
    onclick={() => (app.deploy.running ? (confirmClose = true) : appWindow.close())}
  >
    <X class="size-4" />
  </button>
</header>

<Confirm bind:open={confirmClose} title="Cancel the deploy and close?" action="Close anyway" onconfirm={() => appWindow.close()}>
  {app.deploy.name} is still being deployed. Closing MServer stops that.
</Confirm>
