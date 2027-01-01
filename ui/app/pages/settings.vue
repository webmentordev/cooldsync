<template>
    <div class="min-h-screen bg-bg">
        <div class="bar">
            <h1 class="font-medium">Settings</h1>
        </div>

        <div class="max-w-2xl p-4 flex flex-col gap-6">
            <form class="card flex flex-col gap-3 p-5" @submit.prevent="save">
                <h2 class="font-medium">S3 storage</h2>
                <input v-model="form.endpoint" type="url" class="field" placeholder="Endpoint (leave empty for AWS)" />
                <input v-model="form.region" type="text" required class="field"
                    placeholder="Region, for example us-east-1" />
                <input v-model="form.bucket" type="text" required class="field" placeholder="Bucket" />
                <input v-model="form.access_key" type="text" required autocomplete="off" class="field"
                    placeholder="Access key" />
                <input v-model="form.secret_key" type="password" :required="!configured" autocomplete="new-password"
                    class="field"
                    :placeholder="configured ? 'Secret key (leave empty to keep the current one)' : 'Secret key'" />

                <p v-if="error" class="alert">{{ error }}</p>
                <p v-if="saved" class="text-sm text-muted">Connection tested and settings saved</p>

                <div class="flex items-center justify-end gap-2">
                    <p v-if="configured" class="flex-1 min-w-0 truncate text-sm text-primary">
                        Connected to S3 bucket {{ bucket }}
                    </p>
                    <button v-if="configured" type="button" :disabled="loading" class="btn btn-ghost hover:text-red-400"
                        @click="remove">Remove</button>
                    <button type="submit" :disabled="loading" class="btn btn-primary">
                        {{ loading ? 'Saving...' : 'Save' }}
                    </button>
                </div>
            </form>

            <form class="card flex flex-col gap-3 p-5" @submit.prevent="saveLogs">
                <h2 class="font-medium">Security and logs</h2>
                <label class="flex items-center gap-2 text-sm cursor-pointer select-none">
                    <input v-model="logs.auto_ban" type="checkbox" class="accent-primary" />
                    Auto-ban IPs that request paths like .env, .php or wp-admin
                </label>
                <label class="flex flex-col gap-1.5 text-sm text-muted">
                    Keep HTTP logs for (days). Older logs are deleted when you save.
                    <input v-model.number="logs.retention_days" type="number" min="1" max="365" required
                        class="field" />
                </label>
                <p v-if="logsError" class="alert">{{ logsError }}</p>
                <div class="flex items-center justify-between">
                    <div>
                        <p v-if="logsSaved" class="text-sm text-primary">Settings saved</p>
                    </div>
                    <button type="submit" :disabled="!logsLoaded" class="btn btn-primary self-end">Save</button>
                </div>
            </form>

            <form class="card flex flex-col gap-3 p-5" @submit.prevent="saveImages">
                <h2 class="font-medium">Image optimization</h2>
                <label class="flex flex-col gap-1.5 text-sm text-muted">
                    Scale (% of original width and height)
                    <input v-model.number="images.scale" type="number" min="1" max="100" required class="field" />
                </label>
                <label class="flex flex-col gap-1.5 text-sm text-muted">
                    WebP quality
                    <input v-model.number="images.quality" type="number" min="1" max="100" required class="field" />
                </label>
                <p v-if="imagesError" class="alert">{{ imagesError }}</p>
                <div class="flex items-center justify-between">
                    <div>
                        <p v-if="imagesSaved" class="text-sm text-primary">Settings saved</p>
                    </div>
                    <button type="submit" :disabled="!imagesLoaded" class="btn btn-primary self-end">Save</button>
                </div>
            </form>

            <form class="card flex flex-col gap-3 p-5" @submit.prevent="saveLinks">
                <h2 class="font-medium">Share links</h2>
                <label class="flex flex-col gap-1.5 text-sm text-muted">
                    Temporary links expire after (days)
                    <input v-model.number="linkSettings.expiry_days" type="number" min="1" max="365" required
                        class="field" />
                </label>
                <p v-if="linksError" class="alert">{{ linksError }}</p>
                <div class="flex items-center justify-between">
                    <div>
                        <p v-if="linksSaved" class="text-sm text-primary">Settings saved</p>
                    </div>
                    <button type="submit" :disabled="!linksLoaded" class="btn btn-primary self-end">Save</button>
                </div>
            </form>

            <form class="card flex flex-col gap-3 p-5" @submit.prevent="saveDownloads">
                <h2 class="font-medium">Downloads queue from links</h2>
                <label class="flex flex-col gap-1.5 text-sm text-muted">
                    Downloads to run at once
                    <input v-model.number="downloads.queue" type="number" min="1" max="20" required class="field" />
                </label>
                <p v-if="downloadsError" class="alert">{{ downloadsError }}</p>
                <div class="flex items-center justify-between">
                    <div>
                        <p v-if="downloadsSaved" class="text-sm text-primary">Settings saved</p>
                    </div>
                    <button type="submit" :disabled="!downloadsLoaded" class="btn btn-primary self-end">Save</button>
                </div>
            </form>
        </div>
    </div>
