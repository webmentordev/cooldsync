<template>
    <div>
        <div
            class="sticky top-0 z-20 flex flex-wrap items-center gap-2 min-h-14 px-4 py-2 bg-white border-b border-gray-200">
            <h1 class="flex-1 text-lg font-semibold">Activity</h1>
            <input v-model="search" type="search" placeholder="Search user or item"
                class="h-9 w-56 px-4 rounded-full border-2 border-gray-200 text-sm outline-none focus:border-primary" />
            <select v-model="group"
                class="h-9 px-3 rounded-full border-2 border-gray-200 bg-white text-sm outline-none focus:border-primary">
                <option v-for="g in groups" :key="g.value" :value="g.value">{{ g.label }}</option>
            </select>
        </div>

        <p v-if="error" class="mx-4 mt-3 px-3 py-2 rounded-lg bg-red-50 text-sm text-red-700">{{ error }}</p>

        <div v-if="!items.length && !loading" class="flex flex-col items-center gap-2 px-4 py-24 text-center">
            <AppIcon name="history" class="w-16 h-16 text-gray-300" />
            <p class="text-lg font-medium text-gray-700">No activity found</p>
            <p class="text-sm text-gray-500">Try a different search or filter</p>
        </div>

        <div v-for="e in items" :key="e.id" class="flex items-start gap-3 px-4 py-3 border-b border-gray-100">
            <span class="mt-1.5 w-2.5 h-2.5 shrink-0 rounded-full" :class="dot(e.action)" />
            <div class="flex-1 min-w-0">
                <p class="text-sm">
                    <span class="font-medium">{{ e.username }}</span>
                    {{ label(e.action) }}
                    <span v-if="e.target" class="font-medium break-all">{{ e.target }}</span>
                </p>
                <p v-if="e.detail" class="text-sm text-gray-500 break-words">{{ e.detail }}</p>
            </div>
            <time class="shrink-0 text-xs text-gray-400" :title="formatDate(e.created_at)">
                {{ formatShort(e.created_at) }}
            </time>
        </div>

        <div v-if="next" class="flex justify-center p-4">
            <button class="h-9 px-5 rounded-full bg-gray-100 text-sm hover:bg-gray-200 disabled:opacity-60"
                :disabled="loading" @click="fetchPage(next)">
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