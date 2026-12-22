<template>
    <div class="min-h-dvh flex items-center justify-center p-4 bg-bg">
        <form class="card w-full max-w-sm p-8 flex flex-col gap-3 shadow-2xl shadow-primary/5" @submit.prevent="submit">
            <div class="flex flex-col items-center gap-2 pb-4">
                <AppIcon name="cloud" class="w-12 h-12 text-primary" />
                <h1 class="text-xl font-semibold">Cooldsync</h1>
            </div>
            <input v-model="login" type="text" placeholder="Email or username" required class="field h-10" />
            <input v-model="password" type="password" placeholder="Password" required class="field h-10" />
            <p v-if="error" class="alert">{{ error }}</p>
            <button type="submit" :disabled="loading" class="btn btn-primary h-10">
                {{ loading ? 'Signing in...' : 'Log in' }}
            </button>
        </form>
    </div>
</template>

<script setup>
definePageMeta({ layout: false, middleware: 'guest' })

const { login: signIn } = useAuth()

const login = ref('')
const password = ref('')
const error = ref('')
const loading = ref(false)

async function submit() {
    error.value = ''
    loading.value = true

    try {
        await signIn(login.value, password.value)
        await navigateTo('/')
    } catch (e) {
        error.value = e?.data?.error || 'Cannot reach the server'
    } finally {
        loading.value = false
    }
}
</script>