</template>

<script setup>
definePageMeta({ middleware: 'admin' })

const api = useApi()

const form = reactive({ endpoint: '', region: '', bucket: '', access_key: '', secret_key: '' })
const configured = ref(false)
const bucket = ref('')
const error = ref('')
const saved = ref(false)
const loading = ref(false)

const logs = reactive({ auto_ban: false, retention_days: 10 })
const logsLoaded = ref(false)
const logsError = ref('')
const logsSaved = ref(false)

const images = reactive({ scale: 50, quality: 50 })
const imagesLoaded = ref(false)
const imagesError = ref('')
const imagesSaved = ref(false)

const linkSettings = reactive({ expiry_days: 7 })
const linksLoaded = ref(false)
const linksError = ref('')
const linksSaved = ref(false)

const downloads = reactive({ queue: 1 })
const downloadsLoaded = ref(false)
const downloadsError = ref('')
const downloadsSaved = ref(false)

async function run(action) {
    error.value = ''
    saved.value = false
    loading.value = true
    try {
        await action()
    } catch (e) {
        error.value = e?.data?.error || 'Something went wrong'
    } finally {
        loading.value = false
    }
}

async function load() {
    const data = await api('/api/settings/s3')
    configured.value = data.configured
    bucket.value = data.bucket
    Object.assign(form, {
        endpoint: data.endpoint,
        region: data.region,
        bucket: data.bucket,
        access_key: data.access_key,
        secret_key: ''
    })
}

function save() {
    return run(async () => {
        await api('/api/settings/s3', { method: 'PUT', body: { ...form } })
        await load()
        saved.value = true
    })
}

function remove() {
    if (!confirm('Remove the S3 settings?')) return
    return run(async () => {
        await api('/api/settings/s3', { method: 'DELETE' })
        await load()
    })
}

async function loadLogs() {
    try {
        Object.assign(logs, await api('/api/settings/logs'))
        logsLoaded.value = true
    } catch (e) {
        logsError.value = e?.data?.error || 'Failed to load'
    }
}

async function saveLogs() {
    logsError.value = ''
    logsSaved.value = false
    try {
        await api('/api/settings/logs', { method: 'PUT', body: { ...logs } })
        logsSaved.value = true
    } catch (e) {
        logsError.value = e?.data?.error || 'Something went wrong'
    }
}

async function loadImages() {
    try {
        Object.assign(images, await api('/api/settings/images'))
        imagesLoaded.value = true
    } catch (e) {
        imagesError.value = e?.data?.error || 'Failed to load'
    }
}

async function saveImages() {
    imagesError.value = ''
    imagesSaved.value = false
    try {
        await api('/api/settings/images', { method: 'PUT', body: { ...images } })
        imagesSaved.value = true
    } catch (e) {
        imagesError.value = e?.data?.error || 'Something went wrong'
    }
}

async function loadLinks() {
    try {
        Object.assign(linkSettings, await api('/api/settings/links'))
        linksLoaded.value = true
    } catch (e) {
        linksError.value = e?.data?.error || 'Failed to load'
    }
}

async function saveLinks() {
    linksError.value = ''
    linksSaved.value = false
    try {
        await api('/api/settings/links', { method: 'PUT', body: { ...linkSettings } })
        linksSaved.value = true
    } catch (e) {
        linksError.value = e?.data?.error || 'Something went wrong'
    }
}

async function loadDownloads() {
    try {
        Object.assign(downloads, await api('/api/settings/downloads'))
        downloadsLoaded.value = true
    } catch (e) {
        downloadsError.value = e?.data?.error || 'Failed to load'
    }
}

async function saveDownloads() {
    downloadsError.value = ''
    downloadsSaved.value = false
    try {
        await api('/api/settings/downloads', { method: 'PUT', body: { ...downloads } })
        downloadsSaved.value = true
    } catch (e) {
        downloadsError.value = e?.data?.error || 'Something went wrong'
    }
}

onMounted(() => {
    run(load)
    loadLogs()
    loadImages()
    loadLinks()
    loadDownloads()
})
</script>