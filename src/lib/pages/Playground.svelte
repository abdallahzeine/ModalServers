<script module>
  // The conversation stays while other pages are open.
  const DEFAULT_OPTIONS = { system: '', temperature: null, top_p: null, top_k: null, min_p: null, max_tokens: null, seed: null, thinking: 'default' }
  let messages = $state([])
  let options = $state({ ...DEFAULT_OPTIONS, ...JSON.parse(localStorage.playground ?? '{}') })
  let draft = $state('')
  let images = $state([])
  /** idle, waiting (server is starting), answering */
  let phase = $state('idle')
  let waitingSince = $state(0)
  let turn = 0
</script>

<script>
  import Eraser from '@lucide/svelte/icons/eraser'
  import ImageIcon from '@lucide/svelte/icons/image'
  import Send from '@lucide/svelte/icons/send'
  import Square from '@lucide/svelte/icons/square'
  import X from '@lucide/svelte/icons/x'
  import DOMPurify from 'dompurify'
  import { marked } from 'marked'
  import { onDestroy, tick } from 'svelte'
  import { api } from '../api.js'
  import Field from '../components/Field.svelte'
  import Num from '../components/Num.svelte'
  import { clock } from '../format.js'
  import { app, attempt, copy } from '../state.svelte.js'

  const server = $derived(app.servers.find((s) => s.url === app.server))
  let scroller = $state()
  let follow = true
  let now = $state(Date.now())
  const ticker = setInterval(() => (now = Date.now()), 1000)
  onDestroy(() => clearInterval(ticker))

  $effect(() => {
    localStorage.playground = JSON.stringify(options)
  })
  $effect(() => {
    messages.at(-1)?.content
    messages.at(-1)?.thinking
    if (follow && scroller) tick().then(() => scroller?.scrollTo(0, scroller.scrollHeight))
  })

  const html = (text) => DOMPurify.sanitize(marked.parse(text))
  const sleep = (ms) => new Promise((done) => setTimeout(done, ms))

  function body() {
    const history = messages
      // Questions that got no answer are left out: many chat templates reject two user messages in a row.
      .filter((m, i) => (m.role === 'user' ? i >= messages.length - 2 || messages[i + 1].content : m.content))
      .map((m) => ({
        role: m.role,
        content: m.images?.length
          ? [...m.images.map((url) => ({ type: 'image_url', image_url: { url } })), { type: 'text', text: m.content }]
          : m.content,
      }))
    if (options.system.trim()) history.unshift({ role: 'system', content: options.system })
    const out = { model: server.alias || 'default', messages: history, stream: true, stream_options: { include_usage: true } }
    for (const key of ['temperature', 'top_p', 'top_k', 'min_p', 'max_tokens', 'seed']) if (options[key] !== null) out[key] = options[key]
    if (options.thinking !== 'default') out.chat_template_kwargs = { enable_thinking: options.thinking === 'on' }
    return out
  }

  /** Waits until the server answers. Asking also starts it, so this only runs when the user wants to talk to it. */
  async function waitReady(mine, url) {
    phase = 'waiting'
    waitingSince = Date.now()
    while (mine === turn) {
      const health = await api.health(url)
      if (health === 'unauthorized') throw 'The server refused the proxy token. Check it in Settings.'
      if (health !== 'starting') return // servers other than llama.cpp may have no /health page
      await sleep(3000)
    }
  }

  function request(mine, url, answer) {
    return new Promise((resolve, reject) => {
      const sent = performance.now()
      let first = 0
      api
        .sendChat(url, body(), (event) => {
          if (mine !== turn) return resolve('stopped')
          if (event.type === 'failed') return reject(event.message)
          if (event.type !== 'chunk') return resolve(event.type)
          const { choices, timings, usage } = event.data
          const delta = choices?.[0]?.delta ?? {}
          if (!first && (delta.content || delta.reasoning_content)) {
            first = performance.now()
            answer.stats.first = (first - sent) / 1000
          }
          answer.thinking += delta.reasoning_content ?? ''
          answer.content += delta.content ?? ''
          if (choices?.[0]?.finish_reason) answer.finish = choices[0].finish_reason
          if (timings) answer.stats.timings = timings
          if (usage) answer.stats.usage = usage
        })
        .catch(reject)
    })
  }

  async function answerLast() {
    const mine = ++turn
    const url = server.url
    follow = true
    const position = messages.push({ role: 'assistant', content: '', thinking: '', error: '', finish: '', stats: {} }) - 1
    const answer = messages[position]
    try {
      phase = 'answering'
      while ((await request(mine, url, answer)) === 'not_ready' && mine === turn) {
        await waitReady(mine, url)
        if (mine === turn) phase = 'answering'
      }
    } catch (error) {
      if (mine === turn) answer.error = String(error)
    }
    if (mine === turn) phase = 'idle'
  }

  function submit(event) {
    event?.preventDefault()
    if (phase !== 'idle' || !server || !(draft.trim() || images.length)) return
    messages.push({ role: 'user', content: draft.trim(), images })
    draft = ''
    images = []
    answerLast()
  }

  function stop() {
    turn++
    phase = 'idle'
    api.stopChat()
  }

  function retry() {
    messages.pop()
    answerLast()
  }

  function wake() {
    const mine = ++turn
    attempt(() => waitReady(mine, server.url)).then(() => mine === turn && (phase = 'idle'))
  }

  function keydown(event) {
    if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) submit(event)
  }

  async function addImages(files) {
    for (const file of files) {
      if (!file.type.startsWith('image/')) continue
      const reader = new FileReader()
      reader.onload = () => images.push(reader.result)
      reader.readAsDataURL(file)
    }
  }

  function stats(m) {
    const t = m.stats.timings
    const out = []
    if (t?.predicted_per_second) out.push(['Speed', `${t.predicted_per_second.toFixed(1)} tokens/s`])
    if (m.stats.first) out.push(['First token', `${m.stats.first.toFixed(2)} s`])
    const count = t?.predicted_n ?? m.stats.usage?.completion_tokens
    if (count) out.push(['Answer', `${count} tokens`])
    const prompt = t ? t.prompt_n + (t.cache_n ?? 0) : m.stats.usage?.prompt_tokens
    if (prompt) out.push(['Prompt', `${prompt} tokens${t?.cache_n ? `, ${t.cache_n} from cache` : ''}`])
    if (t?.draft_n) out.push(['Guesses accepted', `${Math.round((t.draft_n_accepted / t.draft_n) * 100)}% of ${t.draft_n}`])
    return out
  }

  const NUMBERS = [
    { key: 'temperature', label: 'Temperature', max: 5, step: 0.05 },
    { key: 'top_p', label: 'Top P', max: 1, step: 0.01 },
    { key: 'top_k', label: 'Top K', max: 100000, step: 1 },
    { key: 'min_p', label: 'Min P', max: 1, step: 0.01 },
    { key: 'max_tokens', label: 'Longest answer', min: 1, max: 1048576, step: 1, unit: 'tokens' },
    { key: 'seed', label: 'Seed', max: 4294967295, step: 1 },
  ]
