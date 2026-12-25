<template>
    <div class="min-h-screen bg-bg">
        <div class="bar">
            <h1 class="font-medium">Settings</h1>
        </div>

        <div class="max-w-2xl p-4">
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

onMounted(() => run(load))
</script>