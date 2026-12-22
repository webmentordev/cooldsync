<template>
    <div class="min-h-screen bg-bg">
        <div class="bar">
            <h1 class="font-medium">Users</h1>
        </div>

        <div class="max-w-2xl p-4 flex flex-col gap-6">
            <form class="card flex flex-col gap-3 p-5" @submit.prevent="create">
                <h2 class="font-medium">New user</h2>
                <input v-model="form.email" type="email" placeholder="Email" required class="field" />
                <input v-model="form.username" type="text" placeholder="Username" required class="field" />
                <input v-model="form.password" type="password" placeholder="Password (at least 8 characters)" required
                    minlength="8" class="field" />

                <p v-if="error" class="alert">{{ error }}</p>

                <button type="submit" :disabled="loading" class="btn btn-primary self-end">
                    {{ loading ? 'Adding...' : 'Add user' }}
                </button>
            </form>

            <div class="card divide-y divide-line">
                <div v-for="u in users" :key="u.id" class="flex items-center gap-3 px-4 py-3">
                    <span
                        class="w-8 h-8 shrink-0 rounded-full border border-primary/30 bg-primary-light flex items-center justify-center text-sm font-medium uppercase text-primary">
                        {{ u.username[0] }}
                    </span>
                    <span class="flex-1 min-w-0">
                        <span class="block text-sm font-medium truncate">{{ u.username }}</span>
                        <span class="block text-xs text-muted truncate">{{ u.email }}</span>
                    </span>
                    <span class="px-2 py-0.5 rounded-full border font-mono text-xs uppercase"
                        :class="u.role === 'admin' ? 'border-primary/30 bg-primary-light text-primary' : 'border-line bg-raised text-muted'">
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