</script>

{#if !app.servers.length}
  <div class="flex h-full items-center justify-center p-8">
    <div class="max-w-sm text-center">
      <h1 class="text-xl font-bold">Nothing to talk to yet</h1>
      <p class="mt-2 mb-4">Deploy a model, or add a running server by its URL, to test it here.</p>
      <button class="btn btn-primary" onclick={() => (app.page = 'servers')}>Go to servers</button>
    </div>
  </div>
{:else}
  <div class="flex h-full">
    <section class="flex min-w-0 flex-1 flex-col" aria-label="Chat">
      <header class="flex items-center gap-3 border-b border-base-300 px-4 py-3">
        <select class="select w-72 select-sm" bind:value={app.server} disabled={phase !== 'idle'} aria-label="Server">
          {#each app.servers as s (s.url)}<option value={s.url}>{s.name}</option>{/each}
        </select>
        {#if phase === 'waiting'}
          <span class="flex items-center gap-2 text-sm"><span class="loading loading-xs"></span>Starting <span class="tabular-nums">{clock((now - waitingSince) / 1000)}</span></span>
        {:else if server && !server.external && !messages.length}
          <button class="btn btn-sm" onclick={wake}>Start server</button>
        {/if}
        <span class="flex-1"></span>
        <button class="btn btn-ghost btn-sm" disabled={!messages.length} onclick={() => (stop(), (messages = []))}><Eraser class="size-4" />Clear</button>
      </header>

      <div
        bind:this={scroller}
        onscroll={() => (follow = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 40)}
        class="min-h-0 flex-1 overflow-y-auto"
      >
        <div class="mx-auto grid max-w-3xl gap-4 p-6">
          {#each messages as m, i (i)}
            {const last = $derived(i === messages.length - 1)}
            {#if m.role === 'user'}
              <div class="chat chat-end">
                <div class="chat-bubble whitespace-pre-wrap wrap-anywhere chat-bubble-primary">
                  {#if m.images?.length}
                    <div class="mb-2 flex flex-wrap gap-2">
                      {#each m.images as src, n (n)}<img {src} alt="Attachment {n + 1}" class="max-h-48 rounded-field" />{/each}
                    </div>
                  {/if}{m.content}
                </div>
              </div>
            {:else}
              <div class="min-w-0">
                {#if m.thinking}
                  <details class="collapse-arrow mb-3 collapse border border-base-300">
                    <summary class="collapse-title min-h-0 py-2 text-sm">{last && phase === 'answering' && !m.content ? 'Thinking…' : 'Thinking'}</summary>
                    <div class="collapse-content text-sm whitespace-pre-wrap wrap-anywhere">{m.thinking}</div>
                  </details>
                {/if}
                {#if m.content}
                  <!-- eslint-disable-next-line svelte/no-at-html-tags -- sanitized in html() -->
                  <div class="prose max-w-none wrap-anywhere">{@html html(m.content)}</div>
                {:else if last && phase === 'answering' && !m.thinking}
                  <span class="loading loading-sm loading-dots" aria-label="Waiting for the answer"></span>
                {:else if last && phase === 'waiting'}
                  <div class="alert" role="status">
                    <span class="loading loading-sm"></span>
                    <span>The server is starting. The first start also downloads the model, which can take several minutes.</span>
                    <button class="btn btn-sm" onclick={() => (app.page = 'servers')}>See logs</button>
                  </div>
                {/if}
                {#if m.error}
                  <div class="alert alert-error" role="alert">
                    <span>{m.error}</span>
                    {#if last}<button class="btn btn-sm" onclick={retry}>Try again</button>{/if}
                  </div>
                {/if}
                {#if m.finish === 'length'}<p class="mt-2 text-sm">Stopped at the length limit.</p>{/if}
                {#if stats(m).length && !(last && phase !== 'idle')}
                  <div class="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs">
                    {#each stats(m) as [name, value] (name)}<span>{name} <span class="font-semibold tabular-nums">{value}</span></span>{/each}
                    <button class="link" onclick={() => copy(m.content, 'Answer')}>Copy</button>
                    {#if last}<button class="link" onclick={retry}>Ask again</button>{/if}
                  </div>
                {/if}
              </div>
            {/if}
          {:else}
            <div class="py-16 text-center">
              <h1 class="text-xl font-bold">Test {server?.name}</h1>
              <p class="mt-2">Send a message to see the answer, its speed and how much was drafted or cached.</p>
              {#if server && !server.external}<p class="mt-1 text-sm">A sleeping server starts with your first message.</p>{/if}
            </div>
          {/each}
        </div>
      </div>

      <form class="border-t border-base-300 p-4" onsubmit={submit}>
        <div class="mx-auto max-w-3xl">
          {#if images.length}
            <div class="mb-3 flex flex-wrap gap-3">
              {#each images as src, n (n)}
                <div class="indicator">
                  <button type="button" class="btn indicator-item btn-circle btn-xs" aria-label="Remove image {n + 1}" onclick={() => images.splice(n, 1)}><X class="size-3" /></button>
                  <img {src} alt="Attachment {n + 1}" class="h-16 rounded-field" />
                </div>
              {/each}
            </div>
          {/if}
          <div class="flex items-end gap-2">
            <label class="btn btn-square btn-ghost" aria-label="Attach images">
              <ImageIcon class="size-5" />
              <input type="file" accept="image/*" multiple class="hidden" onchange={(e) => (addImages(e.currentTarget.files), (e.currentTarget.value = ''))} />
            </label>
            <textarea
              class="textarea field-sizing-content max-h-48 min-h-10 flex-1 resize-none"
              rows="1"
              placeholder="Message {server?.alias || server?.name || ''}"
              bind:value={draft}
              onkeydown={keydown}
              onpaste={(e) => addImages(e.clipboardData.files)}
              aria-label="Message"
            ></textarea>
            {#if phase === 'idle'}
              <button class="btn btn-square btn-primary" disabled={!server || !(draft.trim() || images.length)} aria-label="Send"><Send class="size-5" /></button>
            {:else}
              <button type="button" class="btn btn-square" onclick={stop} aria-label="Stop"><Square class="size-4" /></button>
            {/if}
          </div>
        </div>
      </form>
    </section>

    <aside class="hidden w-72 shrink-0 overflow-y-auto border-l border-base-300 bg-base-200 p-5 lg:block" aria-label="Request settings">
      <div class="grid gap-3">
        <Field label="System prompt">
          <textarea class="textarea w-full" rows="4" placeholder="You are a helpful assistant." bind:value={options.system}></textarea>
        </Field>
        <Field label="Thinking" hint="For models whose template can turn it off.">
          <select class="select w-full" bind:value={options.thinking}>
            <option value="default">Server default</option><option value="on">On</option><option value="off">Off</option>
          </select>
        </Field>
        {#each NUMBERS as n (n.key)}
          <Field label={n.label}>
            <Num bind:value={options[n.key]} min={n.min ?? 0} max={n.max} step={n.step} unit={n.unit} optional placeholder="Server default" label={n.label} />
          </Field>
        {/each}
        <button class="btn btn-sm" onclick={() => (options = { ...DEFAULT_OPTIONS })}>Reset</button>
      </div>
    </aside>
  </div>
{/if}
