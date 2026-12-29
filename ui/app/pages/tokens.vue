<template>
    <div class="min-h-screen bg-bg">
        <div class="bar">
            <h1 class="font-medium">API tokens</h1>
        </div>

        <div class="max-w-2xl p-4 flex flex-col gap-6">
            <form class="card flex flex-col gap-3 p-5" @submit.prevent="create">
                <h2 class="font-medium">New token</h2>
                <input v-model="name" type="text" placeholder="Name, for example Backup script" required
                    class="field" />
                <p v-if="error" class="alert">{{ error }}</p>
                <button type="submit" :disabled="loading" class="btn btn-primary self-end">
                    {{ loading ? 'Creating...' : 'Create token' }}
                </button>
            </form>

            <div v-if="created" class="p-5 rounded-lg border border-primary/30 bg-primary-light flex flex-col gap-3">
                <p class="text-sm">Copy this token now. It will not be shown again.</p>
                <div class="flex gap-2">
                    <input :value="created" readonly class="field flex-1 min-w-0 font-mono"
                        @focus="$event.target.select()" />
                    <button class="btn btn-primary h-9" @click="copy(created)">{{ copied ? 'Copied' : 'Copy' }}</button>
                </div>
            </div>

            <div class="card divide-y divide-line">
                <p v-if="!tokens.length" class="p-6 text-center text-sm text-muted">No tokens yet</p>
                <div v-for="t in tokens" :key="t.id" class="flex items-center gap-3 px-4 py-3">
                    <span class="flex-1 min-w-0">
                        <span class="block text-sm font-medium truncate">{{ t.name }}</span>
                        <span class="block font-mono text-xs text-muted truncate">
                            {{ t.token_prefix }}... &middot; last used {{ t.last_used_at ? formatDate(t.last_used_at) :
                                'never' }}
                        </span>
                    </span>
                    <button class="btn btn-ghost hover:text-red-400" @click="revoke(t)">Revoke</button>
                </div>
            </div>

            <div class="card flex flex-col gap-4 p-5">
                <h2 class="font-medium">Using a token</h2>
                <p class="text-sm text-muted">
                    Send the token in the <code class="font-mono text-primary">Authorization</code> header as a Bearer
                    token and post the file as multipart form data in the <code
                        class="font-mono text-primary">file</code>
                    field. The optional parameters below go in the URL.
                </p>

                <dl class="flex flex-col gap-2 text-sm">
                    <div>
                        <dt class="font-mono text-primary">folder</dt>
                        <dd class="text-muted">The folder the file is uploaded to, for example Reports/2026.</dd>
                    </div>
                    <div>
                        <dt class="font-mono text-primary">share_with</dt>
                        <dd class="text-muted">The email address or username of the person the file is shared with.</dd>
                    </div>
                    <div>
                        <dt class="font-mono text-primary">s3</dt>
                        <dd class="text-muted">Set to true to store the file in S3. S3 must be set up in Settings.</dd>
                    </div>
                    <div>
                        <dt class="font-mono text-primary">optimize</dt>
                        <dd class="text-muted">Set to true to convert images to a smaller WebP. The file name changes to
                            .webp and the original is not kept. Other files are stored unchanged.</dd>
                    </div>
                </dl>

                <div v-for="s in snippets" :key="s.label" class="flex flex-col gap-2">
                    <h3 class="text-sm font-medium">{{ s.label }}</h3>
                    <div class="relative">
                        <pre
                            class="p-4 pr-20 rounded-md border border-line bg-bg font-mono text-xs overflow-x-auto">{{ s.code }}</pre>
                        <button class="btn btn-ghost absolute top-2 right-2 h-7 text-xs" @click="copyCode(s)">
                            {{ snippetCopied && copiedLabel === s.label ? 'Copied' : 'Copy' }}
                        </button>
                    </div>
                </div>

                <div class="flex flex-col gap-2">
                    <h3 class="text-sm font-medium">Postman</h3>
                    <ol class="flex flex-col gap-1 pl-5 list-decimal text-sm text-muted">
                        <li>Create a <span class="font-mono">POST</span> request to
                            <span class="font-mono">https://YOUR_DOMAIN.COM/public/upload</span>
                        </li>
                        <li>In Params, add <span class="font-mono">folder</span>,
                            <span class="font-mono">share_with</span> and, if needed,
                            <span class="font-mono">s3</span> and <span class="font-mono">optimize</span> with the value
                            <span class="font-mono">true</span>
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
        code: `curl -X POST "https://YOUR_DOMAIN.COM/public/upload?folder=Reports/2026&share_with=bob@example.com&s3=true&optimize=true" \\
  -H "Authorization: Bearer cs_xxxxxxxx" \\
  -F "file=@photo.jpg"`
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
    const res = await fetch('https://YOUR_DOMAIN.COM/public/upload?folder=Reports/2026&share_with=bob@example.com&s3=true&optimize=true', {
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