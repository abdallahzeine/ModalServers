<script>
  // What any other program needs to use the server, and guides for popular ones.
  import Copy from '@lucide/svelte/icons/copy'
  import ExternalLink from '@lucide/svelte/icons/external-link'
  import { api } from '../../api.js'
  import Switch from '../../components/Switch.svelte'
  import { tokens } from '../../format.js'
  import { app, attempt, copy, toast } from '../../state.svelte.js'
  import { guides } from './guides.js'
  import Steps from './Steps.svelte'

  /** `secret` is what the examples show as the key; `withKey` whether the user asked for the real one there. */
  let { server, keyless, secret, withKey, onkey } = $props()

  const model = $derived(server.alias || 'default')
  const context = $derived(server.config?.ctx)
  const list = $derived(
    guides({
      url: server.url,
      model,
      ctx: context ?? 32768,
      images: !!server.config && server.config.mmproj !== 'none' && server.config.mmproj_size > 0,
      key: secret,
    }),
  )
  const facts = $derived([
    { label: 'Base URL, OpenAI-compatible', value: `${server.url}/v1` },
    { label: 'Base URL, Anthropic-compatible', value: server.url, hint: 'Send the key as a bearer token, not as x-api-key.' },
    { label: 'Model name', value: model },
    {
      label: 'Context size',
      value: context ? String(context) : '',
      hint: context ? `${tokens(context)} tokens for one request, answer included.` : 'Not known for this server. The examples use 32K.',
    },
  ])

  const copyKey = () =>
    attempt(async () => {
      const key = await api.serverKey(server.url)
      if (key) await copy(key, 'Key')
      else toast('No proxy token is saved. Add it in Settings.', 'error')
    })

  const sleeps = $derived(
    !server.config
      ? ''
      : server.config.min_containers
        ? 'This server never sleeps.'
        : `This server sleeps after ${server.config.idle_minutes} minutes without requests.`,
  )
</script>

<div class="grid gap-4">
  <section class="card border border-base-300 card-sm" aria-labelledby="facts">
    <div class="card-body gap-3">
      <h2 class="card-title" id="facts">What every program needs</h2>
      <dl class="grid grid-cols-[13rem_minmax(0,1fr)] items-start gap-x-3 gap-y-2 text-sm">
        {#each facts as fact (fact.label)}
          <dt class="py-1.5">{fact.label}</dt>
          <dd>
            {#if fact.value}
              <div class="join w-full">
                <input class="input join-item min-w-0 flex-1 font-mono text-xs input-sm" readonly value={fact.value} aria-label={fact.label} />
                <button class="btn join-item btn-sm" onclick={() => copy(fact.value, fact.label)} aria-label="Copy {fact.label}">
                  <Copy class="size-3" />Copy
                </button>
              </div>
            {:else}
              <p class="py-1.5">Unknown</p>
            {/if}
            {#if fact.hint}<p class="mt-1 text-xs">{fact.hint}</p>{/if}
          </dd>
        {/each}
        <dt class="py-1.5">Key</dt>
        <dd>
          {#if keyless}
            <p class="py-1.5">This server needs no key. Where a program insists on one, type none.</p>
          {:else}
            <div class="join w-full">
              <input class="input join-item min-w-0 flex-1 font-mono text-xs input-sm" readonly value="••••••••••••••••" aria-label="Key, hidden" />
              <button class="btn join-item btn-sm" onclick={copyKey} aria-label="Copy key"><Copy class="size-3" />Copy</button>
            </div>
            {#if server.external}
              <p class="mt-1 text-xs">For a server added by URL, use the key it was set up with. If it has none, type none.</p>
            {/if}
          {/if}
        </dd>
      </dl>
      {#if !keyless}
        <Switch
          bind:checked={() => withKey, onkey}
          label="Put my key into the examples"
          hint="It replaces YOUR_KEY. Anyone who sees your screen can then read it."
        />
      {/if}
    </div>
  </section>

  <section class="grid gap-1 text-sm" aria-labelledby="know">
    <h2 class="font-semibold" id="know">Good to know</h2>
    <ul class="list-disc pl-5">
      <li>
        A sleeping server answers 503 while it starts, which can take a few minutes. Try again, or use the Open button of a coding agent,
        which waits for it.
      </li>
      {#if sleeps}<li>{sleeps}</li>{/if}
      <li>Coding agents work best with a context of 32K or more.</li>
      <li>Coding agents need a model that supports tool calls.</li>
    </ul>
  </section>

  <section class="grid gap-2" aria-labelledby="guides">
    <h2 class="font-semibold" id="guides">Guides</h2>
    {#each list as guide (guide.name)}
      <details class="collapse-arrow collapse border border-base-300">
        <summary class="collapse-title min-h-0 py-3 text-sm font-medium">{guide.name}</summary>
        <div class="collapse-content grid min-w-0 grid-cols-[minmax(0,1fr)] gap-3 text-sm">
          {#if guide.note}<p>{guide.note}</p>{/if}
          <Steps steps={guide.steps} />
          <p>
            <a class="link" href={guide.docs}>Official documentation<span class="sr-only"> for {guide.name}</span> <ExternalLink class="inline size-3" /></a>
          </p>
        </div>
      </details>
    {/each}
  </section>
</div>
