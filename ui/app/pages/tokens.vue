<template>
    <div>
        <div class="sticky top-0 z-20 flex items-center h-14 px-4 bg-white border-b border-gray-200">
            <h1 class="text-lg font-semibold">API tokens</h1>
        </div>

        <div class="max-w-2xl p-4 flex flex-col gap-6">
            <form class="flex flex-col gap-3 p-5 rounded-xl border border-gray-200" @submit.prevent="create">
                <h2 class="font-medium">New token</h2>
                <input v-model="name" type="text" placeholder="Name, for example Backup script" required
                    class="h-10 px-4 rounded-lg border-2 border-gray-200 outline-none focus:border-primary" />

                <p v-if="error" class="text-sm text-red-600">{{ error }}</p>

                <button type="submit" :disabled="loading"
                    class="h-10 rounded-full bg-primary font-medium text-white hover:bg-primary-hover disabled:opacity-60">
                    {{ loading ? 'Creating...' : 'Create token' }}
                </button>
            </form>

            <div v-if="created" class="p-5 rounded-xl bg-primary-light flex flex-col gap-3">
                <p class="text-sm text-gray-700">Copy this token now. It will not be shown again.</p>
                <div class="flex gap-2">
                    <input :value="created" readonly
                        class="flex-1 min-w-0 h-10 px-4 rounded-lg bg-white font-mono text-sm outline-none"
                        @focus="$event.target.select()" />
                    <button
                        class="px-4 h-10 rounded-full bg-primary text-sm font-medium text-white hover:bg-primary-hover"
                        @click="copy(created)">
                        {{ copied ? 'Copied' : 'Copy' }}
                    </button>
                </div>
            </div>

            <div class="rounded-xl border border-gray-200 divide-y divide-gray-100">
                <p v-if="!tokens.length" class="p-6 text-center text-sm text-gray-500">No tokens yet</p>
                <div v-for="t in tokens" :key="t.id" class="flex items-center gap-3 px-4 py-3">
                    <span class="flex-1 min-w-0">
                        <span class="block font-medium truncate">{{ t.name }}</span>
                        <span class="block text-sm text-gray-500 truncate">
                            {{ t.token_prefix }}... &middot; last used {{ t.last_used_at ? formatDate(t.last_used_at) :
                                'never' }}
                        </span>
                    </span>
                    <button class="text-sm text-gray-500 hover:text-red-600" @click="revoke(t)">Revoke</button>
                </div>
            </div>

            <div class="flex flex-col gap-4 p-5 rounded-xl border border-gray-200">
                <h2 class="font-medium">Using a token</h2>
                <p class="text-sm text-gray-700">
                    Send the token in the <code class="font-mono">Authorization</code> header as a Bearer token and
                    post the file as multipart form data in the <code class="font-mono">file</code> field.
                </p>

                <dl class="flex flex-col gap-2 text-sm">
                    <div>
                        <dt class="font-mono">folder</dt>
                        <dd class="text-gray-500">The folder the file is uploaded to, for example Reports/2026.</dd>
                    </div>
                    <div>
                        <dt class="font-mono">share_with</dt>
                        <dd class="text-gray-500">The email address of the person the file is shared with.</dd>
                    </div>
                </dl>

                <div v-for="s in snippets" :key="s.label" class="flex flex-col gap-2">
                    <h3 class="text-sm font-medium">{{ s.label }}</h3>
                    <div class="relative">
                        <pre
                            class="p-4 pr-20 rounded-lg bg-gray-50 font-mono text-xs text-gray-800 overflow-x-auto">{{ s.code }}</pre>
                        <button
                            class="absolute top-2 right-2 px-3 h-8 rounded-full bg-primary text-xs font-medium text-white hover:bg-primary-hover"
                            @click="copyCode(s)">
                            {{ snippetCopied && copiedLabel === s.label ? 'Copied' : 'Copy' }}
                        </button>
                    </div>
                </div>

                <div class="flex flex-col gap-2">
                    <h3 class="text-sm font-medium">Postman</h3>
                    <ol class="flex flex-col gap-1 pl-5 list-decimal text-sm text-gray-700">
                        <li>Create a <span class="font-mono">POST</span> request to
                            <span class="font-mono">https://YOUR_DOMAIN.COM/public/upload</span>
                        </li>
                        <li>In Params, add <span class="font-mono">folder</span> and
                            <span class="font-mono">share_with</span>
                        </li>
                        <li>In Authorization, choose Bearer Token and paste your token</li>
                        <li>In Body, choose form-data, add a key named <span class="font-mono">file</span>, set its
                            type to File and select the file</li>
                        <li>Click Send</li>
                    </ol>
                </div>
            </div>
        </div>
    </div>
</template>

<script setup>
definePageMeta({ middleware: 'admin' })

const api = useApi()
const { copy, copied } = useClipboard()
const { copy: copySnippet, copied: snippetCopied } = useClipboard()

const tokens = ref([])
const name = ref('')
const created = ref('')
const error = ref('')
const loading = ref(false)
const copiedLabel = ref('')

const snippets = [
    {
        label: 'curl',
        code: `curl -X POST "https://YOUR_DOMAIN.COM/public/upload?folder=Reports/2026&share_with=bob@example.com" \\
  -H "Authorization: Bearer cs_xxxxxxxx" \\
  -F "file=@report.pdf"`
    },
    {
        label: 'HTML form',
        code: `<form id="upload">
    <input type="file" name="file" required>
    <button type="submit">Upload</button>
</form>

<script>
document.getElementById('upload').addEventListener('submit', async (e) => {
    e.preventDefault()
    const res = await fetch('https://YOUR_DOMAIN.COM/public/upload?folder=Reports/2026&share_with=bob@example.com', {
        method: 'POST',
        headers: { Authorization: 'Bearer cs_xxxxxxxx' },
        body: new FormData(e.target)
    })
    console.log(await res.json())
})
<\/script>`
    }
]

function copyCode(s) {
    copiedLabel.value = s.label
    copySnippet(s.code)
}

function formatDate(value) {
    return new Date(value.replace(' ', 'T') + 'Z').toLocaleString()
}

async function load() {
    tokens.value = await api('/api/tokens')
}

async function create() {
    error.value = ''
    loading.value = true
    try {
        const data = await api('/api/tokens', { method: 'POST', body: { name: name.value } })
        created.value = data.token
        name.value = ''
        await load()
    } catch (e) {
        error.value = e?.data?.error || 'Something went wrong'
    } finally {
        loading.value = false
    }
}

async function revoke(t) {
    if (!confirm(`Revoke "${t.name}"? Anything using it will stop working.`)) return
    try {
        await api(`/api/tokens/${t.id}`, { method: 'DELETE' })
        await load()
    } catch (e) {
        error.value = e?.data?.error || 'Something went wrong'
    }
}

onMounted(load)
</script>