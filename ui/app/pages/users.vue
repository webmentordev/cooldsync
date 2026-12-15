<template>
    <div>
        <div class="sticky top-0 z-20 flex items-center h-14 px-4 bg-white border-b border-gray-200">
            <h1 class="text-lg font-semibold">Users</h1>
        </div>

        <div class="max-w-2xl p-4 flex flex-col gap-6">
            <form class="flex flex-col gap-3 p-5 rounded-xl border border-gray-200" @submit.prevent="create">
                <h2 class="font-medium">New user</h2>
                <input v-model="form.email" type="email" placeholder="Email" required
                    class="h-10 px-4 rounded-lg border-2 border-gray-200 outline-none focus:border-primary" />
                <input v-model="form.username" type="text" placeholder="Username" required
                    class="h-10 px-4 rounded-lg border-2 border-gray-200 outline-none focus:border-primary" />
                <input v-model="form.password" type="password" placeholder="Password (at least 8 characters)" required
                    minlength="8"
                    class="h-10 px-4 rounded-lg border-2 border-gray-200 outline-none focus:border-primary" />

                <p v-if="error" class="text-sm text-red-600">{{ error }}</p>

                <button type="submit" :disabled="loading"
                    class="h-10 rounded-full bg-primary font-medium text-white hover:bg-primary-hover disabled:opacity-60">
                    {{ loading ? 'Adding...' : 'Add user' }}
                </button>
            </form>

            <div class="rounded-xl border border-gray-200 divide-y divide-gray-100">
                <div v-for="u in users" :key="u.id" class="flex items-center gap-3 px-4 py-3">
                    <span
                        class="w-10 h-10 rounded-full bg-primary flex items-center justify-center font-semibold uppercase text-white">
                        {{ u.username[0] }}
                    </span>
                    <span class="flex-1 min-w-0">
                        <span class="block font-medium truncate">{{ u.username }}</span>
                        <span class="block text-sm text-gray-500 truncate">{{ u.email }}</span>
                    </span>
                    <span class="px-3 py-1 rounded-full text-xs"
                        :class="u.role === 'admin' ? 'bg-primary-light text-primary' : 'bg-gray-100 text-gray-600'">
                        {{ u.role }}
                    </span>
                </div>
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