<template>
    <div class="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4" @click.self="$emit('close')">
        <div class="card w-full max-w-lg flex flex-col gap-4 p-5">
            <div class="flex items-center gap-2">
                <h2 class="flex-1 min-w-0 truncate font-medium">Link to {{ item.name }}</h2>
                <button class="icon-btn" aria-label="Close" @click="$emit('close')">
                    <AppIcon name="close" class="w-4 h-4" />
                </button>
            </div>

            <p class="text-sm text-muted">Anyone with a link can open this file without signing in.</p>
            <p v-if="error" class="alert">{{ error }}</p>

            <div v-for="o in options" :key="o.label" class="flex flex-col gap-2">
                <div class="flex items-center gap-2 text-sm">
                    <span class="flex-1 font-medium">{{ o.label }}</span>
                    <span v-if="o.link?.expires_at" class="text-xs text-muted">
                        Expires {{ formatDate(o.link.expires_at) }}
                    </span>
                </div>
                <div v-if="o.link" class="flex gap-2">
                    <input :value="urlFor(o.link)" readonly class="field flex-1 min-w-0 font-mono"
                        @focus="$event.target.select()" />
                    <button class="btn btn-primary h-9" @click="copyLink(o.link)">
                        {{ copied && copiedId === o.link.id ? 'Copied' : 'Copy' }}
                    </button>
                    <button class="btn btn-ghost h-9 hover:text-red-400" @click="remove(o.link)">Delete</button>
                </div>
                <button v-else class="btn btn-primary self-start" :disabled="loading" @click="create(o.permanent)">
                    Create link
                </button>
            </div>
        </div>
    </div>
</template>

<script setup>
const props = defineProps({
    item: { type: Object, required: true },
})

const emit = defineEmits(['close'])

const api = useApi()
const config = useRuntimeConfig()
const { copy, copied } = useClipboard({ legacy: true })

const links = ref([])
const error = ref('')
const loading = ref(false)
const copiedId = ref('')
const days = ref(7)

const options = computed(() =>
    [
        { label: links.value.some((l) => !l.permanent) ? 'Temporary link' : `Expires in ${days.value} ${days.value === 1 ? 'day' : 'days'}`, permanent: false },
        { label: 'Never expires', permanent: true },
    ].map((o) => ({ ...o, link: links.value.find((l) => l.permanent === o.permanent) })),
)

onKeyStroke('Escape', () => emit('close'))

function urlFor(link) {
    return `${config.public.apiBase || window.location.origin}/s/${link.token}`
}

function formatDate(value) {
    return new Date(value.replace(' ', 'T') + 'Z').toLocaleString()
}

function copyLink(link) {
    copiedId.value = link.id
    copy(urlFor(link))
}

async function run(fn) {
    error.value = ''
    loading.value = true
    try {
        await fn()
        links.value = await api(`/api/files/${props.item.id}/links`)
    } catch (e) {
        error.value = e?.data?.error || 'Something went wrong'
    } finally {
        loading.value = false
    }
}

function create(permanent) {
    run(() => api(`/api/files/${props.item.id}/links`, { method: 'POST', body: { permanent } }))
}

function remove(link) {
    if (!confirm('Delete this link? It will stop working.')) return
    run(() => api(`/api/files/${props.item.id}/links/${link.id}`, { method: 'DELETE' }))
}

onMounted(() => run(async () => {
    days.value = (await api('/api/settings/links')).expiry_days
}))
</script>