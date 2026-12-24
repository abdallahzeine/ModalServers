<script>
  import Bot from '@lucide/svelte/icons/bot'
  import Boxes from '@lucide/svelte/icons/boxes'
  import MessageSquare from '@lucide/svelte/icons/message-square'
  import Server from '@lucide/svelte/icons/server'
  import Settings from '@lucide/svelte/icons/settings'
  import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { api } from './lib/api.js'
  import TitleBar from './lib/components/TitleBar.svelte'
  import Agents from './lib/pages/Agents.svelte'
  import Configure from './lib/pages/Configure.svelte'
  import Models from './lib/pages/Models.svelte'
  import Playground from './lib/pages/Playground.svelte'
  import Servers from './lib/pages/Servers.svelte'
  import SettingsPage from './lib/pages/Settings.svelte'
  import { app, start, toast } from './lib/state.svelte.js'

  const pages = [
    { id: 'models', label: 'Models', icon: Boxes, view: Models },
    { id: 'configure', label: 'Configure', icon: SlidersHorizontal, view: Configure },
    { id: 'servers', label: 'Servers', icon: Server, view: Servers },
    { id: 'playground', label: 'Playground', icon: MessageSquare, view: Playground },
    { id: 'agents', label: 'Agents', icon: Bot, view: Agents },
    { id: 'settings', label: 'Settings', icon: Settings, view: SettingsPage },
  ]
  const Page = $derived(pages.find((p) => p.id === app.page).view)
  // Without these the app can't deploy, or can't reach what it deployed.
  const needsSetup = $derived(app.account && (!app.account.version || !app.account.profiles.length || !app.account.proxy_token))

  start().catch((error) => toast(error, 'error'))

  // Everything that depends on the settings follows them, a moment after the last change.
  $effect(() => {
    if (!app.config) return
    const config = $state.snapshot(app.config)
    const header = $state.snapshot(app.header)
    const timer = setTimeout(async () => {
      try {
        app.plan = await api.plan(config, header)
        await api.saveConfig(config)
      } catch (error) {
        toast(error, 'error')
      }
    }, 120)
    return () => clearTimeout(timer)
  })

  // Links open in the browser, not in this window.
  function openLinks(event) {
    const link = event.target.closest?.('a[href]')
    if (!link) return
    event.preventDefault()
    if (/^https?:/.test(link.href)) openUrl(link.href)
  }
</script>

<svelte:document onclick={openLinks} />

<div class="flex h-screen flex-col overflow-hidden bg-base-200">
  <TitleBar />
  <div class="flex min-h-0 flex-1">
    <ul class="menu w-14 shrink-0 gap-1 lg:w-48">
      {#each pages as page (page.id)}
        <li>
          <button
            class={[app.page === page.id && 'menu-active']}
            aria-current={app.page === page.id ? 'page' : undefined}
            aria-label={page.label}
            onclick={() => (app.page = page.id)}
          >
            <page.icon class="size-5 lg:size-4" />
            <span class="hidden lg:inline">{page.label}</span>
            {#if page.id === 'servers' && app.deploy.running}
              <span class="loading loading-xs hidden lg:inline-block"></span>
            {:else if page.id === 'settings' && needsSetup}
              <span class="status status-warning hidden lg:inline-block"></span>
            {/if}
          </button>
        </li>
      {/each}
    </ul>
    <main class="min-w-0 flex-1 overflow-hidden rounded-tl-box border-t border-l border-base-300 bg-base-100">
      {#if app.loaded}
        <Page />
      {:else}
        <div class="flex h-full items-center justify-center"><span class="loading loading-lg"></span></div>
      {/if}
    </main>
  </div>
</div>

<div class="toast toast-end z-50">
  {#each app.toasts as item (item.id)}
    <div
      role="status"
      class={[
        'alert max-w-md whitespace-normal shadow-lg',
        { error: 'alert-error', success: 'alert-success', info: 'alert-info' }[item.kind],
      ]}
    >
      <span class="wrap-anywhere">{item.message}</span>
    </div>
  {/each}
</div>
