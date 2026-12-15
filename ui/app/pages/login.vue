<template>
    <div class="min-h-dvh flex items-center justify-center p-4 bg-linear-to-tr from-[#0082c9] to-[#30b6ff]">
        <form
            class="w-full max-w-sm p-8 flex flex-col gap-4 rounded-3xl bg-white/10 backdrop-blur-md text-white shadow-xl"
            @submit.prevent="submit">
            <div class="flex flex-col items-center gap-2 pb-2">
                <AppIcon name="cloud" class="w-16 h-16" />
                <h1 class="text-2xl font-semibold">Cooldsync</h1>
            </div>

            <input v-model="login" type="text" placeholder="Email or username" required
                class="h-12 px-5 rounded-full bg-white text-gray-900 placeholder-gray-500 outline-none focus:ring-4 focus:ring-white/40" />
            <input v-model="password" type="password" placeholder="Password" required
                class="h-12 px-5 rounded-full bg-white text-gray-900 placeholder-gray-500 outline-none focus:ring-4 focus:ring-white/40" />

            <p v-if="error" class="text-sm text-center text-white bg-red-500/70 rounded-lg px-3 py-2">{{ error }}</p>

            <button type="submit" :disabled="loading"
                class="h-12 rounded-full bg-white font-medium text-primary hover:bg-gray-100 disabled:opacity-60">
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