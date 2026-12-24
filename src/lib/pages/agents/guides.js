// How to connect programs MServer doesn't open itself. Checked against the linked pages in December 2026.
// A step has text and, if there is something to enter, `code` (with the `file` it belongs in) or `fields` to type into.

/** `images` is whether the model sees images, `key` what to put where the program wants the key. */
export function guides({ url, model, ctx, images, key }) {
  const base = `${url}/v1`
  // Room for the answer, so that the program leaves enough of the context free.
  const output = Math.min(8192, Math.floor(ctx / 4))
  const json = (value) => JSON.stringify(value, null, 2)
  const request = json({ model, messages: [{ role: 'user', content: 'Hello' }] })

  return [
    {
      name: 'Cline',
      docs: 'https://docs.cline.bot/provider-config/openai-compatible',
      steps: [
        {
          text: 'In the Cline panel, click the gear icon. Set API Provider to "OpenAI Compatible" and fill in:',
          fields: [['Base URL', base], ['API Key', key], ['Model ID', model]],
        },
        {
          text: `Open Model Configuration${images ? ', turn on image support' : ''} and fill in:`,
          fields: [['Context Window size', String(ctx)], ['Max Output Tokens', String(output)]],
        },
      ],
    },
    {
      name: 'Kilo Code',
      docs: 'https://kilo.ai/docs/code-with-ai/agents/custom-models',
      steps: [
        {
          text: 'Add this to your global config. ~ is your user folder.',
          file: '~/.config/kilo/kilo.jsonc',
          code: json({
            provider: {
              mserver: {
                npm: '@ai-sdk/openai-compatible',
                options: { baseURL: base, apiKey: key },
                models: { [model]: { name: model, tool_call: true, limit: { context: ctx, output } } },
              },
            },
          }),
        },
        { text: `Restart Kilo Code and choose mserver/${model} in the model list.` },
      ],
    },
    {
      name: 'Continue',
      note: 'Continue is no longer maintained. Its last version, 2.0.0, still works.',
      docs: 'https://docs.continue.dev/reference',
      steps: [
        {
          text: 'Put this in your config file. If the file already has a models list, add only the new entry.',
          file: '~/.continue/config.yaml (Windows: %USERPROFILE%\\.continue\\config.yaml)',
          code: [
            'name: MServer',
            'version: 1.0.0',
            'schema: v1',
            'models:',
            `  - name: ${model}`,
            '    provider: openai',
            `    model: ${model}`,
            `    apiBase: ${base}`,
            `    apiKey: ${key}`,
            '    roles: [chat, edit, apply]',
            `    capabilities: [tool_use${images ? ', image_input' : ''}]`,
            '    defaultCompletionOptions:',
            `      contextLength: ${ctx}`,
            `      maxTokens: ${output}`,
          ].join('\n'),
        },
        { text: `Save the file and choose ${model} in the Continue chat.` },
      ],
    },
    {
      name: 'Aider',
      docs: 'https://aider.chat/docs/llms/openai-compat.html',
      steps: [
        {
          text: 'In a terminal in your project folder (Windows PowerShell; on macOS and Linux use export NAME=value):',
          code: [`$env:OPENAI_API_BASE = "${base}"`, `$env:OPENAI_API_KEY = "${key}"`, `aider --model openai/${model}`].join('\n'),
        },
        {
          text: 'To tell Aider the context size, save this in your project folder or your user folder.',
          file: '.aider.model.metadata.json',
          code: json({
            [`openai/${model}`]: { max_input_tokens: ctx, max_output_tokens: output, litellm_provider: 'openai', mode: 'chat' },
          }),
        },
      ],
    },
    {
      name: 'Goose',
      docs: 'https://goose-docs.ai/docs/getting-started/providers',
      steps: [
        {
          text: 'In goose Desktop: Settings, Models, Configure providers, Add Custom Provider. In a terminal: goose configure, Custom Providers, Add A Custom Provider. Choose "OpenAI Compatible" and fill in:',
          fields: [['Name', 'MServer'], ['API URL', `${base}/chat/completions`], ['API Key', key], ['Model', model]],
        },
        {
          text: 'Open the file goose made for MServer and give the model its context size.',
          file: '%APPDATA%\\Block\\goose\\config\\custom_providers (macOS, Linux: ~/.config/goose/custom_providers)',
          code: `"models": ${json([{ name: model, context_limit: ctx }])}`,
        },
      ],
    },
    {
      name: 'Zed',
      docs: 'https://zed.dev/docs/ai/use-api-access#openai-compatible',
      steps: [
        {
          text: 'Add this to your Zed settings.',
          file: 'settings.json',
          code: json({
            language_models: {
              openai_compatible: {
                mserver: {
                  api_url: base,
                  available_models: [{ name: model, display_name: model, max_tokens: ctx, capabilities: { tools: true, images } }],
                },
              },
            },
          }),
        },
        {
          text: 'Run "agent: open settings", find mserver under LLM Providers and enter the key.',
          fields: [['API key', key]],
        },
        { text: `Choose ${model} in the model list of the agent panel.` },
      ],
    },
    {
      name: 'VS Code (Copilot Chat)',
      note: 'For chat and agents. Code completions still use GitHub. On Copilot Business or Enterprise, your admin must allow your own keys.',
      docs: 'https://code.visualstudio.com/docs/agent-customization/model-providers#add-a-custom-endpoint-model',
      steps: [
        {
          text: 'Run "Chat: Manage Language Models", select Add Models, then Custom Endpoint. Choose the API type "Chat Completions" and enter:',
          fields: [['Group name', 'MServer'], ['API key', key]],
        },
        {
          text: 'VS Code opens a file. Replace the models list of the MServer entry with this, keep the other lines, and save.',
          file: 'chatLanguageModels.json',
          code: `"models": ${json([
            {
              id: model,
              name: model,
              url: `${base}/chat/completions`,
              toolCalling: true,
              vision: images,
              contextWindow: ctx,
              maxOutputTokens: output,
            },
          ])}`,
        },
        { text: `Choose ${model} in the model list of the chat. If it is missing, restart VS Code.` },
      ],
    },
    {
      name: 'JetBrains IDEs (AI Assistant)',
      note: 'Code completion still uses the JetBrains models.',
      docs: 'https://www.jetbrains.com/help/ai-assistant/use-custom-models.html',
      steps: [
        {
          text: 'Open Settings, Tools, AI Assistant, Providers & API keys. Under Third-party AI providers, select "OpenAI-compatible" and fill in:',
          fields: [['URL', base], ['API Key', key]],
        },
        { text: 'Turn on Tool calling and click Test Connection.' },
        { text: `Under Models Assignment, choose ${model} for Core features and Instant helpers. Click Apply.` },
      ],
    },
    {
      name: 'Cursor (now Grok Build)',
      note: 'Limits with your own URL: Tab completion still uses the built-in models. Your requests and key pass through the company\'s servers. While the override is on, OpenAI models go to your URL too. A free plan may not allow your own model. The official docs don\'t describe a custom URL, so this can change.',
      docs: 'https://docs.grok.com/build/agents-window/help/models-and-usage/api-keys',
      steps: [
        {
          text: 'Open Grok Build Settings (before: Cursor Settings), then Models. Turn on OpenAI API Key and "Override OpenAI Base URL", and enter:',
          fields: [['OpenAI API Key', key], ['Base URL', base]],
        },
        { text: 'Add a custom model with this name.', fields: [['Model name', model]] },
        { text: 'In the chat, turn off Auto and choose this model.' },
      ],
    },
    {
      name: 'Open WebUI',
      note: 'It asks the server for its models, which wakes a sleeping server.',
      docs: 'https://docs.openwebui.com/getting-started/quick-start/connect-a-provider/starting-with-openai-compatible',
      steps: [
        {
          text: 'In the admin settings, open Connections, click + and choose "OpenAI-Compatible (Chat Completions)". Fill in:',
          fields: [['URL', base], ['API Key', key]],
        },
        { text: `Click Save, then choose ${model} in a chat.` },
      ],
    },
    {
      name: 'curl',
      docs: 'https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md',
      steps: [
        {
          text: 'macOS, Linux or Git Bash. It tries again while the server starts.',
          code: [
            `curl --retry 30 --retry-delay 10 ${base}/chat/completions \\`,
            `  -H "Authorization: Bearer ${key}" \\`,
            '  -H "Content-Type: application/json" \\',
            `  -d '${JSON.stringify(JSON.parse(request))}'`,
          ].join('\n'),
        },
        {
          text: 'Windows PowerShell. Run it again if the server is still starting.',
          code: [
            `$body = @{ model = "${model}"; messages = @(@{ role = "user"; content = "Hello" }) } | ConvertTo-Json -Depth 3`,
            `$answer = Invoke-RestMethod "${base}/chat/completions" -Method Post -ContentType "application/json" -Headers @{ Authorization = "Bearer ${key}" } -Body $body`,
            '$answer.choices[0].message.content',
          ].join('\n'),
        },
      ],
    },
    {
      name: 'Python (openai package)',
      docs: 'https://github.com/openai/openai-python',
      steps: [
        { text: 'Install the package.', code: 'pip install openai' },
        {
          text: 'Save this and run it with python.',
          file: 'chat.py',
          code: [
            'from openai import OpenAI',
            '',
            '# A sleeping server answers 503 while it starts, so allow many retries.',
            `client = OpenAI(base_url="${base}", api_key="${key}", max_retries=30)`,
            'answer = client.chat.completions.create(',
            `    model="${model}",`,
            '    messages=[{"role": "user", "content": "Hello"}],',
            ')',
            'print(answer.choices[0].message.content)',
          ].join('\n'),
        },
      ],
    },
    {
      name: 'JavaScript (openai package)',
      docs: 'https://github.com/openai/openai-node',
      steps: [
        { text: 'Install the package.', code: 'npm install openai' },
        {
          text: 'Save this and run it with node.',
          file: 'chat.mjs',
          code: [
            "import OpenAI from 'openai'",
            '',
            '// A sleeping server answers 503 while it starts, so allow many retries.',
            `const client = new OpenAI({ baseURL: '${base}', apiKey: '${key}', maxRetries: 30 })`,
            'const answer = await client.chat.completions.create({',
            `  model: '${model}',`,
            "  messages: [{ role: 'user', content: 'Hello' }],",
            '})',
            'console.log(answer.choices[0].message.content)',
          ].join('\n'),
        },
      ],
    },
  ]
}
