<template>
    <div class="min-h-screen bg-bg">
        <div class="bar flex-wrap py-2">
            <h1 class="flex-1 font-medium">Activity</h1>
            <input v-model="search" type="search" placeholder="Search user or item" class="field h-8 w-56" />
            <select v-model="group" class="field h-8">
                <option v-for="g in groups" :key="g.value" :value="g.value">{{ g.label }}</option>
            </select>
        </div>

        <p v-if="error" class="alert mx-4 mt-3">{{ error }}</p>

        <div v-if="!items.length && !loading" class="flex flex-col items-center gap-2 px-4 py-24 text-center">
            <AppIcon name="history" class="w-12 h-12 text-muted" />
            <p class="font-medium">No activity found</p>
            <p class="text-sm text-muted">Try a different search or filter</p>
        </div>

        <div v-for="e in items" :key="e.id"
            class="flex items-start gap-3 px-4 py-3 border-b border-line hover:bg-surface">
            <span class="mt-1.5 w-2 h-2 shrink-0 rounded-full" :class="dot(e.action)" />
            <div class="flex-1 min-w-0">
                <p class="text-sm text-muted">
                    <span class="font-medium text-fg">{{ e.username }}</span>
                    {{ label(e.action) }}
                    <span v-if="e.target" class="font-medium text-fg break-all">{{ e.target }}</span>
                </p>
                <p v-if="e.detail" class="text-sm text-muted break-words">{{ e.detail }}</p>
            </div>
            <time class="shrink-0 font-mono text-xs text-muted" :title="formatDate(e.created_at)">
                {{ formatShort(e.created_at) }}
            </time>
        </div>

        <div v-if="next" class="flex justify-center p-4">
            <button class="btn btn-ghost" :disabled="loading" @click="fetchPage(next)">
                {{ loading ? 'Loading...' : 'Load more' }}
            </button>
        </div>
    </div>
</template>

<script setup>
definePageMeta({ middleware: 'admin' })

const api = useApi()

const items = ref([])
const next = ref(null)
const search = ref('')
const group = ref('')
const error = ref('')
const loading = ref(false)

const groups = [
    { value: '', label: 'All activity' },
    { value: 'auth.', label: 'Sign-ins' },
    { value: 'file.', label: 'Files' },
    { value: 'folder.', label: 'Folders' },
    { value: 'user.', label: 'Users' },
    { value: 'token.', label: 'API tokens' },
]

const labels = {
    'auth.login': 'signed in',
    'auth.login_failed': 'failed to sign in',
    'file.upload': 'uploaded file',
    'file.download': 'downloaded file',
    'file.rename': 'renamed file',
    'file.delete': 'deleted file',
    'file.share': 'shared file',
    'file.unshare': 'stopped sharing file',
    'folder.create': 'created folder',
    'folder.rename': 'renamed folder',
    'folder.delete': 'deleted folder',
    'folder.share': 'shared folder',
    'folder.unshare': 'stopped sharing folder',
    'user.create': 'added user',
    'token.create': 'created API token',
    'token.revoke': 'revoked API token',
}

function label(action) {
    return labels[action] || action
}

function dot(action) {
    if (action === 'auth.login_failed') return 'bg-red-500'
    if (action.endsWith('.delete') || action.endsWith('.revoke')) return 'bg-amber-500'
    if (action.startsWith('auth.')) return 'bg-gray-400'
    return 'bg-primary'
}

function toDate(value) {
    return new Date(value.replace(' ', 'T') + 'Z')
}

function formatDate(value) {
    return toDate(value).toLocaleString()
}

function formatShort(value) {
    const d = toDate(value)
    const sameDay = d.toDateString() === new Date().toDateString()
    return sameDay
        ? d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
        : d.toLocaleDateString([], { month: 'short', day: 'numeric' }) +
        ', ' +
        d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
}

async function fetchPage(before) {
    loading.value = true
    error.value = ''
    try {
        const data = await api('/api/logs', {
            query: {
                before,
                action: group.value || undefined,
                q: search.value.trim() || undefined,
            },
        })
        items.value = before ? [...items.value, ...data.items] : data.items
        next.value = data.next_before
    } catch (e) {
        error.value = e?.data?.error || 'Failed to load'
    } finally {
        loading.value = false
    }
}

const reload = () => fetchPage()
const reloadDebounced = useDebounceFn(reload, 300)

watch(search, reloadDebounced)
watch(group, reload)
onMounted(reload)
</script>