<template>
    <div class="overlay" @click.self="$emit('close')">
        <div class="card w-full max-w-md p-5 flex flex-col gap-4">
            <h2 class="font-medium truncate">Share "{{ item.name }}"</h2>

            <div class="flex gap-2">
                <select v-model="selected" class="field flex-1 min-w-0">
                    <option value="" disabled>Select a user</option>
                    <option v-for="u in available" :key="u.id" :value="u.id">{{ u.username }} ({{ u.email }})</option>
                </select>
                <button :disabled="!selected" class="btn btn-primary h-9" @click="add">Share</button>
            </div>

            <p v-if="error" class="alert">{{ error }}</p>

            <ul class="divide-y divide-line">
                <li v-if="!shared.length" class="py-2 text-sm text-muted">Not shared with anyone</li>
                <li v-for="u in shared" :key="u.id" class="flex items-center gap-2 py-2">
                    <span class="flex-1 min-w-0 truncate text-sm">{{ u.username }} <span class="text-muted">{{ u.email
                            }}</span></span>
                    <button class="text-sm text-muted hover:text-red-400" @click="remove(u.id)">Remove</button>
                </li>
            </ul>

            <button class="btn btn-ghost self-end" @click="$emit('close')">Close</button>
        </div>
    </div>
</template>

<script setup>
const props = defineProps({
    kind: { type: String, required: true },
    item: { type: Object, required: true },
})

defineEmits(['close'])

const api = useApi()
const { me } = useMe()

const users = ref([])
const shared = ref([])
const selected = ref('')
const error = ref('')

const base = `/api/shares/${props.kind}/${props.item.id}`

const available = computed(() =>
    users.value.filter((u) => u.id !== me.value?.id && !shared.value.some((s) => s.id === u.id)),
)

async function loadShared() {
    shared.value = await api(base)
}

async function add() {
    error.value = ''
    try {
        await api(base, { method: 'POST', body: { user_id: selected.value } })
        selected.value = ''
        await loadShared()
    } catch (e) {
        error.value = e?.data?.error || 'Something went wrong'
    }
}

async function remove(userId) {
    error.value = ''
    try {
        await api(`${base}/${userId}`, { method: 'DELETE' })
        await loadShared()
    } catch (e) {
        error.value = e?.data?.error || 'Something went wrong'
    }
}

onMounted(async () => {
    try {
        const [u] = await Promise.all([api('/api/users'), loadShared()])
        users.value = u
    } catch (e) {
        error.value = e?.data?.error || 'Failed to load'
    }
})
</script>