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

            <p v-if="roleError" class="alert">{{ roleError }}</p>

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
                        {{ u.is_super_admin ? 'super admin' : u.role }}
                    </span>
                    <button v-if="canChangeRole(u)" type="button" :disabled="updatingId !== null"
                        class="btn w-24 justify-center border border-line" @click="toggleRole(u)">
                        {{ u.role === 'admin' ? 'Demote' : 'Promote' }}
                    </button>
                </div>
            </div>
        </div>
    </div>
</template>

<script setup>
definePageMeta({ middleware: 'admin' })

const api = useApi()

const users = ref([])
const me = ref(null)
const form = reactive({ email: '', username: '', password: '' })
const error = ref('')
const roleError = ref('')
const loading = ref(false)
const updatingId = ref(null)

async function load() {
    users.value = await api('/api/users')
}

function canChangeRole(u) {
    return Boolean(me.value?.is_super_admin) && !u.is_super_admin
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

async function toggleRole(u) {
    roleError.value = ''
    updatingId.value = u.id
    try {
        const role = u.role === 'admin' ? 'user' : 'admin'
        await api(`/api/users/${u.id}/role`, { method: 'PATCH', body: { role } })
        await load()
    } catch (e) {
        roleError.value = e?.data?.error || 'Something went wrong'
    } finally {
        updatingId.value = null
    }
}

onMounted(async () => {
    me.value = await api('/api/me')
    await load()
})
</script>