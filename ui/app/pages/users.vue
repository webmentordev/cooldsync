<template>
    <div class="flex flex-col gap-6">
        <h1 class="text-xl font-semibold">Users</h1>

        <form class="bg-white rounded-xl shadow p-6 flex flex-col gap-3" @submit.prevent="create">
            <h2 class="font-medium">Add user</h2>
            <input v-model="form.email" type="email" placeholder="Email" required
                class="px-3 py-2 border border-gray-300 rounded-lg outline-none focus:border-indigo-600" />
            <input v-model="form.username" type="text" placeholder="Username" required
                class="px-3 py-2 border border-gray-300 rounded-lg outline-none focus:border-indigo-600" />
            <input v-model="form.password" type="password" placeholder="Password (min 8 characters)" required
                minlength="8"
                class="px-3 py-2 border border-gray-300 rounded-lg outline-none focus:border-indigo-600" />

            <p v-if="error" class="text-sm text-red-600">{{ error }}</p>

            <button type="submit" :disabled="loading"
                class="py-2 text-white bg-indigo-600 rounded-lg hover:bg-indigo-700 disabled:opacity-60">
                {{ loading ? 'Adding...' : 'Add user' }}
            </button>
        </form>

        <div class="bg-white rounded-xl shadow divide-y divide-gray-100">
            <div v-for="u in users" :key="u.id" class="flex items-center gap-3 px-4 py-3">
                <span class="flex-1">
                    <span class="font-medium">{{ u.username }}</span>
                    <span class="ml-2 text-sm text-gray-500">{{ u.email }}</span>
                </span>
                <span class="text-xs px-2 py-1 rounded-full"
                    :class="u.role === 'admin' ? 'bg-indigo-100 text-indigo-700' : 'bg-gray-100 text-gray-600'">
                    {{ u.role }}
                </span>
            </div>
        </div>
    </div>
</template>

<script setup>
definePageMeta({ middleware: 'admin' })

const api = useApi()

const users = ref([])
const form = reactive({ email: '', username: '', password: '' })
const error = ref('')
const loading = ref(false)

async function load() {
    users.value = await api('/api/users')
}

async function create() {
    error.value = ''
    loading.value = true
    try {
        await api('/api/users', { method: 'POST', body: { ...form } })
        form.email = ''
        form.username = ''
        form.password = ''
        await load()
    } catch (e) {
        error.value = e?.data?.error || 'Something went wrong'
    } finally {
        loading.value = false
    }
}

onMounted(load)
</script>