<template>
    <div class="fixed inset-0 z-10 bg-black/40 flex items-center justify-center p-4" @click.self="$emit('close')">
        <div class="w-full max-w-md bg-white rounded-xl p-6 flex flex-col gap-4">
            <h2 class="text-lg font-semibold truncate">Share "{{ item.name }}"</h2>

            <div class="flex gap-2">
                <select v-model="selected" class="flex-1 px-3 py-2 border border-gray-300 rounded-lg">
                    <option value="" disabled>Select a user</option>
                    <option v-for="u in available" :key="u.id" :value="u.id">
                        {{ u.username }} ({{ u.email }})
                    </option>
                </select>
                <button :disabled="!selected"
                    class="px-4 py-2 text-white bg-indigo-600 rounded-lg hover:bg-indigo-700 disabled:opacity-60"
                    @click="add">
                    Share
                </button>
            </div>

            <p v-if="error" class="text-sm text-red-600">{{ error }}</p>

            <ul class="divide-y divide-gray-100">
                <li v-if="!shared.length" class="py-2 text-sm text-gray-500">Not shared with anyone</li>
                <li v-for="u in shared" :key="u.id" class="flex items-center py-2">
                    <span class="flex-1 text-sm">{{ u.username }} <span class="text-gray-400">{{ u.email
                            }}</span></span>
                    <button class="text-sm text-gray-500 hover:text-red-600" @click="remove(u.id)">Remove</button>
                </li>
            </ul>

            <button class="py-2 text-gray-700 bg-gray-100 rounded-lg hover:bg-gray-200"
                @click="$emit('close')">Close</button>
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