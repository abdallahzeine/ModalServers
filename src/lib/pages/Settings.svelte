<script>
  import ExternalLink from '@lucide/svelte/icons/external-link'
  import { api } from '../api.js'
  import { app, attempt, loadAccount, toast } from '../state.svelte.js'

  let busy = $state('')
  let hfToken = $state('')
  let proxyToken = $state('')
  const a = $derived(app.account)

  async function run(name, action, done) {
    busy = name
    const worked = await attempt(action)
    await loadAccount()
    busy = ''
    if (worked && done) toast(done, 'success')
    return worked
  }

  async function saveHf(event) {
    event.preventDefault()
    if (await run('hf', () => api.setHfToken(hfToken), 'Hugging Face token saved')) hfToken = ''
  }
  async function saveProxy(event) {
    event.preventDefault()
    if (await run('proxy', () => api.setProxyToken(proxyToken), 'Proxy token saved')) proxyToken = ''
  }
</script>

{#snippet status(ok, text)}
  <span class={['badge badge-soft', ok ? 'badge-success' : 'badge-warning']}>{text}</span>
{/snippet}

<div class="h-full overflow-y-auto">
  <div class="mx-auto grid max-w-3xl gap-6 p-6">
    <h1 class="text-xl font-bold">Settings</h1>

    {#if !a}
      <div class="h-40 skeleton"></div>
      <div class="h-40 skeleton"></div>
    {:else}
      <section class="card border border-base-300">
        <div class="card-body">
          <div class="flex items-center gap-3">
            <h2 class="card-title flex-1">Modal account</h2>
            {#if !a.version}{@render status(false, 'Modal CLI not found')}
            {:else if !a.profiles.length}{@render status(false, 'Not signed in')}
            {:else}{@render status(true, 'Connected')}{/if}
          </div>
          {#if !a.version}
            <p>MServer uses Modal's command line tool. Install it with Python, then check again.</p>
            <pre class="rounded-box bg-neutral p-4 font-mono text-sm text-neutral-content">python -m pip install modal</pre>
            <div class="card-actions"><button class="btn" disabled={busy !== ''} onclick={() => run('check', async () => {})}>Check again</button></div>
          {:else}
            {#if a.profiles.length}
              <fieldset class="fieldset">
                <legend class="fieldset-legend">Profile</legend>
                <select
                  class="select w-full max-w-sm"
                  value={a.profile}
                  disabled={busy !== '' || app.deploy.running}
                  onchange={(e) => run('profile', () => api.setProfile(e.currentTarget.value))}
                >
                  {#each a.profiles as name (name)}<option value={name}>{name || 'From environment'}</option>{/each}
                </select>
                <p class="label whitespace-normal">Servers are deployed to and billed to this account. Modal CLI {a.version}.</p>
              </fieldset>
            {:else}
              <p>Sign in to deploy. Your browser opens Modal's sign-in page.</p>
            {/if}
            <div class="card-actions">
              <button class={['btn', !a.profiles.length && 'btn-primary']} disabled={busy !== ''} onclick={() => run('signin', api.signIn, 'Signed in to Modal')}>
                {#if busy === 'signin'}<span class="loading loading-xs"></span>Waiting for the browser…{:else}{a.profiles.length ? 'Sign in to another account' : 'Sign in to Modal'}{/if}
              </button>
            </div>
          {/if}
        </div>
      </section>

      {#if a.profiles.length}
        <section class="card border border-base-300">
          <div class="card-body">
            <div class="flex items-center gap-3">
              <h2 class="card-title flex-1">Modal proxy token</h2>
              {@render status(a.proxy_token, a.proxy_token ? 'Saved' : 'Missing')}
            </div>
            <p>The playground needs it to reach servers that aren't public. It belongs to the profile {a.profile}.</p>
            <div class="card-actions items-center">
              <button class={['btn', !a.proxy_token && 'btn-primary']} disabled={busy !== ''} onclick={() => run('create', api.createProxyToken, 'Proxy token created')}>
                {#if busy === 'create'}<span class="loading loading-xs"></span>{/if}{a.proxy_token ? 'Create a new one' : 'Create one for me'}
              </button>
              {#if a.proxy_token}<button class="btn btn-ghost" disabled={busy !== ''} onclick={() => run('proxy', () => api.setProxyToken(''))}>Forget</button>{/if}
            </div>
            <form class="join w-full" onsubmit={saveProxy}>
              <input type="password" class="input join-item flex-1" placeholder="Or paste one: wk-….ws-…" bind:value={proxyToken} aria-label="Proxy token" autocomplete="off" />
              <button class="btn join-item" disabled={!proxyToken.trim() || busy !== ''}>Save</button>
            </form>
          </div>
        </section>
      {/if}

      <section class="card border border-base-300">
        <div class="card-body">
          <div class="flex items-center gap-3">
            <h2 class="card-title flex-1">Hugging Face token</h2>
            {#if a.hf_token === 'none'}<span class="badge badge-ghost">Not set</span>
            {:else}{@render status(true, a.hf_token === 'saved' ? 'Saved' : 'Found on this computer')}{/if}
          </div>
          <p>
            Only for gated and private models. A read token is enough.
            <a class="link" href="https://huggingface.co/settings/tokens">Get one <ExternalLink class="inline size-3" /></a>
          </p>
          <form class="join w-full" onsubmit={saveHf}>
            <input type="password" class="input join-item flex-1" placeholder="hf_…" bind:value={hfToken} aria-label="Hugging Face token" autocomplete="off" />
            <button class="btn join-item" disabled={!hfToken.trim() || busy !== ''}>Save</button>
          </form>
          {#if a.hf_token === 'saved'}
            <div class="card-actions"><button class="btn btn-ghost" disabled={busy !== ''} onclick={() => run('hf', () => api.setHfToken(''))}>Forget</button></div>
          {/if}
        </div>
      </section>
      <p class="text-sm">Tokens are kept in your system's credential store, not in a file.</p>
    {/if}
  </div>
</div>
